//! Bounded MIR execution for differential tests. Native build and run never invoke it.
mod builtins;
mod loans;
mod memory;
use crate::{eval, mir::*, types::Ty};
use loans::Loan;
use memory::{Address, Value};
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
    memory: BTreeMap<usize, Value>,
    snapshots: BTreeMap<usize, Address>,
    generations: BTreeMap<usize, usize>,
    moved_fields: BTreeMap<usize, BTreeMap<Vec<memory::Part>, usize>>,
    capacity: BTreeMap<usize, usize>,
    cursors: BTreeMap<usize, usize>,
    buffer_limit: usize,
    active: Vec<Rc<Loan>>,
    liveness: BTreeMap<String, Vec<Vec<crate::borrowck::live::Live>>>,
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
        let inherited = self.active.len();
        let mut pc = 0;
        let mut span = site;
        loop {
            let block = &body.blocks[pc];
            self.charge(1 + block.stmts.len(), span)?;
            for (index, inst) in block.stmts.iter().enumerate() {
                self.active.truncate(inherited);
                self.collect_live(frame, pc, index);
                span = inst.span;
                match &inst.kind {
                    Op::Reserve(_) | Op::Release(_) => {}
                    Op::Flag(id, b) => flags[*id] = *b,
                    Op::End(id) => {
                        let at = frame.at(*id);
                        self.access(&at, true, None, span)?;
                        *self.slot(&at, span)? = Value::Empty;
                        self.invalidate(at.root);
                    }
                    Op::Bounds(p, i) => {
                        let at = self.address(frame.base, p, span)?;
                        let (_, _, n) = self.sequence(at, span)?;
                        if self.get(&frame.at(*i), span)?.number(span)? >= n {
                            return Err(failure(span, "index out of bounds"));
                        }
                    }
                    Op::Destroy(p, flag) => {
                        if let Some(i) = flag
                            && !std::mem::take(&mut flags[*i])
                        {
                            continue;
                        }
                        let t = self.program.world.place_ty(body, p);
                        self.destroy(self.address(frame.base, p, span)?, &t, depth, span)?;
                    }
                    Op::Set(p, rhs) => {
                        let t = self.program.world.place_ty(body, p);
                        let value = self.evaluate(frame, rhs, &t, span)?;
                        if !p.path.is_empty()
                            && p.path
                                .iter()
                                .all(|proj| matches!(proj, Projection::Field(_)))
                        {
                            self.prepare_fields(frame, p, span)?;
                        }
                        let dst = self.address(frame.base, p, span)?;
                        self.access(&dst, true, None, span)?;
                        *self.slot(&dst, span)? = value;
                    }
                }
            }
            pc = match block.term {
                Term::Goto(target) => target,
                Term::If(i, yes, no) => match self.scalar(frame.at(i), span)? {
                    Constant::Bool(true) => yes,
                    Constant::Bool(false) => no,
                    _ => return Err(failure(span, "invalid branch condition")),
                },
                Term::Return(i) => {
                    self.active.truncate(inherited);
                    let result = self.read(&frame.at(i), body.ty(i), span)?;
                    for local in 0..body.locals.len() {
                        self.moved_fields.remove(&(frame.base + local));
                        self.memory.remove(&(frame.base + local));
                    }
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
        let address = |p| self.address(f.base, p, span);
        let constant = |id| self.scalar(f.at(id), span);
        Ok(match rhs {
            Rvalue::Constant(c) => Value::Scalar(c.clone()),
            Rvalue::Unary(op, x) => {
                Value::Scalar(eval::unary(f.body.ty(*x), ptr, op, constant(*x)?).map_err(error)?)
            }
            Rvalue::Binary(op, x, y) => Value::Scalar(
                eval::binary(f.body.ty(*x), ptr, op, constant(*x)?, constant(*y)?)
                    .map_err(error)?,
            ),
            Rvalue::Read(p)
                if matches!(ty,Ty::Ref(false,inner) if matches!(&**inner,Ty::Slice(_)))
                    && world.place_ty(f.body, p) == Ty::text() =>
            {
                // Materialize a read-only byte image for indexed access. The source
                // borrow was checked before execution. These are oracle scratch IDs.
                let at = address(p)?;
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
            Rvalue::Read(p) => self.read(&address(p)?, ty, span)?,
            Rvalue::Object(m, p, table) => {
                Value::Object(self.loan(address(p)?, *m, None, span)?, table.clone())
            }
            Rvalue::Virtual(index, ids) => {
                let mut args = self.arguments(f, ids, span)?;
                let Value::Object(at, table) = &args[0] else {
                    return Err(failure(span, "invalid trait object"));
                };
                let name = table
                    .get(*index)
                    .ok_or_else(|| failure(span, "missing virtual method"))?
                    .clone();
                args[0] = Value::Ref(at.clone());
                self.invoke(&name, args, f.depth + 1, span)?
            }
            Rvalue::Borrow(m, p) => {
                let at = address(p)?;
                if world.place_ty(f.body, p).sized() {
                    Value::Ref(self.loan(at, *m, None, span)?)
                } else if let Value::Object(target, table) = self.get(&at, span)? {
                    Value::Object(self.loan(target.clone(), *m, None, span)?, table.clone())
                } else if let Value::Slice(base, start, len) = self.get(&at, span)? {
                    let view = self.loan(base.clone(), *m, Some(*start..*start + *len), span)?;
                    Value::Slice(view, *start, *len)
                } else if world.place_ty(f.body, p) == Ty::Str {
                    if at.permission.is_some() || self.snapshots.contains_key(&at.root) {
                        Value::Ref(at)
                    } else {
                        self.get(&at, span)?.clone()
                    }
                } else {
                    Value::Ref(self.loan(at, *m, None, span)?)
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
                let value = self.read(&address(p)?, &world.place_ty(f.body, p), span)?;
                let Value::Enum(tag, fields) = value else {
                    return Err(failure(span, "invalid enum projection"));
                };
                if *i != tag {
                    return Err(failure(span, "inactive payload"));
                }
                *fields
            }
            Rvalue::Tag(p) => Value::Scalar(Constant::Int(
                self.get(&address(p)?, span)?.tag(span)? as u128,
            )),
            Rvalue::Len(p) => {
                Value::Scalar(Constant::Int(self.sequence(address(p)?, span)?.2 as u128))
            }
            Rvalue::Slice(m, p, range) => {
                let (base, start, len) = self.sequence(address(p)?, span)?;
                let (a, b) = if let Some((lo, hi)) = range {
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
                let at = address(p)?;
                match self.get(&at, span)? {
                    Value::Owner(root) => {
                        Value::Ref(self.loan(Address::new(*root), false, None, span)?)
                    }
                    Value::Scalar(Constant::Text(_))
                        if at.permission.is_none() && !self.snapshots.contains_key(&at.root) =>
                    {
                        self.get(&at, span)?.clone()
                    }
                    _ => Value::Ref(self.loan(at, false, None, span)?),
                }
            }
            Rvalue::Function(name) => Value::Function(name.clone()),
            Rvalue::Indirect(target, ids) => {
                let Value::Function(name) = self.get(&f.at(*target), span)?.clone() else {
                    return Err(failure(span, "invalid function pointer"));
                };
                let sig = world
                    .functions
                    .get(&name)
                    .ok_or_else(|| failure(span, "unknown function pointer target"))?;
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
            .map(|&id| self.read(&f.at(id), f.body.ty(id), span))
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
            memory: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            generations: BTreeMap::new(),
            moved_fields: BTreeMap::new(),
            capacity: BTreeMap::new(),
            cursors: BTreeMap::new(),
            active: Vec::new(),
            liveness: program
                .functions
                .iter()
                .map(|(name, b)| {
                    (
                        name.clone(),
                        crate::borrowck::live::solve(&program.world, b),
                    )
                })
                .collect(),
        }
    }
}
