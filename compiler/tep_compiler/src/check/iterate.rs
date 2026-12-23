//! Iterator contracts use checked method calls. Immediate sequence pipelines
//! fuse into one loop, with normal cleanup edges for every discarded item.
use super::{expr::arity, place::Storage, *};
type Stage<'a> = (&'a Name, &'a [(Option<Name>, Expr)]);
pub(super) struct Chain<'a> {
    base: &'a Expr,
    steps: Vec<Stage<'a>>,
}

pub(super) fn chain(mut e: &Expr) -> Option<Chain<'_>> {
    let mut steps = vec![];
    while let ExprKind::Call(callee, args) = &e.kind
        && let ExprKind::Field(base, method) = &callee.kind
    {
        if !matches!(
            method.kind.as_str(),
            "iter"
                | "iter_mut"
                | "into_iter"
                | "zip"
                | "chain"
                | "map"
                | "filter"
                | "enumerate"
                | "take"
                | "skip"
                | "find"
                | "sum"
                | "fold"
                | "count"
                | "collect"
                | "all"
                | "any"
        ) {
            return None;
        }
        steps.push((method, args.as_slice()));
        if matches!(method.kind.as_str(), "into_iter" | "iter" | "iter_mut") {
            steps.reverse();
            return Some(Chain { base, steps });
        }
        e = base;
    }
    None
}

fn chain_source(e: &Expr) -> Option<&Expr> {
    let c = chain(e)?;
    (c.steps.len() == 1 && c.steps[0].0.kind == "into_iter" && c.steps[0].1.is_empty())
        .then_some(c.base)
}

impl Checker<'_> {
    fn protocol(&mut self, id: Local, interface: &str, method: &str, span: Span) -> DResult<Local> {
        let ty = self.ty(id);
        let Ty::Adt(owner, _) = &ty else {
            return Err(Diagnostic::unsupported(span, "abstract iterator receivers"));
        };
        if !self.world.satisfies(&ty, interface) {
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("'{ty}' must implement {interface}"),
            ));
        }
        let key = self.resolve_method(owner, method, Some(interface), span)?;
        self.invoke(&key, Some(Storage::temp(id, ty)), &[], span)
    }
    fn prepare_iterator(&mut self, mut id: Local, span: Span) -> DResult<Local> {
        let ty = self.ty(id);
        if self.world.satisfies(&ty, "IntoIterator") {
            id = self.protocol(id, "IntoIterator", "into_iter", span)?;
            if self.world.projection(&ty, "IntoIterator", "Item")
                != self.world.projection(&self.ty(id), "Iterator", "Item")
            {
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    "IntoIterator.Item must match the iterator's Item",
                ));
            }
        }
        Ok(id)
    }
    pub(super) fn custom_loop(
        &mut self,
        id: Local,
        pat: &Pattern,
        body: &ast::Block,
        span: Span,
    ) -> DResult<()> {
        let id = self.prepare_iterator(id, span)?;
        let test = self.new_block();
        let run = self.new_block();
        let exit = self.new_block();
        self.jump(test);
        self.current = test;
        let next = self.protocol(id, "Iterator", "next", span)?;
        let some = self.has_tag(&Place::new(next), 1, span);
        self.end(Term::If(some, run, exit));
        self.current = run;
        self.loops.push(Loop {
            advance: test,
            exit,
            depth: self.scopes.len(),
        });
        self.scopes.push(Scope::default());
        let element = self.take_payload(next, 1, span);
        self.bind_pattern(pat, element, self.ty(element), false)?;
        self.statements(body)?;
        if self.open() {
            self.cleanup(self.scopes.len() - 1, None, span);
            self.jump(test)
        }
        self.scopes.pop();
        self.loops.pop();
        self.current = exit;
        Ok(())
    }
    pub(super) fn remove_first(&mut self, id: Local, ty: Ty, span: Span) -> DResult<Local> {
        if self.world.has_ref(&ty) {
            return Err(Diagnostic::unsupported(
                span,
                "owning iteration of reference-bearing elements",
            ));
        }
        let recv = self.borrow_storage(Storage::temp(id, self.ty(id)), true, None, span)?;
        let zero = self.constant(Ty::USIZE, Constant::Int(0), span);
        Ok(self.value(
            ty,
            Rvalue::Builtin(Builtin::Remove(false), vec![recv, zero]),
            span,
        ))
    }
    fn callback(&mut self, e: &Expr, inputs: Vec<Ty>, result: Ty) -> DResult<Local> {
        let signature = Ty::Fn(inputs, Box::new(result));
        let id = if let ExprKind::Closure(m, params, body) = &e.kind {
            self.closure(*m, params, body, Some(&signature), e.span)?
        } else {
            self.expr(e, None)?
        };
        let (mode, actual) = self.call_signature(&self.ty(id), e.span)?;
        if mode == "FnOnce" {
            return Err(Diagnostic::new(
                "E0501",
                e.span,
                "iteration requires a reusable callback",
            ));
        }
        self.inf.unify(&signature, &actual, e.span)?;
        Ok(id)
    }
    fn apply_slot(&mut self, id: Local, args: Vec<Local>, span: Span) -> DResult<Local> {
        let t = self.ty(id);
        let (_, Ty::Fn(inputs, result)) = self.call_signature(&t, span)? else {
            unreachable!()
        };
        for (&id, want) in args.iter().zip(&inputs) {
            self.expect(id, want, span)?
        }
        let rhs = if let Ty::Closure(env) = &t {
            let mut fields = self.environment_args(Storage::temp(id, t.clone()), env, span)?;
            fields.extend(args);
            Rvalue::InvokeEnv(env.symbol.clone(), fields)
        } else if matches!(t, Ty::Fn(..)) {
            Rvalue::Indirect(id, args)
        } else {
            return Err(Diagnostic::unsupported(span, "abstract pipeline callbacks"));
        };
        Ok(self.value(*result, rhs, span))
    }
    fn branch_or_leave(&mut self, test: Local, leave_on: bool, target: BlockId, span: Span) {
        let next = self.new_block();
        let leave = self.new_block();
        self.end(if leave_on {
            Term::If(test, leave, next)
        } else {
            Term::If(test, next, leave)
        });
        self.current = leave;
        self.cleanup(self.scopes.len() - 1, None, span);
        self.jump(target);
        self.current = next;
    }
    fn bump(&mut self, id: Local, op: &str, span: Span) {
        let one = self.constant(Ty::USIZE, Constant::Int(1), span);
        self.set(id, Rvalue::Binary(op.into(), id, one), span);
    }
    pub(super) fn pipeline(
        &mut self,
        chain: Chain<'_>,
        body: Option<(&Pattern, &ast::Block)>,
        span: Span,
    ) -> DResult<Local> {
        let (start, args) = chain.steps[0];
        arity(args.len(), 0, start.span)?;
        let mode = match start.kind.as_str() {
            "iter" => Some(false),
            "iter_mut" => Some(true),
            _ => None,
        };
        let id = if let Some(m) = mode {
            let s = self.storage(chain.base, true)?.auto(span)?;
            self.borrow_storage(s, m, None, span)?
        } else {
            self.expr(chain.base, None)?
        };
        let (seq, place) = if let Ty::Ref(_, t) = self.ty(id) {
            if mode.is_none() {
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    "use iter or iter_mut for a borrowed sequence",
                ));
            }
            (*t, Place::new(id).project(Projection::Deref))
        } else {
            (self.ty(id), Place::new(id))
        };
        let (elem, custom) = if let Some(t) = seq.sequence_item() {
            (t.clone(), None)
        } else if mode.is_none()
            && (self.world.satisfies(&seq, "Iterator")
                || self.world.satisfies(&seq, "IntoIterator"))
        {
            let iter = self.prepare_iterator(id, span)?;
            let t = self
                .world
                .projection(&self.ty(iter), "Iterator", "Item")
                .ok_or_else(|| Diagnostic::new("E0501", span, "expected an Iterator.Item type"))?;
            (t, Some(iter))
        } else {
            return Err(Diagnostic::new(
                "E0501",
                span,
                "expected an iterator or sequence",
            ));
        };
        let mut item = mode.map_or_else(|| elem.clone(), |m| elem.clone().reference(m));
        let mut stages = vec![];
        let mut terminal = false;
        let mut result = None;
        let zero = self.constant(Ty::USIZE, Constant::Int(0), span);
        let index = self.constant(Ty::USIZE, Constant::Int(0), span);
        let first_len = if custom.is_none() {
            self.value(Ty::USIZE, Rvalue::Len(place.clone()), span)
        } else {
            zero
        };
        let mut len = first_len;
        let mut companion = None;
        for &(method, args) in &chain.steps[1..] {
            let site = method.span;
            let op = method.kind.as_str();
            if terminal || args.iter().any(|a| a.0.is_some()) {
                return Err(Diagnostic::new("E0301", site, "invalid iterator chain"));
            }
            arity(
                args.len(),
                match op {
                    "count" | "sum" | "collect" | "enumerate" => 0,
                    "fold" => 2,
                    _ => 1,
                },
                site,
            )?;
            let mut arg = zero;
            let mut input = vec![item.clone()];
            match op {
                "chain" | "zip" => {
                    if custom.is_some()
                        || mode.is_some()
                        || !stages.is_empty()
                        || companion.is_some()
                        || !self.world.copy(&elem)
                    {
                        return Err(Diagnostic::unsupported(
                            site,
                            "zip or chain except as the first adapter over owned copyable elements",
                        ));
                    }
                    let e = &args[0].1;
                    let rhs = if let Some(other) = chain_source(e) {
                        other
                    } else {
                        e
                    };
                    let second = self.expr(rhs, None)?;
                    let other = self.ty(second);
                    let other_elem = other
                        .sequence_item()
                        .filter(|t| self.world.copy(t))
                        .ok_or_else(|| {
                            Diagnostic::new(
                                "E0301",
                                e.span,
                                "expected a sequence of copyable elements",
                            )
                        })?
                        .clone();
                    let n = self.value(Ty::USIZE, Rvalue::Len(Place::new(second)), site);
                    if op == "chain" {
                        self.inf.unify(&elem, &other_elem, site)?;
                        len = self.value(Ty::USIZE, Rvalue::Binary("+".into(), first_len, n), site);
                    } else {
                        item = Ty::Tuple(vec![item, other_elem.clone()]);
                        len = self.value(Ty::USIZE, Rvalue::Read(Place::new(first_len)), site);
                        let shorter =
                            self.value(Ty::Bool, Rvalue::Binary("<".into(), n, len), site);
                        let yes = self.new_block();
                        let done = self.new_block();
                        self.end(Term::If(shorter, yes, done));
                        self.current = yes;
                        self.set(len, Rvalue::Read(Place::new(n)), site);
                        self.jump(done);
                        self.current = done;
                    }
                    companion = Some((op, second, other_elem));
                    continue;
                }
                "take" | "skip" => arg = self.expr(&args[0].1, Some(&Ty::USIZE))?,
                "enumerate" => {
                    arg = self.constant(Ty::USIZE, Constant::Int(0), site);
                    item = Ty::Tuple(vec![Ty::USIZE, item]);
                }
                "filter" | "find" => {
                    arg =
                        self.callback(&args[0].1, vec![item.clone().reference(false)], Ty::Bool)?;
                    if op == "find" {
                        result = Some(self.value(
                            Ty::option(item.clone()),
                            Rvalue::Aggregate(Some(0), vec![]),
                            site,
                        ))
                    }
                }
                "map" => {
                    let output = self.inf.fresh(Class::Any, site);
                    arg = self.callback(&args[0].1, input, output.clone())?;
                    item = self.inf.resolve(&output)
                }
                "any" | "all" => {
                    arg = self.callback(&args[0].1, input, Ty::Bool)?;
                    result = Some(self.constant(Ty::Bool, Constant::Bool(op == "all"), site));
                }
                "sum" => {
                    let ty = self.inf.defaulted(&item);
                    if !ty.numeric() {
                        return Err(Diagnostic::new("E0301", site, "sum requires numeric items"));
                    }
                    self.inf.unify(&item, &ty, site)?;
                    result = Some(self.value(ty, Rvalue::Number("0".into()), site))
                }
                "fold" => {
                    let init = self.expr(&args[0].1, None)?;
                    input.insert(0, self.ty(init));
                    arg = self.callback(&args[1].1, input, self.ty(init))?;
                    result = Some(init);
                }
                "count" => result = Some(self.constant(Ty::USIZE, Constant::Int(0), site)),
                "collect" => {
                    result = Some(self.alloc_fn(
                        "Vec.new",
                        &[],
                        Some(&Ty::vector(item.clone())),
                        site,
                    )?)
                }
                _ => return Err(unknown(op, site)),
            }
            terminal = result.is_some();
            stages.push((op, arg, site))
        }
        if terminal == body.is_some() {
            return Err(Diagnostic::new(
                "E0501",
                span,
                "consume an iterator in a for loop or with a terminal operation",
            ));
        }
        let result = result.unwrap_or(zero);
        let test = self.new_block();
        let run = self.new_block();
        let advance = self.new_block();
        let exit = self.new_block();
        self.jump(test);
        self.current = test;
        for &(op, arg, site) in &stages {
            if op == "take" {
                let done = self.value(Ty::Bool, Rvalue::Binary("==".into(), arg, zero), site);
                let next = self.new_block();
                self.end(Term::If(done, exit, next));
                self.current = next;
            }
        }
        let next = custom
            .map(|iter| self.protocol(iter, "Iterator", "next", span))
            .transpose()?;
        let more = if let Some(n) = next {
            self.has_tag(&Place::new(n), 1, span)
        } else {
            self.value(Ty::Bool, Rvalue::Binary("<".into(), index, len), span)
        };
        self.end(Term::If(more, run, exit));
        self.current = run;
        self.loops.push(Loop {
            advance,
            exit,
            depth: self.scopes.len(),
        });
        self.scopes.push(Scope::default());
        let p = place.project(Projection::Index(index));
        let mut value = if let Some(n) = next {
            self.take_payload(n, 1, span)
        } else if let Some((op, other, t)) = companion {
            if op == "zip" {
                let left = self.value(elem.clone(), Rvalue::Read(p), span);
                let right = self.value(
                    t.clone(),
                    Rvalue::Read(Place::new(other).project(Projection::Index(index))),
                    span,
                );
                self.value(
                    Ty::Tuple(vec![elem, t]),
                    Rvalue::Aggregate(None, vec![left, right]),
                    span,
                )
            } else {
                let out = self.local(elem, span);
                let first =
                    self.value(Ty::Bool, Rvalue::Binary("<".into(), index, first_len), span);
                let yes = self.new_block();
                let no = self.new_block();
                let done = self.new_block();
                self.end(Term::If(first, yes, no));
                self.current = yes;
                self.set(out, Rvalue::Read(p), span);
                self.jump(done);
                self.current = no;
                let offset = self.value(
                    Ty::USIZE,
                    Rvalue::Binary("-".into(), index, first_len),
                    span,
                );
                self.set(
                    out,
                    Rvalue::Read(Place::new(other).project(Projection::Index(offset))),
                    span,
                );
                self.jump(done);
                self.current = done;
                out
            }
        } else if let Some(m) = mode {
            self.value(elem.reference(m), Rvalue::Borrow(m, p), span)
        } else if self.world.copy(&elem) {
            self.value(elem, Rvalue::Read(p), span)
        } else if seq.is_adt("Vec") {
            self.remove_first(id, elem, span)?
        } else {
            return Err(Diagnostic::unsupported(span, "consuming array elements"));
        };
        for (op, arg, site) in stages {
            match op {
                "take" => self.bump(arg, "-", site),
                "skip" => {
                    let skip = self.value(Ty::Bool, Rvalue::Binary(">".into(), arg, zero), site);
                    let yes = self.new_block();
                    let keep = self.new_block();
                    self.end(Term::If(skip, yes, keep));
                    self.current = yes;
                    self.bump(arg, "-", site);
                    self.cleanup(self.scopes.len() - 1, None, site);
                    self.jump(advance);
                    self.current = keep;
                }
                "enumerate" => {
                    value = self.value(
                        Ty::Tuple(vec![Ty::USIZE, self.ty(value)]),
                        Rvalue::Aggregate(None, vec![arg, value]),
                        site,
                    );
                    self.bump(arg, "+", site);
                }
                "filter" | "find" => {
                    let view = self.value(
                        self.ty(value).reference(false),
                        Rvalue::Borrow(false, Place::new(value)),
                        site,
                    );
                    let ok = self.apply_slot(arg, vec![view], site)?;
                    self.branch_or_leave(ok, false, advance, site);
                    if op == "find" {
                        self.set(result, Rvalue::Aggregate(Some(1), vec![value]), site);
                        self.cleanup(self.scopes.len() - 1, None, site);
                        self.jump(exit)
                    }
                }
                "map" => value = self.apply_slot(arg, vec![value], site)?,
                "all" | "any" => {
                    let ok = self.apply_slot(arg, vec![value], site)?;
                    self.set(result, Rvalue::Read(Place::new(ok)), site);
                    self.branch_or_leave(ok, op == "any", exit, site)
                }
                "count" => self.bump(result, "+", site),
                "sum" => self.set(result, Rvalue::Binary("+".into(), result, value), site),
                "fold" => {
                    let next = self.apply_slot(arg, vec![result, value], site)?;
                    self.set(result, Rvalue::Read(Place::new(next)), site)
                }
                "collect" => {
                    let recv = self.borrow_storage(
                        Storage::temp(result, self.ty(result)),
                        true,
                        None,
                        site,
                    )?;
                    self.value(
                        Ty::Unit,
                        Rvalue::Builtin(Builtin::Push, vec![recv, value]),
                        site,
                    );
                }
                _ => unreachable!(),
            }
        }
        if let Some((pat, stmts)) = body {
            self.bind_pattern(pat, value, self.ty(value), false)?;
            self.statements(stmts)?;
        }
        if self.open() {
            self.cleanup(self.scopes.len() - 1, None, span);
            self.jump(advance)
        }
        self.scopes.pop();
        self.loops.pop();
        self.current = advance;
        if custom.is_none() {
            self.bump(index, "+", span);
        }
        self.jump(test);
        self.current = exit;
        Ok(result)
    }
}
