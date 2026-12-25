//! Iterator contracts use checked method calls. Immediate sequence pipelines
//! fuse into one loop, with normal cleanup edges for every discarded item.
//! Stored and escaping lazy chains construct real nominal iterator ADTs.
use super::{expr::arity, place::Storage, *};
type Stage<'a> = (&'a Name, &'a [(Option<Name>, Expr)]);
pub(super) struct Adapter;
pub(super) struct Chain<'a> {
    saved: Option<Local>,
    base: &'a Expr,
    steps: Vec<Stage<'a>>,
}

impl Chain<'_> {
    pub(super) fn lazy(&self) -> bool {
        self.steps.last().is_none_or(|(m, _)| {
            matches!(
                m.kind.as_str(),
                "into_iter"
                    | "iter"
                    | "iter_lazy"
                    | "iter_mut"
                    | "map"
                    | "filter"
                    | "filter_map"
                    | "inspect"
                    | "take_while"
                    | "skip_while"
                    | "skip"
                    | "take"
                    | "enumerate"
                    | "chain"
                    | "zip"
                    | "rev"
                    | "flatten"
                    | "flat_map"
                    | "step_by"
                    | "copied"
                    | "cloned"
                    | "peekable"
                    | "cycle"
                    | "fuse"
                    | "intersperse"
                    | "map_while"
                    | "scan"
                    | "chunks"
                    | "windows"
            )
        })
    }
}
impl Checker<'_> {
    pub(super) fn chain<'e>(&self, mut e: &'e Expr) -> Option<Chain<'e>> {
        let mut steps = vec![];
        while let ExprKind::Call(callee, args) = &e.kind
            && let ExprKind::Field(base, method) = &callee.kind
        {
            if !matches!(
                method.kind.as_str(),
                "iter"
                    | "iter_lazy"
                    | "iter_mut"
                    | "into_iter"
                    | "chunks"
                    | "windows"
                    | "zip"
                    | "chain"
                    | "map"
                    | "filter_map"
                    | "take_while"
                    | "skip_while"
                    | "rev"
                    | "flatten"
                    | "flat_map"
                    | "step_by"
                    | "copied"
                    | "cloned"
                    | "peekable"
                    | "cycle"
                    | "fuse"
                    | "intersperse"
                    | "map_while"
                    | "scan"
                    | "inspect"
                    | "for_each"
                    | "product"
                    | "position"
                    | "reduce"
                    | "min"
                    | "max"
                    | "min_by"
                    | "max_by"
                    | "filter"
                    | "enumerate"
                    | "take"
                    | "skip"
                    | "find"
                    | "last"
                    | "nth"
                    | "partition"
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
            if matches!(
                method.kind.as_str(),
                "into_iter" | "iter" | "iter_lazy" | "iter_mut" | "chunks" | "windows"
            ) {
                steps.reverse();
                return Some(Chain {
                    base,
                    steps,
                    saved: None,
                });
            }
            e = base;
        }
        if !steps.is_empty()
            && let ExprKind::Name(n) = &e.kind
            && let Some(id) = self.lookup(n)
            && (self.adapters.contains_key(&id) || self.world.satisfies(&self.ty(id), "Iterator"))
        {
            steps.reverse();
            return Some(Chain {
                base: e,
                steps,
                saved: Some(id),
            });
        }
        None
    }

    fn chain_source<'e>(&self, e: &'e Expr) -> Option<&'e Expr> {
        let c = self.chain(e)?;
        (c.saved.is_none()
            && c.steps.len() == 1
            && c.steps[0].0.kind == "into_iter"
            && c.steps[0].1.is_empty())
        .then_some(c.base)
    }
    fn protocol(&mut self, id: Local, interface: &str, method: &str, span: Span) -> DResult<Local> {
        let ty = self.ty(id);
        if interface == "Iterator"
            && method == "next"
            && let Ty::Adt(adt, elems) = &ty
            && adt == "VecIntoIter"
        {
            let recv = self.borrow_storage(Storage::temp(id, ty.clone()), true, None, span)?;
            return Ok(self.value(
                Ty::option(elems[0].clone()),
                Rvalue::Builtin(Builtin::VecIntoIterNext, vec![recv]),
                span,
            ));
        }
        if interface == "Iterator"
            && method == "next"
            && let Ty::Adt(adt, elems) = &ty
            && adt == "SliceIterMut"
        {
            let recv = self.borrow_storage(Storage::temp(id, ty.clone()), true, None, span)?;
            return Ok(self.value(
                Ty::option(elems[0].clone().reference(true)),
                Rvalue::Builtin(Builtin::SliceIterMutNext, vec![recv]),
                span,
            ));
        }
        if !matches!(&ty, Ty::Adt(..) | Ty::Param(_)) {
            return Err(Diagnostic::unsupported(span, "abstract iterator receivers"));
        }
        if !self.world.satisfies(&ty, interface) {
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("'{ty}' must implement {interface}"),
            ));
        }
        let key = self.resolve_method_for_ty(&ty, method, Some(interface), span)?;
        let out = self.invoke(&key, Some(Storage::temp(id, ty.clone())), &[], span)?;
        if interface == "Iterator"
            && method == "next"
            && let Some(item_ty) = self.world.projection(&ty, "Iterator", "Item")
        {
            self.expect(out, &Ty::option(item_ty), span)?;
        }
        Ok(out)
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
    pub(super) fn sequence_owner(&mut self, id: Local, span: Span) -> Local {
        let ty = self.ty(id);
        if ty.is_adt("Vec") && !self.world.copy(ty.sequence_item().unwrap()) {
            let cursor = self.value(ty, Rvalue::Builtin(Builtin::IntoCursor, vec![id]), span);
            self.body.locals[cursor].cursor = true;
            cursor
        } else {
            id
        }
    }
    pub(super) fn cursor_next(&mut self, id: Local, ty: Ty, span: Span) -> DResult<Local> {
        if self.world.has_ref(&ty) {
            return Err(Diagnostic::unsupported(
                span,
                "owning iteration of reference-bearing elements",
            ));
        }
        let recv = self.borrow_storage(Storage::temp(id, self.ty(id)), true, None, span)?;
        debug_assert!(self.body.locals[id].cursor);
        Ok(self.value(ty, Rvalue::Builtin(Builtin::CursorNext, vec![recv]), span))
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
    fn lower_nominal_iter(&mut self, e: &Expr, span: Span) -> DResult<(Local, Ty)> {
        if let ExprKind::Binary(op, a, b) = &e.kind
            && op == ".."
        {
            let numeric = self.inf.fresh(Class::Integer, e.span);
            let lo = self.expr(a, Some(&numeric))?;
            let hi = self.expr(b, Some(&numeric))?;
            let t = self.inf.defaulted(&numeric);
            self.inf.unify(&numeric, &t, e.span)?;
            let it = self.value(
                Ty::adt("RangeIter", vec![t.clone()]),
                Rvalue::Aggregate(None, vec![lo, hi]),
                span,
            );
            return Ok((it, t));
        }
        let source = self.expr(e, None)?;
        let raw_ty = self.ty(source);
        let src_ty = self.inf.defaulted(&raw_ty);
        let _ = self.inf.unify(&raw_ty, &src_ty, span);
        if src_ty.is_adt("Vec") {
            let elem = src_ty.sequence_item().unwrap().clone();
            let it = self.value(
                Ty::adt("VecIntoIter", vec![elem.clone()]),
                Rvalue::Builtin(Builtin::VecIntoIterNew, vec![source]),
                span,
            );
            return Ok((it, elem));
        }
        if self.world.satisfies(&src_ty, "Iterator")
            || self.world.satisfies(&src_ty, "IntoIterator")
        {
            let it = self.prepare_iterator(source, span)?;
            let item = self
                .world
                .projection(&self.ty(it), "Iterator", "Item")
                .ok_or_else(|| Diagnostic::new("E0501", span, "expected an Iterator.Item type"))?;
            return Ok((it, item));
        }
        Err(Diagnostic::new(
            "E0501",
            span,
            "expected an iterator or sequence",
        ))
    }
    fn build_lazy_chain(
        &mut self,
        chain: &Chain<'_>,
        steps: &[Stage<'_>],
        span: Span,
    ) -> DResult<(Local, Ty)> {
        let zero = self.constant(Ty::USIZE, Constant::Int(0), span);
        let (mut cur, mut item, rest) = if let Some(saved) = chain.saved {
            let saved_ty = self.inf.defaulted(&self.ty(saved));
            let moved = self.value(saved_ty.clone(), Rvalue::Read(Place::new(saved)), span);
            let it = self.prepare_iterator(moved, span)?;
            let t = self
                .world
                .projection(&self.ty(it), "Iterator", "Item")
                .ok_or_else(|| Diagnostic::new("E0501", span, "expected an Iterator.Item type"))?;
            (it, t, steps)
        } else {
            let (start, args) = steps[0];
            match start.kind.as_str() {
                "chunks" | "windows" => {
                    arity(args.len(), 1, start.span)?;
                    let s = self.storage(chain.base, true)?.auto(span)?;
                    let Some(elem) = s.ty.sequence_item().cloned() else {
                        return Err(Diagnostic::new(
                            "E0501",
                            span,
                            "expected a sequence for chunks/windows",
                        ));
                    };
                    let size = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                    let pos = self.value(Ty::Bool, Rvalue::Binary(">".into(), size, zero), span);
                    self.value(Ty::Unit, Rvalue::Builtin(Builtin::Assert, vec![pos]), span);
                    let slice = self.value(
                        Ty::Slice(Box::new(elem.clone())).reference(false),
                        Rvalue::Slice(false, s.place, None),
                        span,
                    );
                    let adt = if start.kind == "chunks" {
                        "Chunks"
                    } else {
                        "Windows"
                    };
                    let it = self.value(
                        Ty::adt(adt, vec![elem.clone()]),
                        Rvalue::Aggregate(None, vec![slice, size, zero]),
                        span,
                    );
                    (it, Ty::Slice(Box::new(elem)).reference(false), &steps[1..])
                }
                "iter" | "iter_lazy" | "iter_mut" => {
                    arity(args.len(), 0, start.span)?;
                    let mutable = start.kind == "iter_mut";
                    let s = self.storage(chain.base, true)?.auto(span)?;
                    if let Some(key) =
                        self.world
                            .resolve_method_for_ty(&s.ty, &start.kind, None, start.span)?
                    {
                        let produced = self.invoke(&key, Some(s), args, span)?;
                        if steps.len() == 1 {
                            let t = self
                                .world
                                .projection(&self.ty(produced), "Iterator", "Item")
                                .unwrap_or(Ty::Unit);
                            return Ok((produced, t));
                        }
                        let it = self.prepare_iterator(produced, span)?;
                        let t = self
                            .world
                            .projection(&self.ty(it), "Iterator", "Item")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", span, "expected an Iterator.Item type")
                            })?;
                        (it, t, &steps[1..])
                    } else {
                        let Some(elem) = s.ty.sequence_item().cloned() else {
                            return Err(Diagnostic::new(
                                "E0501",
                                span,
                                "expected a sequence for iter/iter_mut",
                            ));
                        };
                        if mutable && !s.writable {
                            return Err(Diagnostic::new(
                                "E0401",
                                start.span,
                                "cannot mutably borrow an immutable value",
                            ));
                        }
                        if mutable {
                            let slice = self.value(
                                Ty::Slice(Box::new(elem.clone())).reference(true),
                                Rvalue::Slice(true, s.place, None),
                                span,
                            );
                            let it = self.value(
                                Ty::adt("SliceIterMut", vec![elem.clone()]),
                                Rvalue::Builtin(Builtin::SliceIterMutNew, vec![slice]),
                                span,
                            );
                            (it, elem.reference(true), &steps[1..])
                        } else {
                            let slice = self.value(
                                Ty::Slice(Box::new(elem.clone())).reference(false),
                                Rvalue::Slice(false, s.place, None),
                                span,
                            );
                            let len = self.value(
                                Ty::USIZE,
                                Rvalue::Len(Place::new(slice).project(Projection::Deref)),
                                span,
                            );
                            let it = self.value(
                                Ty::adt("SliceIter", vec![elem.clone()]),
                                Rvalue::Aggregate(None, vec![slice, zero, len]),
                                span,
                            );
                            (it, elem.reference(false), &steps[1..])
                        }
                    }
                }
                "into_iter" => {
                    arity(args.len(), 0, start.span)?;
                    let (it, t) = self.lower_nominal_iter(chain.base, span)?;
                    (it, t, &steps[1..])
                }
                _ => unreachable!(),
            }
        };
        for &(method, args) in rest {
            let site = method.span;
            let op = method.kind.as_str();
            if args.iter().any(|a| a.0.is_some()) {
                return Err(Diagnostic::new("E0301", site, "invalid iterator chain"));
            }
            arity(
                args.len(),
                match op {
                    "enumerate" | "rev" | "flatten" | "copied" | "cloned" | "peekable"
                    | "cycle" | "fuse" => 0,
                    "scan" => 2,
                    _ => 1,
                },
                site,
            )?;
            let cur_ty = self.ty(cur);
            match op {
                "map" => {
                    let out = self.inf.fresh(Class::Any, site);
                    let f = self.callback(&args[0].1, vec![item.clone()], out.clone())?;
                    let out_ty = self.inf.resolve(&out);
                    cur = self.value(
                        Ty::adt("Map", vec![cur_ty, self.ty(f), item, out_ty.clone()]),
                        Rvalue::Aggregate(None, vec![cur, f]),
                        site,
                    );
                    item = out_ty;
                }
                "filter" => {
                    let p =
                        self.callback(&args[0].1, vec![item.clone().reference(false)], Ty::Bool)?;
                    cur = self.value(
                        Ty::adt("Filter", vec![cur_ty, self.ty(p), item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, p]),
                        site,
                    );
                }
                "filter_map" => {
                    let out = self.inf.fresh(Class::Any, site);
                    let f =
                        self.callback(&args[0].1, vec![item.clone()], Ty::option(out.clone()))?;
                    let out_ty = self.inf.resolve(&out);
                    cur = self.value(
                        Ty::adt("FilterMap", vec![cur_ty, self.ty(f), item, out_ty.clone()]),
                        Rvalue::Aggregate(None, vec![cur, f]),
                        site,
                    );
                    item = out_ty;
                }
                "take" => {
                    let n = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                    cur = self.value(
                        Ty::adt("Take", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, n]),
                        site,
                    );
                }
                "skip" => {
                    let n = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                    cur = self.value(
                        Ty::adt("Skip", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, n]),
                        site,
                    );
                }
                "skip_while" | "take_while" => {
                    let p =
                        self.callback(&args[0].1, vec![item.clone().reference(false)], Ty::Bool)?;
                    let done = self.constant(Ty::Bool, Constant::Bool(false), site);
                    let name = if op == "skip_while" {
                        "SkipWhile"
                    } else {
                        "TakeWhile"
                    };
                    cur = self.value(
                        Ty::adt(name, vec![cur_ty, self.ty(p), item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, p, done]),
                        site,
                    );
                }
                "enumerate" => {
                    cur = self.value(
                        Ty::adt("Enumerate", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, zero]),
                        site,
                    );
                    item = Ty::Tuple(vec![Ty::USIZE, item]);
                }
                "inspect" => {
                    let f =
                        self.callback(&args[0].1, vec![item.clone().reference(false)], Ty::Unit)?;
                    cur = self.value(
                        Ty::adt("Inspect", vec![cur_ty, self.ty(f), item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, f]),
                        site,
                    );
                }
                "chain" => {
                    let (other, other_item) = self.lower_nominal_iter(&args[0].1, site)?;
                    self.inf.unify(&item, &other_item, site)?;
                    let first = self.value(
                        Ty::option(cur_ty.clone()),
                        Rvalue::Aggregate(Some(1), vec![cur]),
                        site,
                    );
                    cur = self.value(
                        Ty::adt("Chain", vec![cur_ty, self.ty(other), item.clone()]),
                        Rvalue::Aggregate(None, vec![first, other]),
                        site,
                    );
                }
                "zip" => {
                    let (other, other_item) = self.lower_nominal_iter(&args[0].1, site)?;
                    cur = self.value(
                        Ty::adt(
                            "Zip",
                            vec![cur_ty, self.ty(other), item.clone(), other_item.clone()],
                        ),
                        Rvalue::Aggregate(None, vec![cur, other]),
                        site,
                    );
                    item = Ty::Tuple(vec![item, other_item]);
                }
                "rev" => {
                    if !self.world.satisfies(&cur_ty, "DoubleEndedIterator") {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{cur_ty}' must implement DoubleEndedIterator for rev()"),
                        ));
                    }
                    cur = self.value(
                        Ty::adt("Rev", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur]),
                        site,
                    );
                }
                "flatten" => {
                    if self.world.satisfies(&item, "Iterator") {
                        let inner_item = self
                            .world
                            .projection(&item, "Iterator", "Item")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", site, "expected an Iterator.Item type")
                            })?;
                        let empty = self.value(
                            Ty::option(item.clone()),
                            Rvalue::Aggregate(Some(0), vec![]),
                            site,
                        );
                        cur = self.value(
                            Ty::adt("Flatten", vec![cur_ty, item, inner_item.clone()]),
                            Rvalue::Aggregate(None, vec![cur, empty]),
                            site,
                        );
                        item = inner_item;
                    } else if self.world.satisfies(&item, "IntoIterator") {
                        let inner_iter = self
                            .world
                            .projection(&item, "IntoIterator", "Iter")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", site, "expected an IntoIterator.Iter type")
                            })?;
                        let inner_item = self
                            .world
                            .projection(&inner_iter, "Iterator", "Item")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", site, "expected an Iterator.Item type")
                            })?;
                        let empty = self.value(
                            Ty::option(inner_iter.clone()),
                            Rvalue::Aggregate(Some(0), vec![]),
                            site,
                        );
                        cur = self.value(
                            Ty::adt(
                                "FlattenInto",
                                vec![cur_ty, item, inner_iter, inner_item.clone()],
                            ),
                            Rvalue::Aggregate(None, vec![cur, empty]),
                            site,
                        );
                        item = inner_item;
                    } else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!(
                                "'{item}' must implement Iterator or IntoIterator for flatten()"
                            ),
                        ));
                    }
                }
                "flat_map" => {
                    let out = self.inf.fresh(Class::Any, site);
                    let f = self.callback(&args[0].1, vec![item.clone()], out.clone())?;
                    let src_ty = self.inf.resolve(&out);
                    if self.world.satisfies(&src_ty, "Iterator") {
                        let inner_item = self
                            .world
                            .projection(&src_ty, "Iterator", "Item")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", site, "expected an Iterator.Item type")
                            })?;
                        let empty = self.value(
                            Ty::option(src_ty.clone()),
                            Rvalue::Aggregate(Some(0), vec![]),
                            site,
                        );
                        cur = self.value(
                            Ty::adt(
                                "FlatMap",
                                vec![cur_ty, self.ty(f), item, src_ty, inner_item.clone()],
                            ),
                            Rvalue::Aggregate(None, vec![cur, f, empty]),
                            site,
                        );
                        item = inner_item;
                    } else if self.world.satisfies(&src_ty, "IntoIterator") {
                        let inner_iter = self
                            .world
                            .projection(&src_ty, "IntoIterator", "Iter")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", site, "expected an IntoIterator.Iter type")
                            })?;
                        let inner_item = self
                            .world
                            .projection(&inner_iter, "Iterator", "Item")
                            .ok_or_else(|| {
                                Diagnostic::new("E0501", site, "expected an Iterator.Item type")
                            })?;
                        let empty = self.value(
                            Ty::option(inner_iter.clone()),
                            Rvalue::Aggregate(Some(0), vec![]),
                            site,
                        );
                        cur = self.value(
                            Ty::adt(
                                "FlatMapInto",
                                vec![
                                    cur_ty,
                                    self.ty(f),
                                    item,
                                    src_ty,
                                    inner_iter,
                                    inner_item.clone(),
                                ],
                            ),
                            Rvalue::Aggregate(None, vec![cur, f, empty]),
                            site,
                        );
                        item = inner_item;
                    } else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!(
                                "'{src_ty}' must implement Iterator or IntoIterator for flat_map()"
                            ),
                        ));
                    }
                }
                "step_by" => {
                    let step = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                    let pos = self.value(Ty::Bool, Rvalue::Binary(">".into(), step, zero), site);
                    self.value(Ty::Unit, Rvalue::Builtin(Builtin::Assert, vec![pos]), site);
                    let first = self.constant(Ty::Bool, Constant::Bool(true), site);
                    cur = self.value(
                        Ty::adt("StepBy", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, step, first]),
                        site,
                    );
                }
                "copied" => {
                    let Ty::Ref(_, inner) = &item else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("copied() requires reference items, found '{item}'"),
                        ));
                    };
                    if !self.world.copy(inner) {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{inner}' must implement Copy for copied()"),
                        ));
                    }
                    let elem = (**inner).clone();
                    cur = self.value(
                        Ty::adt("Copied", vec![cur_ty, elem.clone()]),
                        Rvalue::Aggregate(None, vec![cur]),
                        site,
                    );
                    item = elem;
                }
                "cloned" => {
                    let Ty::Ref(_, inner) = &item else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("cloned() requires reference items, found '{item}'"),
                        ));
                    };
                    let elem = self.inf.defaulted(inner);
                    self.inf.unify(inner, &elem, site)?;
                    if !self.world.satisfies(&elem, "Clone") {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{elem}' must implement Clone for cloned()"),
                        ));
                    }
                    cur = self.value(
                        Ty::adt("Cloned", vec![cur_ty, elem.clone()]),
                        Rvalue::Aggregate(None, vec![cur]),
                        site,
                    );
                    item = elem;
                }
                "peekable" => {
                    let none = self.value(
                        Ty::option(Ty::option(item.clone())),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    );
                    cur = self.value(
                        Ty::adt("Peekable", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, none]),
                        site,
                    );
                }
                "cycle" => {
                    if !self.world.satisfies(&cur_ty, "Clone") {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{cur_ty}' must implement Clone for cycle()"),
                        ));
                    }
                    let key = self.resolve_method_for_ty(&cur_ty, "clone", Some("Clone"), site)?;
                    let orig =
                        self.invoke(&key, Some(Storage::temp(cur, cur_ty.clone())), &[], site)?;
                    cur = self.value(
                        Ty::adt("Cycle", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![orig, cur]),
                        site,
                    );
                }
                "fuse" => {
                    let done = self.constant(Ty::Bool, Constant::Bool(false), site);
                    cur = self.value(
                        Ty::adt("Fuse", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, done]),
                        site,
                    );
                }
                "intersperse" => {
                    let elem = self.inf.defaulted(&item);
                    self.inf.unify(&item, &elem, site)?;
                    if !self.world.satisfies(&elem, "Clone") {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{elem}' must implement Clone for intersperse()"),
                        ));
                    }
                    item = elem;
                    let sep = self.expr(&args[0].1, Some(&item))?;
                    let none = self.value(
                        Ty::option(item.clone()),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    );
                    let need_sep = self.constant(Ty::Bool, Constant::Bool(false), site);
                    cur = self.value(
                        Ty::adt("Intersperse", vec![cur_ty, item.clone()]),
                        Rvalue::Aggregate(None, vec![cur, sep, none, need_sep]),
                        site,
                    );
                }
                "map_while" => {
                    let out = self.inf.fresh(Class::Any, site);
                    let f =
                        self.callback(&args[0].1, vec![item.clone()], Ty::option(out.clone()))?;
                    let out_ty = self.inf.resolve(&out);
                    let done = self.constant(Ty::Bool, Constant::Bool(false), site);
                    cur = self.value(
                        Ty::adt("MapWhile", vec![cur_ty, self.ty(f), item, out_ty.clone()]),
                        Rvalue::Aggregate(None, vec![cur, f, done]),
                        site,
                    );
                    item = out_ty;
                }
                "scan" => {
                    let state = self.expr(&args[0].1, None)?;
                    let st_ty = self.ty(state);
                    let out = self.inf.fresh(Class::Any, site);
                    let f = self.callback(
                        &args[1].1,
                        vec![st_ty.clone().reference(true), item.clone()],
                        Ty::option(out.clone()),
                    )?;
                    let out_ty = self.inf.resolve(&out);
                    cur = self.value(
                        Ty::adt(
                            "Scan",
                            vec![cur_ty, st_ty, self.ty(f), item, out_ty.clone()],
                        ),
                        Rvalue::Aggregate(None, vec![cur, state, f]),
                        site,
                    );
                    item = out_ty;
                }
                _ => return Err(unknown(op, site)),
            }
        }
        Ok((cur, item))
    }
    pub(super) fn pipeline(
        &mut self,
        chain: Chain<'_>,
        binding: Option<&Name>,
        body: Option<(&Pattern, &ast::Block)>,
        span: Span,
    ) -> DResult<Local> {
        if binding.is_some() || (body.is_none() && chain.lazy()) {
            let (it, _) = self.build_lazy_chain(&chain, &chain.steps, span)?;
            if let Some(name) = binding {
                let local = self.bind(name, self.ty(it), false)?;
                self.set(local, Rvalue::Read(Place::new(it)), span);
                return Ok(local);
            }
            return Ok(it);
        }
        let mut stages = vec![];
        let mut prior_item = None;
        let force_nominal = chain.steps.iter().rposition(|(m, _)| {
            matches!(
                m.kind.as_str(),
                "rev"
                    | "flatten"
                    | "flat_map"
                    | "peekable"
                    | "cycle"
                    | "fuse"
                    | "intersperse"
                    | "map_while"
                    | "scan"
                    | "chunks"
                    | "windows"
            )
        });
        let (mode, source, steps) = if let Some(k) = force_nominal {
            let (it, item) = self.build_lazy_chain(&chain, &chain.steps[..=k], span)?;
            prior_item = Some(item);
            (None, it, &chain.steps[k + 1..])
        } else if let Some(saved) = chain.saved {
            let moved = self.value(self.ty(saved), Rvalue::Read(Place::new(saved)), span);
            (None, moved, &chain.steps[..])
        } else {
            let (start, args) = chain.steps[0];
            arity(args.len(), 0, start.span)?;
            let mut mode = match start.kind.as_str() {
                "iter" | "iter_lazy" => Some(false),
                "iter_mut" => Some(true),
                _ => None,
            };
            let source = if let Some(m) = mode {
                let s = self.storage(chain.base, true)?.auto(span)?;
                if let Some(key) =
                    self.world
                        .resolve_method_for_ty(&s.ty, &start.kind, None, start.span)?
                {
                    let result = self.invoke(&key, Some(s), args, span)?;
                    if body.is_none() && chain.steps.len() == 1 {
                        return Ok(result);
                    }
                    mode = None;
                    result
                } else {
                    self.borrow_storage(s, m, None, span)?
                }
            } else {
                self.expr(chain.base, None)?
            };
            (mode, source, &chain.steps[1..])
        };
        let id = self.sequence_owner(source, span);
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
        let mut item = prior_item
            .unwrap_or_else(|| mode.map_or_else(|| elem.clone(), |m| elem.clone().reference(m)));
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
        let mut position = None;
        let mut partition_pair = None;
        let mut skip_flags = vec![];
        let mut step_rems = vec![];
        for (step_idx, &(method, args)) in steps.iter().enumerate() {
            let site = method.span;
            let op = method.kind.as_str();
            if terminal || args.iter().any(|a| a.0.is_some()) {
                return Err(Diagnostic::new("E0301", site, "invalid iterator chain"));
            }
            arity(
                args.len(),
                match op {
                    "count" | "sum" | "product" | "min" | "max" | "collect" | "enumerate"
                    | "last" | "copied" | "cloned" => 0,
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
                        || mode == Some(true)
                        || !stages.is_empty()
                        || companion.is_some()
                        || (mode.is_none() && !self.world.copy(&elem))
                    {
                        let prefix_len = if let Some(base_idx) = force_nominal {
                            base_idx + 1 + step_idx + 1
                        } else if chain.saved.is_some() {
                            step_idx + 1
                        } else {
                            step_idx + 2
                        };
                        let (it, _new_item) =
                            self.build_lazy_chain(&chain, &chain.steps[..prefix_len], span)?;
                        let tail = Chain {
                            saved: Some(it),
                            base: chain.base,
                            steps: chain.steps[prefix_len..].to_vec(),
                        };
                        return self.pipeline(tail, None, body, span);
                    }
                    let e = &args[0].1;
                    let (other, other_place) = if mode == Some(false) {
                        let Some(c) = self.chain(e).filter(|c| {
                            c.saved.is_none()
                                && c.steps.len() == 1
                                && c.steps[0].0.kind == "iter"
                                && c.steps[0].1.is_empty()
                        }) else {
                            return Err(Diagnostic::new(
                                "E0301",
                                site,
                                "expected another shared iter()",
                            ));
                        };
                        let storage = self.storage(c.base, true)?.auto(site)?;
                        let t = storage.ty.clone();
                        let second = self.borrow_storage(storage, false, None, site)?;
                        (t, Place::new(second).project(Projection::Deref))
                    } else {
                        let second = self.expr(self.chain_source(e).unwrap_or(e), None)?;
                        (self.ty(second), Place::new(second))
                    };
                    let other_elem = other
                        .sequence_item()
                        .filter(|t| mode.is_some() || self.world.copy(t))
                        .ok_or_else(|| {
                            Diagnostic::new("E0301", site, "incompatible iterator source")
                        })?
                        .clone();
                    let n = self.value(Ty::USIZE, Rvalue::Len(other_place.clone()), site);
                    if op == "chain" {
                        self.inf.unify(&elem, &other_elem, site)?;
                        len = self.value(Ty::USIZE, Rvalue::Binary("+".into(), first_len, n), site);
                    } else {
                        item = Ty::Tuple(vec![
                            item,
                            if mode.is_some() {
                                other_elem.clone().reference(false)
                            } else {
                                other_elem.clone()
                            },
                        ]);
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
                    companion = Some((op, other_place, other_elem));
                    continue;
                }
                "take" | "skip" => arg = self.expr(&args[0].1, Some(&Ty::USIZE))?,
                "step_by" => {
                    arg = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                    let pos = self.value(Ty::Bool, Rvalue::Binary(">".into(), arg, zero), site);
                    self.value(Ty::Unit, Rvalue::Builtin(Builtin::Assert, vec![pos]), site);
                    step_rems.push(self.constant(Ty::USIZE, Constant::Int(0), site));
                }
                "copied" => {
                    let Ty::Ref(_, inner) = &item else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("copied() requires reference items, found '{item}'"),
                        ));
                    };
                    if !self.world.copy(inner) {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{inner}' must implement Copy for copied()"),
                        ));
                    }
                    item = (**inner).clone();
                }
                "cloned" => {
                    let Ty::Ref(_, inner) = &item else {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("cloned() requires reference items, found '{item}'"),
                        ));
                    };
                    let elem = self.inf.defaulted(inner);
                    self.inf.unify(inner, &elem, site)?;
                    if !self.world.satisfies(&elem, "Clone") {
                        return Err(Diagnostic::new(
                            "E0501",
                            site,
                            format!("'{elem}' must implement Clone for cloned()"),
                        ));
                    }
                    item = elem;
                }
                "enumerate" => {
                    arg = self.constant(Ty::USIZE, Constant::Int(0), site);
                    item = Ty::Tuple(vec![Ty::USIZE, item]);
                }
                "inspect" | "for_each" => {
                    if op == "inspect" {
                        input[0] = item.clone().reference(false);
                    } else {
                        result = Some(self.constant(Ty::Unit, Constant::Unit, site));
                    }
                    arg = self.callback(&args[0].1, input, Ty::Unit)?;
                }
                "position" => {
                    position = Some(self.constant(Ty::USIZE, Constant::Int(0), site));
                    arg = self.callback(&args[0].1, input, Ty::Bool)?;
                    result = Some(self.value(
                        Ty::option(Ty::USIZE),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    ));
                }
                "last" => {
                    result = Some(self.value(
                        Ty::option(item.clone()),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    ));
                }
                "nth" => {
                    arg = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                    result = Some(self.value(
                        Ty::option(item.clone()),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    ));
                }
                "reduce" | "min" | "max" => {
                    if op == "reduce" {
                        input.push(item.clone());
                        arg = self.callback(&args[0].1, input, item.clone())?;
                    } else if !self.inf.defaulted(&item).numeric() {
                        return Err(Diagnostic::new(
                            "E0301",
                            site,
                            "min and max require numeric items",
                        ));
                    }
                    result = Some(self.value(
                        Ty::option(item.clone()),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    ));
                }
                "min_by" | "max_by" => {
                    let r = item.clone().reference(false);
                    arg =
                        self.callback(&args[0].1, vec![r.clone(), r], Ty::adt("Ordering", vec![]))?;
                    result = Some(self.value(
                        Ty::option(item.clone()),
                        Rvalue::Aggregate(Some(0), vec![]),
                        site,
                    ));
                }
                "partition" => {
                    arg =
                        self.callback(&args[0].1, vec![item.clone().reference(false)], Ty::Bool)?;
                    let vec_ty = Ty::vector(item.clone());
                    let yes_vec = self.alloc_fn("Vec.new", &[], Some(&vec_ty), site)?;
                    let no_vec = self.alloc_fn("Vec.new", &[], Some(&vec_ty), site)?;
                    partition_pair = Some((yes_vec, no_vec));
                    result = Some(self.local(Ty::Tuple(vec![vec_ty.clone(), vec_ty]), site));
                }
                "filter" | "find" | "take_while" | "skip_while" => {
                    arg =
                        self.callback(&args[0].1, vec![item.clone().reference(false)], Ty::Bool)?;
                    if op == "skip_while" {
                        skip_flags.push(self.constant(Ty::Bool, Constant::Bool(true), site));
                    }
                    if op == "find" {
                        result = Some(self.value(
                            Ty::option(item.clone()),
                            Rvalue::Aggregate(Some(0), vec![]),
                            site,
                        ))
                    }
                }
                "map" | "filter_map" => {
                    let output = self.inf.fresh(Class::Any, site);
                    let want = if op == "filter_map" {
                        Ty::option(output.clone())
                    } else {
                        output.clone()
                    };
                    arg = self.callback(&args[0].1, input, want)?;
                    item = self.inf.resolve(&output)
                }
                "any" | "all" => {
                    arg = self.callback(&args[0].1, input, Ty::Bool)?;
                    result = Some(self.constant(Ty::Bool, Constant::Bool(op == "all"), site));
                }
                "sum" | "product" => {
                    let ty = self.inf.defaulted(&item);
                    if !ty.numeric() {
                        return Err(Diagnostic::new(
                            "E0301",
                            site,
                            format!("{op} requires numeric items"),
                        ));
                    }
                    self.inf.unify(&item, &ty, site)?;
                    result = Some(self.value(
                        ty,
                        Rvalue::Number(if op == "sum" { "0" } else { "1" }.into()),
                        site,
                    ))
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
            stages.push((op.to_owned(), arg, site))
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
        for &(ref op, arg, site) in &stages {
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
            let read = |p| {
                if mode.is_some() {
                    Rvalue::Borrow(false, p)
                } else {
                    Rvalue::Read(p)
                }
            };
            let ty = |t: Ty| {
                if mode.is_some() {
                    t.reference(false)
                } else {
                    t
                }
            };
            if op == "zip" {
                let left = self.value(ty(elem), read(p), span);
                let right = self.value(ty(t), read(other.project(Projection::Index(index))), span);
                self.value(
                    Ty::Tuple(vec![self.ty(left), self.ty(right)]),
                    Rvalue::Aggregate(None, vec![left, right]),
                    span,
                )
            } else {
                let out = self.local(ty(elem), span);
                let first =
                    self.value(Ty::Bool, Rvalue::Binary("<".into(), index, first_len), span);
                let yes = self.new_block();
                let no = self.new_block();
                let done = self.new_block();
                self.end(Term::If(first, yes, no));
                self.current = yes;
                self.set(out, read(p), span);
                self.jump(done);
                self.current = no;
                let offset = self.value(
                    Ty::USIZE,
                    Rvalue::Binary("-".into(), index, first_len),
                    span,
                );
                self.set(out, read(other.project(Projection::Index(offset))), span);
                self.jump(done);
                self.current = done;
                out
            }
        } else if let Some(m) = mode {
            self.value(elem.reference(m), Rvalue::Borrow(m, p), span)
        } else if self.world.copy(&elem) {
            self.value(elem, Rvalue::Read(p), span)
        } else if seq.is_adt("Vec") {
            self.cursor_next(id, elem, span)?
        } else {
            return Err(Diagnostic::unsupported(span, "consuming array elements"));
        };
        let mut skip_iter = skip_flags.into_iter();
        let mut step_iter = step_rems.into_iter();
        for (op, arg, site) in stages {
            let op = op.as_str();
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
                "step_by" => {
                    let rem = step_iter.next().unwrap();
                    let skip = self.value(Ty::Bool, Rvalue::Binary(">".into(), rem, zero), site);
                    let yes = self.new_block();
                    let keep = self.new_block();
                    self.end(Term::If(skip, yes, keep));
                    self.current = yes;
                    self.bump(rem, "-", site);
                    self.cleanup(self.scopes.len() - 1, None, site);
                    self.jump(advance);
                    self.current = keep;
                    let one = self.constant(Ty::USIZE, Constant::Int(1), site);
                    let next_rem =
                        self.value(Ty::USIZE, Rvalue::Binary("-".into(), arg, one), site);
                    self.set(rem, Rvalue::Read(Place::new(next_rem)), site);
                }
                "copied" => {
                    let Ty::Ref(_, inner) = self.ty(value) else {
                        unreachable!()
                    };
                    value = self.value(
                        *inner,
                        Rvalue::Read(Place::new(value).project(Projection::Deref)),
                        site,
                    );
                }
                "cloned" => {
                    let Ty::Ref(_, inner) = self.ty(value) else {
                        unreachable!()
                    };
                    let elem = self.inf.defaulted(&inner);
                    let key = self.resolve_method_for_ty(&elem, "clone", Some("Clone"), site)?;
                    let target = Storage::temp(value, self.ty(value)).deref(site, false)?;
                    value = self.invoke(&key, Some(target), &[], site)?;
                }
                "skip_while" => {
                    let skipping = skip_iter.next().unwrap();
                    let check = self.new_block();
                    let keep = self.new_block();
                    self.end(Term::If(skipping, check, keep));
                    self.current = check;
                    let view = self.value(
                        self.ty(value).reference(false),
                        Rvalue::Borrow(false, Place::new(value)),
                        site,
                    );
                    let drop_it = self.apply_slot(arg, vec![view], site)?;
                    let yes = self.new_block();
                    let stop = self.new_block();
                    self.end(Term::If(drop_it, yes, stop));
                    self.current = yes;
                    self.cleanup(self.scopes.len() - 1, None, site);
                    self.jump(advance);
                    self.current = stop;
                    let false_const = self.constant(Ty::Bool, Constant::Bool(false), site);
                    self.set(skipping, Rvalue::Read(Place::new(false_const)), site);
                    self.jump(keep);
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
                "last" => {
                    self.set(result, Rvalue::Aggregate(Some(1), vec![value]), site);
                }
                "nth" => {
                    let hit = self.value(Ty::Bool, Rvalue::Binary("==".into(), arg, zero), site);
                    let found = self.new_block();
                    let skip_it = self.new_block();
                    self.end(Term::If(hit, found, skip_it));
                    self.current = found;
                    self.set(result, Rvalue::Aggregate(Some(1), vec![value]), site);
                    self.cleanup(self.scopes.len() - 1, None, site);
                    self.jump(exit);
                    self.current = skip_it;
                    self.bump(arg, "-", site);
                }
                "reduce" | "min" | "max" | "min_by" | "max_by" => {
                    let has = self.has_tag(&Place::new(result), 1, site);
                    let combine = self.new_block();
                    let first = self.new_block();
                    let done = self.new_block();
                    self.end(Term::If(has, combine, first));
                    self.current = first;
                    self.set(result, Rvalue::Aggregate(Some(1), vec![value]), site);
                    self.jump(done);
                    self.current = combine;
                    if op == "min_by" || op == "max_by" {
                        let payload_p = Place::new(result)
                            .project(Projection::Variant(1))
                            .project(Projection::Field(0));
                        let vr = self.value(
                            self.ty(value).reference(false),
                            Rvalue::Borrow(false, Place::new(value)),
                            site,
                        );
                        let ar = self.value(
                            self.ty(value).reference(false),
                            Rvalue::Borrow(false, payload_p),
                            site,
                        );
                        let ord = self.apply_slot(arg, vec![vr, ar], site)?;
                        self.emit(Op::End(ar), site);
                        self.emit(Op::End(vr), site);
                        let tag = if op == "min_by" { 0 } else { 2 };
                        let better = self.has_tag(&Place::new(ord), tag, site);
                        self.end(Term::If(better, first, done));
                        self.current = done;
                        continue;
                    }
                    let acc = self.take_payload(result, 1, site);
                    if op == "reduce" {
                        let reduced = self.apply_slot(arg, vec![acc, value], site)?;
                        self.set(result, Rvalue::Aggregate(Some(1), vec![reduced]), site);
                    } else {
                        let cmp = if op == "min" { "<" } else { ">" };
                        let better =
                            self.value(Ty::Bool, Rvalue::Binary(cmp.into(), value, acc), site);
                        let keep = self.new_block();
                        self.end(Term::If(better, first, keep));
                        self.current = keep;
                        self.set(result, Rvalue::Aggregate(Some(1), vec![acc]), site);
                    }
                    self.jump(done);
                    self.current = done;
                }
                "partition" => {
                    let (yes_vec, no_vec) = partition_pair.unwrap();
                    let view = self.value(
                        self.ty(value).reference(false),
                        Rvalue::Borrow(false, Place::new(value)),
                        site,
                    );
                    let ok = self.apply_slot(arg, vec![view], site)?;
                    let yes_b = self.new_block();
                    let no_b = self.new_block();
                    let done_b = self.new_block();
                    self.end(Term::If(ok, yes_b, no_b));
                    self.current = yes_b;
                    let ry = self.borrow_storage(
                        Storage::temp(yes_vec, self.ty(yes_vec)),
                        true,
                        None,
                        site,
                    )?;
                    self.value(
                        Ty::Unit,
                        Rvalue::Builtin(Builtin::Push, vec![ry, value]),
                        site,
                    );
                    self.jump(done_b);
                    self.current = no_b;
                    let rn = self.borrow_storage(
                        Storage::temp(no_vec, self.ty(no_vec)),
                        true,
                        None,
                        site,
                    )?;
                    self.value(
                        Ty::Unit,
                        Rvalue::Builtin(Builtin::Push, vec![rn, value]),
                        site,
                    );
                    self.jump(done_b);
                    self.current = done_b;
                }
                "position" => {
                    let i = position.unwrap();
                    let ok = self.apply_slot(arg, vec![value], site)?;
                    let found = self.new_block();
                    let missed = self.new_block();
                    self.end(Term::If(ok, found, missed));
                    self.current = found;
                    self.set(result, Rvalue::Aggregate(Some(1), vec![i]), site);
                    self.cleanup(self.scopes.len() - 1, None, site);
                    self.jump(exit);
                    self.current = missed;
                    self.bump(i, "+", site);
                }
                "filter_map" => {
                    let mapped = self.apply_slot(arg, vec![value], site)?;
                    let some = self.has_tag(&Place::new(mapped), 1, site);
                    self.branch_or_leave(some, false, advance, site);
                    value = self.take_payload(mapped, 1, site);
                }
                "for_each" => {
                    self.apply_slot(arg, vec![value], site)?;
                }
                "filter" | "find" | "take_while" | "inspect" => {
                    let view = self.value(
                        self.ty(value).reference(false),
                        Rvalue::Borrow(false, Place::new(value)),
                        site,
                    );
                    let ok = self.apply_slot(arg, vec![view], site)?;
                    if op != "inspect" {
                        self.branch_or_leave(
                            ok,
                            false,
                            if op == "take_while" { exit } else { advance },
                            site,
                        );
                    }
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
                "product" => self.set(result, Rvalue::Binary("*".into(), result, value), site),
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
        if let Some((yes_vec, no_vec)) = partition_pair {
            self.set(result, Rvalue::Aggregate(None, vec![yes_vec, no_vec]), span);
        }
        Ok(result)
    }
}
