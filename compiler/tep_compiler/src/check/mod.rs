//! Resolve locals and infer types while building a typed graph. Only finalized bodies
//! may cross into ownership checking and native lowering.
mod aggregate;
mod alloc;
mod arguments;
mod async_rt;
mod callable;
mod calls;
mod capabilities;
mod channel;
mod closure;
mod constants;
mod expr;
mod flow;
mod host;
mod host_async_io;
mod host_net;
mod iterate;
mod matching;
mod operators;
mod outcome;
mod parallel;
mod pattern;
mod place;
mod queries;
mod schedule;
mod specialize;
pub use queries::CheckSession;
mod sync;
mod systems;
mod thread;
use crate::{infer::*, mir::*, resolve::*, types::*};
use std::collections::BTreeMap;
use tep_frontend::{
    DResult, Diagnostic, Span,
    ast::{self, *},
};

pub fn check(module: Module, config: Config) -> Result<Program, Vec<Diagnostic>> {
    check_with_workers(module, config, 0)
}

/// Zero selects the automatic limit. One keeps all checks on the caller.
pub fn check_with_workers(
    module: Module,
    config: Config,
    workers: usize,
) -> Result<Program, Vec<Diagnostic>> {
    let _phase = tep_frontend::profile::scope("semantic");
    let world = World::collect(module, config).map_err(|e| vec![e])?;
    check_world(world, workers, None, None)
}

fn check_world(
    mut world: World,
    workers: usize,
    previous: Option<&queries::Queries>,
    mut next: Option<(&mut queries::Queries, &mut Option<World>)>,
) -> Result<Program, Vec<Diagnostic>> {
    arguments::validate_defaults(&world).map_err(|e| vec![e])?;
    {
        let _phase = tep_frontend::profile::scope("constant_check");
        constants::validate(&world).map_err(|e| vec![e])?;
    }
    let mut functions = BTreeMap::new();
    let mut generated = vec![];
    let mut errors = vec![];
    let mut warnings = vec![];
    let mut retained = 0;
    for (name, result) in schedule::bodies(&world, workers, previous) {
        match result {
            Ok(checked) => {
                if world.items[name].attr("const").is_some()
                    && let Err(e) = constants::effects(&world, &checked.body)
                {
                    errors.push(e);
                    continue;
                }
                retained += checked.body.locals.len();
                if retained <= 65_536
                    && let Some((queries, _)) = &mut next
                {
                    queries::retain(&world, queries, name, &checked);
                }
                let Checked {
                    body,
                    warnings: mut w,
                    lifted,
                } = checked;
                if !world.functions[name]
                    .params
                    .values()
                    .any(|t| matches!(t, Ty::Param(_)))
                {
                    functions.insert(name.clone(), body);
                    generated.extend(lifted);
                }
                warnings.append(&mut w);
            }
            Err(err) => errors.push(err),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    if previous.is_none()
        && let Some((_, saved)) = next
    {
        *saved = Some(world.clone());
    }
    for (sig, body) in generated {
        world.functions.insert(body.name.clone(), sig);
        functions.insert(body.name.clone(), body);
    }
    specialize::expand(&mut world, &mut functions).map_err(|e| vec![e])?;
    // The build-time validation has no lifted roots, warnings or instances.
    // Materialize reachable concrete helpers here, transitively. Generic
    // specializations above always see the caller's real substitutions.
    let mut pending: Vec<_> = functions
        .keys()
        .filter(|k| !k.starts_with("__core.") && !world.builtin_methods.contains(*k))
        .cloned()
        .collect();
    let mut needed = std::collections::BTreeSet::new();
    while let Some(name) = pending.pop() {
        if !needed.insert(name.clone()) {
            continue;
        }
        if world.prevalidated
            && !functions.contains_key(&name)
            && (name.starts_with("__core.") || world.builtin_methods.contains(&name))
            && let Some(sig) = world.functions.get(&name)
            && let ItemKind::Function(f) = &world.items[&name].kind
            && let Some(stmts) = &f.body
        {
            let helper = Checker::new(&world, &name, sig)
                .function(f, stmts)
                .map_err(|e| vec![e])?;
            debug_assert!(helper.lifted.is_empty() && helper.body.instances.is_empty());
            functions.insert(name.clone(), helper.body);
        }
        if let Some(body) = functions.get(&name) {
            for inst in body.blocks.iter().flat_map(|b| &b.stmts) {
                match &inst.kind {
                    Op::Set(
                        _,
                        Rvalue::Call(key, _) | Rvalue::Function(key) | Rvalue::InvokeEnv(key, _),
                    ) => pending.push(key.clone()),
                    Op::Set(_, Rvalue::Object(_, _, keys) | Rvalue::BoxObject(_, keys)) => {
                        pending.extend(keys.iter().cloned())
                    }
                    _ => {}
                }
            }
        }
    }
    functions.retain(|name, _| needed.contains(name));
    let mut program = Program {
        world,
        functions,
        warnings,
    };
    crate::async_lower::lower_async_functions(&mut program).map_err(|e| vec![e])?;
    capabilities::validate(&program).map_err(|e| vec![e])?;
    Ok(program)
}

#[derive(Default)]
struct Scope {
    names: BTreeMap<String, Local>,
    guards: BTreeMap<String, place::Storage>,
    locals: Vec<Local>,
}

struct Loop {
    exit: BlockId,
    advance: BlockId,
    depth: usize,
}

#[derive(Clone)]
struct Checked {
    body: Body,
    warnings: Vec<Diagnostic>,
    lifted: Vec<(Signature, Body)>,
}
struct Checker<'a> {
    adapters: BTreeMap<Local, iterate::Adapter>,
    world: &'a World,
    sig: &'a Signature,
    body: Body,
    inf: Inference,
    current: BlockId,
    scopes: Vec<Scope>,
    loops: Vec<Loop>,
    unsafe_depth: usize,
    guarding: Option<Local>,
    lifted: Vec<(Signature, Body)>,
    warnings: Vec<Diagnostic>,
}

impl<'a> Checker<'a> {
    fn new(world: &'a World, name: &str, sig: &'a Signature) -> Self {
        Self {
            adapters: BTreeMap::new(),
            world,
            sig,
            body: Body {
                name: name.into(),
                locals: vec![],
                blocks: vec![BasicBlock::default()],
                args: sig.args.len(),
                drop_flags: 0,
                instances: BTreeMap::new(),
            },
            inf: Inference::default(),
            current: 0,
            scopes: vec![Scope::default()],
            loops: vec![],
            unsafe_depth: 0,
            guarding: None,
            lifted: vec![],
            warnings: vec![],
        }
    }
    fn function(mut self, f: &Function, stmts: &ast::Block) -> DResult<Checked> {
        let _phase = tep_frontend::profile::scope("body");
        for ((arg, _), ty) in f.args.iter().zip(&self.sig.args) {
            self.bind(arg, ty.clone(), false)?;
        }
        {
            let _phase = tep_frontend::profile::scope("lower_and_infer");
            self.statements(stmts)?;
        }
        if self.body.reachable()[self.current] && self.open() {
            if self.sig.output != Ty::Unit {
                return Err(Diagnostic::new(
                    "E0310",
                    self.sig.span,
                    format!(
                        "a path through '{}' ends without returning {}",
                        self.world.user_method_name(&self.body.name),
                        self.sig.output
                    ),
                )
                .help("return a value on every reachable path"));
            }
            let result = self.constant(Ty::Unit, Constant::Unit, self.sig.span);
            self.return_value(result, self.sig.span);
        }
        self.obligations()?;
        let mut lifted = std::mem::take(&mut self.lifted);
        for (_, body) in &mut lifted {
            std::mem::swap(&mut self.body, body);
            self.obligations()?;
            std::mem::swap(&mut self.body, body);
        }
        self.inf.finish()?;
        for (sig, body) in &mut lifted {
            for arg in sig.args.iter_mut().chain([&mut sig.output]) {
                *arg = self.inf.resolve(arg);
            }
            if !self.world.has_ref(&sig.output) {
                sig.result_life.clear();
            } else if sig.result_life.is_empty()
                || !self.world.shared_fn_result(&sig.args, &sig.output)
            {
                return Err(Diagnostic::new(
                    "E0411",
                    sig.span,
                    "closure result may contain a borrowed capture",
                )
                .help(
                    "return an owned value or borrow from shared inputs of a noncapturing closure",
                ));
            }
            std::mem::swap(&mut self.body, body);
            self.finish(sig)?;
            std::mem::swap(&mut self.body, body);
        }
        self.finish(self.sig)?;
        Ok(Checked {
            body: self.body,
            warnings: self.warnings,
            lifted,
        })
    }
    fn obligations(&mut self) -> DResult<()> {
        // Project after receiver inference and before defaulting free result variables.
        for (&dst, subs) in &self.body.instances {
            let span = self.body.locals[dst].span;
            for (id, actual) in subs {
                if let Some((bound, signature)) = self.world.traits.callables.get(id) {
                    let want = signature.substitute(subs);
                    let t = self.inf.resolve(actual);
                    let (actual_mode, found) = self.call_signature(&t, span)?;
                    if (bound == "Fn" && actual_mode != "Fn")
                        || (bound == "FnMut" && actual_mode == "FnOnce")
                    {
                        return Err(Diagnostic::new(
                            "E0501",
                            span,
                            format!("expected {bound}, closure requires {actual_mode}"),
                        )
                        .help("check which captures are mutated or consumed"));
                    }
                    self.inf.unify(&want, &found, span).map_err(|_| {
                        Diagnostic::new(
                            "E0501",
                            span,
                            format!(
                                "'{t}' does not satisfy {bound}, expected {want}, found {found}"
                            ),
                        )
                    })?;
                }
                if let Some(bounds) = self.world.traits.bounds.get(id) {
                    let receiver = self.inf.defaulted(actual);
                    for bound in bounds {
                        if let Some(fields) = self
                            .world
                            .traits
                            .projection_by_trait
                            .get(&(id.clone(), bound.clone()))
                        {
                            for (field, required) in fields {
                                let projected = self
                                    .world
                                    .projection(&receiver, bound, field)
                                    .ok_or_else(|| {
                                        Diagnostic::new(
                                            "E0501",
                                            span,
                                            format!(
                                                "cannot resolve associated type '{field}' for '{receiver}'"
                                            ),
                                        )
                                    })?;
                                let want = required.substitute(subs);
                                self.inf.unify(&want, &projected, span).map_err(|_| {
                                    Diagnostic::new(
                                        "E0501",
                                        span,
                                        format!(
                                            "associated type '{field}' of '{receiver}' must be {}, found {projected}",
                                            self.inf.defaulted(&want)
                                        ),
                                    )
                                })?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn finish(&mut self, sig: &Signature) -> DResult<()> {
        for local in &mut self.body.locals {
            local.ty = self.inf.resolve(&local.ty);
            local.ty.check_complexity(local.span)?;
            if !self.sig.params.values().any(|t| matches!(t, Ty::Param(_))) {
                self.world.layout(&local.ty, local.span)?;
            }
        }
        for (&dst, subs) in &mut self.body.instances {
            let span = self.body.locals[dst].span;
            for (key, t) in subs {
                *t = self.inf.resolve(t);
                let bounds = self.world.traits.bounds.get(key);
                let has_static = bounds.is_some_and(|b| b.contains("'static"));
                if self.world.has_ref(t)
                    && !matches!(t, Ty::Ref(..) | Ty::Tuple(_) | Ty::Adt(..) | Ty::Array(..))
                    && !(matches!(t, Ty::Closure(_))
                        && self.world.traits.callables.contains_key(key))
                    && !(matches!(t, Ty::Closure(_) | Ty::Future(_)) && has_static)
                {
                    return Err(Diagnostic::unsupported(
                        span,
                        "type argument containing a borrow",
                    ));
                }
                if let Some(bounds) = bounds {
                    for bound in bounds.iter().filter(|b| b.as_str() != "'static") {
                        match bound.as_str() {
                            "Send" => {
                                if !self.world.satisfies(t, "Send") {
                                    return Err(Diagnostic::new(
                                        "E0505",
                                        span,
                                        format!("'{t}' cannot be sent across threads"),
                                    ));
                                }
                            }
                            "Sync" => {
                                if !self.world.satisfies(t, "Sync") {
                                    return Err(Diagnostic::new(
                                        "E0505",
                                        span,
                                        format!("'{t}' cannot be shared across threads"),
                                    ));
                                }
                            }
                            _ => {
                                if !self.world.satisfies(t, bound) {
                                    return Err(Diagnostic::new(
                                        "E0501",
                                        span,
                                        format!("'{t}' does not satisfy '{bound}'"),
                                    ));
                                }
                            }
                        }
                    }
                    if has_static && (!self.world.is_static_ty(t) || self.world.has_ref(t)) {
                        return Err(Diagnostic::new(
                            "E0411",
                            span,
                            format!("'{t}' does not satisfy the 'static bound"),
                        ));
                    }
                }
            }
        }
        self.finalize()?;
        // Include implicit borrows from method receivers and patterns.
        for stmt in self.body.blocks.iter().flat_map(|b| &b.stmts) {
            if let Op::Set(_, Rvalue::Borrow(_, p) | Rvalue::Object(_, p, _)) = &stmt.kind
                && let Some((d, _)) = self.world.record_field(&self.body, p)
                && (d.storage.packed || d.storage.overlaps())
            {
                return Err(Diagnostic::new(
                    "E0610",
                    stmt.span,
                    "cannot borrow a packed, union or bitfield member",
                )
                .help("copy the field into a local before borrowing it"));
            }
        }
        {
            let _phase = tep_frontend::profile::scope("ownership");
            crate::borrowck::verify_signature(self.world, &self.body, sig)?;
        }
        let _phase = tep_frontend::profile::scope("cleanup");
        crate::cleanup::elaborate(self.world, &mut self.body);
        Ok(())
    }
    fn finalize(&mut self) -> DResult<()> {
        let locals = &self.body.locals;
        for block in &mut self.body.blocks {
            if matches!(block.term, Term::Open) {
                block.term = Term::Unreachable;
            }
            for stmt in &mut block.stmts {
                let Op::Set(dst, value) = &mut stmt.kind else {
                    continue;
                };
                let ty = &locals[dst.base].ty;
                match value {
                    Rvalue::Number(raw) => {
                        let constant = match ty {
                            Ty::Int(n) => Constant::Int(n.literal(
                                raw,
                                self.world.config.pointer_width,
                                stmt.span,
                            )?),
                            Ty::Float(width) => {
                                let raw = raw.replace('_', "");
                                let f = if *width == 32 {
                                    raw.parse::<f32>().ok().map(f64::from)
                                } else {
                                    raw.parse().ok()
                                };
                                Constant::Float(f.filter(|f| f.is_finite()).ok_or_else(|| {
                                    Diagnostic::new(
                                        "E0301",
                                        stmt.span,
                                        format!("literal out of range for {ty}"),
                                    )
                                })?)
                            }
                            _ => {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    stmt.span,
                                    "expected a numeric type",
                                ));
                            }
                        };
                        *value = Rvalue::Constant(constant)
                    }
                    Rvalue::Unary(op, arg) => {
                        let t = &locals[*arg].ty;
                        let ok = match op.as_str() {
                            "not" => *t == Ty::Bool,
                            "~" => matches!(t, Ty::Int(_)),
                            "-" => matches!(t, Ty::Int(Int { signed: true, .. }) | Ty::Float(_)),
                            _ => false,
                        };
                        if !ok {
                            return Err(bad_op(op, t, stmt.span));
                        }
                    }
                    Rvalue::Binary(op, a, _) => {
                        let t = &locals[*a].ty;
                        let ok = match op.as_str() {
                            "+" | "-" | "*" | "/" => t.numeric(),
                            "%" | "&" | "|" | "^" | "<<" | ">>" => matches!(t, Ty::Int(_)),
                            "<" | "<=" | ">" | ">=" => t.numeric() || *t == Ty::Char,
                            "==" | "!=" => {
                                t.numeric()
                                    || matches!(t, Ty::Bool | Ty::Char | Ty::Raw(..))
                                    || *t == Ty::text()
                            }
                            _ => false,
                        };
                        if !ok {
                            return Err(bad_op(op, t, stmt.span));
                        }
                    }
                    Rvalue::Builtin(Builtin::Swap, args) if matches!(&locals[args[1]].ty,Ty::Ref(_,t) if self.world.has_ref(t)) =>
                    {
                        return Err(Diagnostic::unsupported(
                            stmt.span,
                            "swapping reference-bearing values",
                        ));
                    }
                    Rvalue::Builtin(
                        Builtin::Insert | Builtin::TryPush | Builtin::Replace,
                        args,
                    ) if self.world.has_ref(&locals[*args.last().unwrap()].ty) => {
                        return Err(Diagnostic::unsupported(
                            stmt.span,
                            "storing borrowed elements with this operation",
                        ));
                    }
                    Rvalue::Builtin(Builtin::BufferClone, _) if ty.is_adt("Vec") => {
                        let elem = ty.sequence_item().unwrap();
                        if !self.world.copy(elem) || self.world.has_ref(elem) {
                            return Err(Diagnostic::unsupported(
                                stmt.span,
                                "cloning a vector of owners or references",
                            ));
                        }
                    }
                    Rvalue::Builtin(op @ (Builtin::Print(_) | Builtin::FormatAppend(_)), args) => {
                        if let Builtin::FormatAppend(spec) = op {
                            let mut ty = &locals[args[1]].ty;
                            while let Ty::Ref(_, inner) = ty {
                                ty = inner;
                            }
                            if spec.base != 0 && !matches!(ty, Ty::Int(_)) {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    stmt.span,
                                    "numeric bases require an integer",
                                ));
                            }
                            if spec.precision.is_some() && !matches!(ty, Ty::Float(_)) {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    stmt.span,
                                    "precision requires a floating-point value",
                                ));
                            }
                            if spec.align == b'0' && !ty.numeric() {
                                return Err(Diagnostic::new(
                                    "E0301",
                                    stmt.span,
                                    "zero padding requires a number",
                                ));
                            }
                        }
                        let t = &locals[*args.last().unwrap()].ty;
                        if !self.world.satisfies(t, "Display") {
                            return Err(Diagnostic::new(
                                "E0501",
                                stmt.span,
                                format!("'{t}' does not implement Display"),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn new_block(&mut self) -> BlockId {
        let id = self.body.blocks.len();
        self.body.blocks.push(BasicBlock::default());
        id
    }
    fn open(&self) -> bool {
        matches!(self.body.blocks[self.current].term, Term::Open)
    }
    fn end(&mut self, term: Term) {
        debug_assert!(self.open());
        self.body.blocks[self.current].term = term;
    }
    fn jump(&mut self, target: BlockId) {
        if self.open() {
            self.end(Term::Goto(target))
        }
    }
    fn emit(&mut self, kind: Op, span: Span) {
        self.body.blocks[self.current]
            .stmts
            .push(Instruction { span, kind });
    }
    fn set(&mut self, id: Local, value: Rvalue, span: Span) {
        self.emit(Op::Set(Place::new(id), value), span);
    }
    fn local(&mut self, ty: Ty, span: Span) -> Local {
        let id = self.body.locals.len();
        self.body.locals.push(LocalDecl {
            cursor: false,
            name: None,
            ty,
            mutable: false,
            span,
        });
        self.scopes.last_mut().unwrap().locals.push(id);
        id
    }
    fn bind(&mut self, name: &Name, ty: Ty, mutable: bool) -> DResult<Local> {
        if Ty::primitive(&name.kind).is_some() {
            return Err(Diagnostic::new(
                "E0202",
                name.span,
                "cannot rebind a primitive name",
            ));
        }
        if let Some(id) = self.scopes.last().unwrap().names.get(&name.kind) {
            return Err(duplicate(name, self.body.locals[*id].span));
        }
        if self.lookup(&name.kind).is_some() {
            self.warnings.push(Diagnostic::new(
                "W0202",
                name.span,
                format!("'{}' shadows an outer binding", name.kind),
            ));
        }
        let id = self.local(ty, name.span);
        self.body.locals[id].name = Some(name.kind.clone());
        self.body.locals[id].mutable = mutable;
        self.scopes
            .last_mut()
            .unwrap()
            .names
            .insert(name.kind.clone(), id);
        Ok(id)
    }
    fn lookup(&self, name: &str) -> Option<Local> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.names.get(name).copied())
    }
    fn value(&mut self, ty: Ty, rhs: Rvalue, span: Span) -> Local {
        let never = ty == Ty::Never;
        let id = self.local(ty, span);
        self.set(id, rhs, span);
        if never {
            self.end(Term::Unreachable);
            self.current = self.new_block();
        }
        id
    }
    fn constant(&mut self, ty: Ty, value: Constant, span: Span) -> Local {
        self.value(ty, Rvalue::Constant(value), span)
    }
    fn ty(&self, id: Local) -> Ty {
        self.inf.resolve(self.body.ty(id))
    }
    fn expect(&mut self, id: Local, ty: &Ty, span: Span) -> DResult<()> {
        if self.ty(id) == Ty::Never {
            return Ok(());
        }
        self.inf.unify(ty, self.body.ty(id), span)
    }
}

fn bad_op(op: &str, t: &Ty, span: Span) -> Diagnostic {
    Diagnostic::new(
        "E0301",
        span,
        format!("operator '{op}' does not accept '{t}'"),
    )
}
