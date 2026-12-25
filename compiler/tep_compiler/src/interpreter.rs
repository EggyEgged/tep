//! Bounded MIR execution for differential tests. Native build and run never invoke it.
mod builtins;
mod loans;
mod memory;
use crate::{eval, mir::*, types::Ty};
use loans::Loan;
use memory::{Address, Value, propagate_shared};
use std::collections::BTreeMap;
use std::rc::Rc;
use tep_frontend::{DResult, Diagnostic, Span};

#[derive(Debug, Default)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
    /// Logical owned allocations, independent of allocator capacity and reuse.
    pub allocations: usize,
    pub frees: usize,
    pub destructors: Vec<String>,
}
pub fn interpret(program: &Program, steps: usize) -> DResult<Output> {
    interpret_with_buffer_limit(program, steps, usize::MAX)
}
/// Bound simulated buffer growth for deterministic tests of fallible operations.
/// Existing storage and the interpreter's own scratch memory are unaffected.
pub fn interpret_with_buffer_limit(
    program: &Program,
    steps: usize,
    limit: usize,
) -> DResult<Output> {
    let mut vm = Machine::new(program, steps, limit);
    let result = vm.invoke("main", vec![], 0, Span::default())?;
    if let Value::Scalar(Constant::Int(code)) = result {
        vm.output.status = code as i32
    }
    for id in vm.snapshots.into_keys() {
        vm.loans.remove(&id);
        vm.memory.remove(&id);
    }
    if !vm.memory.is_empty() || vm.output.allocations != vm.output.frees {
        return Err(failure(
            program.world.functions["main"].span,
            "unreleased storage on normal return",
        ));
    }
    Ok(vm.output)
}
struct Machine<'a> {
    program: &'a Program,
    output: Output,
    steps: usize,
    next: usize,
    next_loan: u64,
    memory: BTreeMap<usize, Value>,
    snapshots: BTreeMap<usize, Address>,
    generations: BTreeMap<usize, usize>,
    moved_fields: BTreeMap<usize, BTreeMap<Vec<memory::Part>, usize>>,
    capacity: BTreeMap<usize, usize>,
    cursors: BTreeMap<usize, usize>,
    buffer_limit: usize,
    loans: BTreeMap<usize, Vec<Rc<Loan>>>,
    revoked: BTreeMap<u64, Span>,
    protected: Vec<Vec<u64>>,
    reserved: Vec<Vec<(usize, Place, Address, Span)>>,
}
fn failure(span: Span, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new("E0801", span, msg)
}
#[derive(Clone, Copy)]
struct Frame<'a> {
    body: &'a Body,
    base: usize,
    depth: usize,
}
impl Frame<'_> {
    fn at(self, i: Local) -> Address {
        Address::new(self.base + i)
    }
    fn check_local(self, i: Local, span: Span) -> DResult<Local> {
        if i < self.body.locals.len() {
            Ok(i)
        } else {
            Err(failure(span, "invalid local index"))
        }
    }
}
impl Machine<'_> {
    fn charge(&mut self, n: usize, span: Span) -> DResult<()> {
        self.steps = self
            .steps
            .checked_sub(n)
            .ok_or_else(|| failure(span, "oracle step limit exceeded"))?;
        Ok(())
    }
    fn invoke(&mut self, name: &str, args: Vec<Value>, depth: usize, site: Span) -> DResult<Value> {
        if depth >= 96 {
            return Err(failure(site, "oracle call depth exceeded"));
        }
        let Some(body) = self.program.functions.get(name) else {
            return Err(Diagnostic::unsupported(
                site,
                "interpreting an external call",
            ));
        };
        if args.len() != body.args || body.args > body.locals.len() {
            return Err(failure(site, "invalid call argument count"));
        }
        if body.blocks.is_empty() {
            return Err(failure(site, "function has no entry block"));
        }
        self.protect(&args);
        self.reserved.push(Vec::new());
        let frame = Frame {
            body,
            base: self.next,
            depth,
        };
        let mut flags = vec![false; body.drop_flags];
        self.charge(body.locals.len(), site)?;
        let mut supplied = args.into_iter();
        for _ in &body.locals {
            self.allocate(supplied.next().unwrap_or(Value::Empty));
        }
        let mut pc = 0;
        let mut span = site;
        loop {
            let Some(block) = body.blocks.get(pc) else {
                return Err(failure(span, "invalid basic block index"));
            };
            self.charge(1 + block.stmts.len(), span)?;
            for inst in &block.stmts {
                span = inst.span;
                match &inst.kind {
                    Op::Reserve(p) => {
                        let at = self.address(frame.base, body, p, span)?;
                        self.reserved
                            .last_mut()
                            .unwrap()
                            .push((frame.base, p.clone(), at, span));
                    }
                    Op::Release(p) => {
                        if let Some(frame_res) = self.reserved.last_mut()
                            && let Some(pos) = frame_res
                                .iter()
                                .rposition(|(b, rp, _, _)| *b == frame.base && rp == p)
                        {
                            frame_res.remove(pos);
                        }
                    }
                    Op::Flag(id, b) => {
                        let slot = flags
                            .get_mut(*id)
                            .ok_or_else(|| failure(span, "invalid drop flag index"))?;
                        *slot = *b;
                    }
                    Op::End(id) => {
                        frame.check_local(*id, span)?;
                        let at = frame.at(*id);
                        self.access(&at, true, None, span)?;
                        *self.slot(&at, span)? = Value::Empty;
                        self.invalidate(at.root);
                    }
                    Op::Bounds(p, i) => {
                        frame.check_local(*i, span)?;
                        let at = self.address(frame.base, body, p, span)?;
                        let (_, _, n) = self.sequence(at, span)?;
                        if self.get(&frame.at(*i), span)?.number(span)? >= n {
                            return Err(failure(span, "index out of bounds"));
                        }
                    }
                    Op::Destroy(p, flag) => {
                        if let Some(i) = flag {
                            let slot = flags
                                .get_mut(*i)
                                .ok_or_else(|| failure(span, "invalid drop flag index"))?;
                            if !std::mem::take(slot) {
                                continue;
                            }
                        }
                        let t = self.place_ty_checked(body, p, span)?;
                        let at = self.address(frame.base, body, p, span)?;
                        self.destroy(at, &t, depth, span)?;
                    }
                    Op::Set(p, rhs) => {
                        let t = self.place_ty_checked(body, p, span)?;
                        let value = self.evaluate(frame, rhs, &t, span)?;
                        if !p.path.is_empty()
                            && p.path
                                .iter()
                                .all(|proj| matches!(proj, Projection::Field(_)))
                        {
                            self.prepare_fields(frame, p, span)?;
                        }
                        let dst = self.address(frame.base, body, p, span)?;
                        self.access(&dst, true, None, span)?;
                        *self.slot(&dst, span)? = value;
                    }
                }
            }
            pc = match block.term {
                Term::Goto(target) => target,
                Term::If(i, yes, no) => {
                    frame.check_local(i, span)?;
                    match self.scalar(frame.at(i), span)? {
                        Constant::Bool(true) => yes,
                        Constant::Bool(false) => no,
                        _ => return Err(failure(span, "invalid branch condition")),
                    }
                }
                Term::Return(i) => {
                    frame.check_local(i, span)?;
                    let result = self.read(&frame.at(i), body.ty(i), span)?;
                    self.protected.pop();
                    self.reserved.pop();
                    for local in 0..body.locals.len() {
                        let id = frame.base + local;
                        self.loans.remove(&id);
                        self.moved_fields.remove(&id);
                        self.memory.remove(&id);
                    }
                    self.validate_value(&result, span)?;
                    return Ok(result);
                }
                _ => return Err(failure(span, "entered unreachable block")),
            }
        }
    }

    fn evaluate(&mut self, f: Frame<'_>, rhs: &Rvalue, ty: &Ty, span: Span) -> DResult<Value> {
        let world = &self.program.world;
        let ptr = world.config.pointer_width;
        let error = |msg| failure(span, msg);
        let constant = |id: Local| -> DResult<Constant> {
            f.check_local(id, span)?;
            Ok(self.scalar(f.at(id), span)?.clone())
        };
        Ok(match rhs {
            Rvalue::Constant(c) => Value::Scalar(c.clone()),
            Rvalue::Unary(op, x) => {
                f.check_local(*x, span)?;
                let c = constant(*x)?;
                Value::Scalar(eval::unary(f.body.ty(*x), ptr, op, &c).map_err(error)?)
            }
            Rvalue::Binary(op, x, y) => {
                f.check_local(*x, span)?;
                f.check_local(*y, span)?;
                let a = constant(*x)?;
                let b = constant(*y)?;
                Value::Scalar(eval::binary(f.body.ty(*x), ptr, op, &a, &b).map_err(error)?)
            }
            Rvalue::Read(p)
                if matches!(ty, Ty::Ref(false, inner) if matches!(&**inner, Ty::Slice(_)))
                    && self.place_ty_checked(f.body, p, span)? == Ty::text() =>
            {
                // Materialize a read-only byte image for indexed access.
                let at = self.address(f.base, f.body, p, span)?;
                let source = self.follow(at.clone(), span)?;
                let len = self.text(at.clone(), span)?.len();
                self.charge(len, span)?;
                let bytes = self
                    .text(at, span)?
                    .bytes()
                    .map(|b| Value::Scalar(Constant::Int(u128::from(b))))
                    .collect();
                let id = self.allocate(Value::Fields(bytes));
                self.remember(id, source);
                Value::Slice(Address::new(id), 0, len)
            }
            Rvalue::Read(p) => {
                let at = self.address(f.base, f.body, p, span)?;
                self.read(&at, ty, span)?
            }
            Rvalue::Object(m, p, table) => {
                let at = self.address(f.base, f.body, p, span)?;
                Value::Object(self.loan(at, *m, None, span)?, table.clone())
            }
            Rvalue::BoxObject(src, table) => {
                f.check_local(*src, span)?;
                let src_ty = f.body.ty(*src);
                let Ty::Adt(name, inner_args) = src_ty else {
                    return Err(failure(span, "expected Box type"));
                };
                if name != "Box" || inner_args.len() != 1 {
                    return Err(failure(span, "expected Box type"));
                }
                let concrete = inner_args[0].clone();
                let Value::Owner(id) = self.read(&f.at(*src), src_ty, span)? else {
                    return Err(failure(span, "missing Box allocation identity"));
                };
                Value::BoxObject(id, concrete, table.clone())
            }
            Rvalue::Virtual(index, ids) => {
                if ids.is_empty() {
                    return Err(failure(span, "virtual call missing receiver"));
                }
                let mut args = self.arguments(f, ids, span)?;
                let Value::Object(at, table) = args[0].clone() else {
                    return Err(failure(span, "invalid trait object"));
                };
                let name = table
                    .get(*index)
                    .ok_or_else(|| failure(span, "missing virtual method"))?
                    .clone();
                let sig = world
                    .functions
                    .get(&name)
                    .ok_or_else(|| failure(span, "unknown virtual method target"))?;
                if sig.output != *ty
                    || sig.unsafe_
                    || sig.args.len() != ids.len()
                    || !sig
                        .args
                        .iter()
                        .skip(1)
                        .eq(ids.iter().skip(1).map(|i| f.body.ty(*i)))
                {
                    return Err(failure(span, "invalid indirect call signature"));
                }
                let Some(Ty::Ref(excl, _)) = sig.args.first() else {
                    return Err(failure(span, "invalid virtual receiver signature"));
                };
                if *excl {
                    if !at.permission.as_ref().is_some_and(|p| p.exclusive)
                        || at.outer_shared.is_some()
                    {
                        return Err(failure(span, "write through a shared loan"));
                    }
                    self.access(&at, true, None, span)?;
                } else {
                    self.access(&at, false, None, span)?;
                }
                args[0] = Value::Ref(at);
                self.invoke(&name, args, f.depth + 1, span)?
            }
            Rvalue::Borrow(m, p) => {
                let place_ty = self.place_ty_checked(f.body, p, span)?;
                if *m && place_ty == Ty::Str {
                    return Err(failure(span, "mutable borrow of str is not allowed"));
                }
                let at = self.address(f.base, f.body, p, span)?;
                if place_ty.sized() {
                    Value::Ref(self.loan(at, *m, None, span)?)
                } else {
                    let existing = self.get(&at, span)?.clone();
                    match existing {
                        Value::Object(target, table) => {
                            let target = propagate_shared(&at, target);
                            Value::Object(self.loan(target, *m, None, span)?, table)
                        }
                        Value::BoxObject(root, _, table) => {
                            let target = propagate_shared(&at, Address::new(root));
                            Value::Object(self.loan(target, *m, None, span)?, table)
                        }
                        Value::Slice(base, start, len) => {
                            let base = propagate_shared(&at, base);
                            let view = self.loan(base, *m, Some(start..start + len), span)?;
                            Value::Slice(view, start, len)
                        }
                        Value::Scalar(Constant::Text(_)) if place_ty == Ty::Str => {
                            if at.permission.is_some()
                                || at.outer_shared.is_some()
                                || self.snapshots.contains_key(&at.root)
                            {
                                Value::Ref(at)
                            } else {
                                existing
                            }
                        }
                        _ => Value::Ref(self.loan(at, *m, None, span)?),
                    }
                }
            }
            Rvalue::Aggregate(tag, ids) => {
                let values = self.arguments(f, ids, span)?;
                if let Some(tag) = tag {
                    Value::variant(*tag, values)
                } else if ty.is_adt("Vec") {
                    self.owned(Value::Fields(values))
                } else {
                    Value::Fields(values)
                }
            }
            Rvalue::Unpack(p, i) => {
                let place_ty = self.place_ty_checked(f.body, p, span)?;
                let at = self.address(f.base, f.body, p, span)?;
                let value = self.read(&at, &place_ty, span)?;
                let Value::Enum(tag, fields) = value else {
                    return Err(failure(span, "invalid enum projection"));
                };
                if *i != tag {
                    return Err(failure(span, "inactive payload"));
                }
                *fields
            }
            Rvalue::Tag(p) => {
                let at = self.address(f.base, f.body, p, span)?;
                Value::Scalar(Constant::Int(self.get(&at, span)?.tag(span)? as u128))
            }
            Rvalue::Len(p) => {
                let at = self.address(f.base, f.body, p, span)?;
                Value::Scalar(Constant::Int(self.sequence(at, span)?.2 as u128))
            }
            Rvalue::Slice(m, p, range) => {
                let at = self.address(f.base, f.body, p, span)?;
                let (base, start, len) = self.sequence(at, span)?;
                let (a, b) = if let Some((lo, hi)) = range {
                    f.check_local(*lo, span)?;
                    f.check_local(*hi, span)?;
                    (
                        self.get(&f.at(*lo), span)?.number(span)?,
                        self.get(&f.at(*hi), span)?.number(span)?,
                    )
                } else {
                    (0, len)
                };
                if b > len || a > b {
                    return Err(failure(span, "slice out of bounds"));
                }
                let view = self.loan(base, *m, Some(start + a..start + b), span)?;
                Value::Slice(view, start + a, b - a)
            }
            Rvalue::View(p) => {
                let at = self.address(f.base, f.body, p, span)?;
                match self.get(&at, span)?.clone() {
                    Value::Owner(root) => {
                        let target = propagate_shared(&at, Address::new(root));
                        Value::Ref(self.loan(target, false, None, span)?)
                    }
                    Value::Scalar(Constant::Text(_))
                        if at.permission.is_none()
                            && at.outer_shared.is_none()
                            && !self.snapshots.contains_key(&at.root) =>
                    {
                        self.get(&at, span)?.clone()
                    }
                    _ => Value::Ref(self.loan(at, false, None, span)?),
                }
            }
            Rvalue::Function(name) => Value::Function(name.clone()),
            Rvalue::Indirect(target, ids) => {
                f.check_local(*target, span)?;
                let Value::Function(name) = self.get(&f.at(*target), span)?.clone() else {
                    return Err(failure(span, "invalid function pointer"));
                };
                let sig = world
                    .functions
                    .get(&name)
                    .ok_or_else(|| failure(span, "unknown function pointer target"))?;
                for &id in ids {
                    f.check_local(id, span)?;
                }
                if sig.output != *ty
                    || sig.unsafe_
                    || !sig.args.iter().eq(ids.iter().map(|i| f.body.ty(*i)))
                {
                    return Err(failure(span, "invalid indirect call signature"));
                }
                let args = self.arguments(f, ids, span)?;
                self.invoke(&name, args, f.depth + 1, span)?
            }
            Rvalue::InvokeEnv(name, ids) | Rvalue::Call(name, ids) => {
                let args = self.arguments(f, ids, span)?;
                self.invoke(name, args, f.depth + 1, span)?
            }
            Rvalue::Builtin(op, args) => self.builtin(f, ty, op, args, span)?,
            Rvalue::Number(_) => return Err(failure(span, "unresolved numeric literal")),
        })
    }
    fn arguments(&mut self, f: Frame<'_>, ids: &[Local], span: Span) -> DResult<Vec<Value>> {
        ids.iter()
            .map(|&id| {
                f.check_local(id, span)?;
                self.read(&f.at(id), f.body.ty(id), span)
            })
            .collect()
    }
}

impl<'a> Machine<'a> {
    fn new(program: &'a Program, steps: usize, buffer_limit: usize) -> Self {
        Self {
            buffer_limit,
            program,
            output: Output::default(),
            steps,
            next: 0,
            next_loan: 1,
            memory: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            generations: BTreeMap::new(),
            moved_fields: BTreeMap::new(),
            capacity: BTreeMap::new(),
            cursors: BTreeMap::new(),
            loans: BTreeMap::new(),
            revoked: BTreeMap::new(),
            protected: Vec::new(),
            reserved: Vec::new(),
        }
    }
}
