//! Test a constructor before projecting its payload. Bindings are tentative while a
//! guard runs. Commit a move only on the successful edge.
use super::place::Storage;
use super::*;
use crate::coverage::{Shape, witness};

type MatchPlan<'a> = (Local, Storage, Option<bool>, Vec<(&'a Case, Vec<Shape>)>);

impl Checker<'_> {
    fn prepare_match<'a>(
        &mut self,
        expr: &Expr,
        cases: &'a [Case],
        span: Span,
    ) -> DResult<MatchPlan<'a>> {
        let _phase = tep_frontend::profile::scope("pattern_matching");
        let id = self.expr(expr, None)?;
        let (subject, mode) = self.match_subject(id, span)?;
        let ty = &subject.ty;
        let mut covered = vec![];
        let mut arms = vec![];
        for case in cases {
            let alternatives = self.patterns(&case.pat, ty)?;
            let mut expected = None;
            let mut reachable = false;
            for q in &alternatives {
                let mut names = BTreeMap::new();
                self.bindings(q, ty, &mut names)?;
                if expected.as_ref().is_some_and(|n| n != &names) {
                    return Err(Diagnostic::new(
                        "E0301",
                        case.pat.span,
                        "alternatives must bind the same names with matching types",
                    ));
                }
                expected = Some(names);
                if witness(self.world, ty, &covered, q, span)?.is_some() {
                    reachable = true
                }
            }
            if !reachable {
                return Err(Diagnostic::new(
                    "E0321",
                    case.pat.span,
                    "unreachable case, earlier patterns cover every matching value",
                ));
            }
            if case.guard.is_none() {
                covered.extend(alternatives.iter().cloned())
            }
            arms.push((case, alternatives));
        }
        if let Some(missing) = witness(self.world, ty, &covered, &Shape::Any, span)? {
            let witness = missing.describe(self.world, ty);
            return Err(Diagnostic::new(
                "E0320",
                Span {
                    end: span.start + 5,
                    ..span
                },
                format!("missing case '{witness}' for {ty}"),
            )
            .help(format!("add 'case {witness}:' and handle this value")));
        }
        Ok((id, subject, mode, arms))
    }

    fn run_guard(
        &mut self,
        q: &Shape,
        subject: &Storage,
        mode: Option<bool>,
        guard: &Expr,
        fail: BlockId,
    ) -> DResult<()> {
        self.scopes.push(Scope::default());
        self.guarding = Some(subject.place.base);
        self.commit(q, subject, mode, false, true)?;
        let value = self.expr(guard, Some(&Ty::Bool))?;
        self.guarding = None;
        self.cleanup(self.scopes.len() - 1, Some(value), guard.span);
        self.scopes.pop();
        let success = self.new_block();
        self.end(Term::If(value, success, fail));
        self.current = success;
        Ok(())
    }

    pub(super) fn choice(&mut self, expr: &Expr, cases: &[Case], span: Span) -> DResult<()> {
        let (id, subject, mode, arms) = self.prepare_match(expr, cases, span)?;
        let exit = self.new_block();
        for (case, alts) in arms {
            let next_case = self.new_block();
            for q in alts {
                let next_alt = self.new_block();
                self.test_shape(&q, &subject, next_alt, case.pat.span)?;
                if let Some(guard) = &case.guard {
                    self.run_guard(&q, &subject, mode, guard, next_case)?;
                }
                self.scopes.push(Scope::default());
                self.commit(&q, &subject, mode, false, false)?;
                self.statements(&case.body)?;
                if self.open() {
                    self.cleanup(self.scopes.len() - 1, None, case.pat.span);
                }
                self.scopes.pop();
                self.jump(exit);
                self.current = next_alt;
            }
            self.jump(next_case);
            self.current = next_case;
        }
        self.end(Term::Unreachable);
        self.current = exit;
        self.emit(Op::End(id), span);
        Ok(())
    }

    pub(super) fn match_expr(
        &mut self,
        expr: &Expr,
        cases: &[Case],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        let (id, subject, mode, arms) = self.prepare_match(expr, cases, span)?;
        let target = expected
            .cloned()
            .unwrap_or_else(|| self.inf.fresh(Class::Any, span));
        let result = self.local(target.clone(), span);
        let exit = self.new_block();
        let mut has_value_arm = false;
        for (case, alts) in arms {
            let next_case = self.new_block();
            for q in alts {
                let next_alt = self.new_block();
                self.test_shape(&q, &subject, next_alt, case.pat.span)?;
                if let Some(guard) = &case.guard {
                    self.run_guard(&q, &subject, mode, guard, next_case)?;
                }
                self.scopes.push(Scope::default());
                self.commit(&q, &subject, mode, false, false)?;
                if let Some((last, leading)) = case.body.split_last()
                    && matches!(last.kind, StmtKind::Expr(_) | StmtKind::Match(..))
                {
                    let leading_block = leading.to_vec();
                    self.statements(&leading_block)?;
                    let was_open = self.open();
                    if !was_open {
                        self.warnings.push(Diagnostic::new(
                            "W0310",
                            last.span,
                            "unreachable statement",
                        ));
                        self.current = self.new_block();
                    }
                    let val = match &last.kind {
                        StmtKind::Expr(tail) => self.expr(tail, Some(&target))?,
                        StmtKind::Match(inner_subj, inner_cases) => {
                            self.match_expr(inner_subj, inner_cases, Some(&target), last.span)?
                        }
                        _ => unreachable!(),
                    };
                    if self.open() {
                        if self.ty(val) == Ty::Never {
                            self.end(Term::Unreachable);
                        } else if was_open {
                            has_value_arm = true;
                            self.set(result, Rvalue::Read(Place::new(val)), last.span);
                        }
                    }
                } else {
                    self.statements(&case.body)?;
                    if self.open() {
                        has_value_arm = true;
                        self.inf.unify(&target, &Ty::Unit, case.pat.span)?;
                        let unit = self.constant(Ty::Unit, Constant::Unit, case.pat.span);
                        self.set(result, Rvalue::Read(Place::new(unit)), case.pat.span);
                    }
                }
                if self.open() {
                    self.cleanup(self.scopes.len() - 1, None, case.pat.span);
                }
                self.scopes.pop();
                self.jump(exit);
                self.current = next_alt;
            }
            self.jump(next_case);
            self.current = next_case;
        }
        self.end(Term::Unreachable);
        self.current = exit;
        if !has_value_arm {
            if expected.is_none() {
                self.inf.unify(&target, &Ty::Never, span)?;
            }
            self.end(Term::Unreachable);
            // The surrounding expression can still emit a return or a
            // binding. Keep that continuation open and unreachable, as
            // for other diverging expressions.
            self.current = self.new_block();
            return Ok(result);
        }
        self.emit(Op::End(id), span);
        Ok(result)
    }
    fn element_storage(
        &mut self,
        s: &Storage,
        i: usize,
        n: usize,
        rest: Option<usize>,
        span: Span,
    ) -> Storage {
        let index = if rest.is_some_and(|k| i >= k) {
            let len = self.value(Ty::USIZE, Rvalue::Len(s.place.clone()), span);
            let distance = self.constant(Ty::USIZE, Constant::Int((n - i) as u128), span);
            self.value(Ty::USIZE, Rvalue::Binary("-".into(), len, distance), span)
        } else {
            self.constant(Ty::USIZE, Constant::Int(i as u128), span)
        };
        self.emit(Op::Bounds(s.place.clone(), index), span);
        Storage {
            ty: s.ty.sequence_item().unwrap().clone(),
            place: s.place.clone().project(Projection::Index(index)),
            writable: s.writable,
        }
    }

    fn test_shape(&mut self, q: &Shape, s: &Storage, fail: BlockId, span: Span) -> DResult<()> {
        let (base, children) = match q {
            Shape::Any | Shape::Bind(_) => return Ok(()),
            Shape::At(_, sub) => return self.test_shape(sub, s, fail, span),
            Shape::Sequence(xs, rest) => {
                let len = self.value(Ty::USIZE, Rvalue::Len(s.place.clone()), span);
                let n = self.constant(Ty::USIZE, Constant::Int(xs.len() as u128), span);
                let op = if rest.is_some() { ">=" } else { "==" };
                let test = self.value(Ty::Bool, Rvalue::Binary(op.into(), len, n), span);
                let yes = self.new_block();
                self.end(Term::If(test, yes, fail));
                self.current = yes;
                for (i, p) in xs.iter().enumerate() {
                    let element = self.element_storage(s, i, xs.len(), *rest, span);
                    self.test_shape(p, &element, fail, span)?;
                }
                return Ok(());
            }
            Shape::Range(domain, lo, hi) => {
                let value = self.value(s.ty.clone(), Rvalue::Read(s.place.clone()), span);
                for (op, key) in [(">=", *lo), ("<=", *hi)] {
                    let bound = self.literal(&domain.literal(key), span);
                    self.expect(bound, &s.ty, span)?;
                    let test = self.value(Ty::Bool, Rvalue::Binary(op.into(), value, bound), span);
                    let yes = self.new_block();
                    self.end(Term::If(test, yes, fail));
                    self.current = yes;
                }
                return Ok(());
            }
            Shape::Lit(lit) => {
                let left = self.value(s.ty.clone(), Rvalue::Read(s.place.clone()), span);
                let right = self.literal(lit, span);
                self.expect(right, &s.ty, span)?;
                let test = self.value(Ty::Bool, Rvalue::Binary("==".into(), left, right), span);
                let yes = self.new_block();
                self.end(Term::If(test, yes, fail));
                self.current = yes;
                return Ok(());
            }
            Shape::Product(xs) => (s.clone(), xs),
            Shape::Variant(i, xs) => {
                let test = if let Some((def, _)) = self.world.def(&s.ty)
                    && let Some(ty) = def.repr.as_deref().and_then(Ty::primitive)
                {
                    let tag = self.value(ty.clone(), Rvalue::Tag(s.place.clone()), span);
                    let want =
                        self.constant(ty, Constant::Int(def.variants[*i].discriminant), span);
                    self.value(Ty::Bool, Rvalue::Binary("==".into(), tag, want), span)
                } else {
                    self.has_tag(&s.place, *i, span)
                };
                let yes = self.new_block();
                self.end(Term::If(test, yes, fail));
                self.current = yes;
                let mut payload = s.clone();
                payload.ty = Ty::tuple(self.world.payload(&s.ty, *i));
                payload.place.path.push(Projection::Variant(*i));
                (payload, xs)
            }
        };
        for (index, (p, ty)) in children.iter().zip(self.world.fields(&base.ty)).enumerate() {
            let child = Storage {
                ty,
                place: base.place.clone().project(Projection::Field(index)),
                writable: base.writable,
            };
            self.test_shape(p, &child, fail, span)?;
        }
        Ok(())
    }
    pub(super) fn has_tag(&mut self, p: &Place, index: usize, span: Span) -> Local {
        let tag = self.value(Ty::U32, Rvalue::Tag(p.clone()), span);
        let want = self.constant(Ty::U32, Constant::Int(index as u128), span);
        self.value(Ty::Bool, Rvalue::Binary("==".into(), tag, want), span)
    }
    pub(super) fn commit(
        &mut self,
        q: &Shape,
        s: &Storage,
        mode: Option<bool>,
        mutable: bool,
        guard: bool,
    ) -> DResult<()> {
        let (base, children) = match q {
            Shape::Any | Shape::Lit(_) | Shape::Range(..) => return Ok(()),
            Shape::At(name, sub) => {
                let mut names = BTreeMap::new();
                self.bindings(sub, &s.ty, &mut names)?;
                if !names.is_empty() {
                    if mode == Some(true) || mode.is_none() && !self.world.copy(&s.ty) {
                        return Err(Diagnostic::new(
                            "E0401",
                            name.span,
                            "cannot bind both an owner and its parts",
                        )
                        .help("match a shared reference to inspect both"));
                    }
                    self.commit(sub, s, mode, mutable, guard)?;
                }
                return self.commit(&Shape::Bind(name.clone()), s, mode, mutable, guard);
            }
            Shape::Sequence(xs, rest) => {
                let span = self.body.locals[s.place.base].span;
                for (i, sub) in xs.iter().enumerate() {
                    let mut names = BTreeMap::new();
                    let item = s.ty.sequence_item().unwrap();
                    self.bindings(sub, item, &mut names)?;
                    if names.is_empty() {
                        continue;
                    }
                    if mode.is_none() && !self.world.copy(item) {
                        return Err(Diagnostic::new(
                            "E0401",
                            span,
                            "cannot move out of an indexed element",
                        )
                        .help("match a shared reference to the sequence"));
                    }
                    let element = self.element_storage(s, i, xs.len(), *rest, span);
                    self.commit(sub, &element, mode, mutable, guard)?;
                }
                return Ok(());
            }
            Shape::Bind(name) => {
                if guard && mode.is_none() && !self.world.copy(&s.ty) {
                    let mut view = s.clone();
                    view.writable = false;
                    self.scopes
                        .last_mut()
                        .unwrap()
                        .guards
                        .insert(name.kind.clone(), view);
                    return Ok(());
                }
                let (ty, value) = if let Some(m) = mode {
                    (
                        s.ty.clone().reference(m && !guard),
                        Rvalue::Borrow(m && !guard, s.place.clone()),
                    )
                } else {
                    (s.ty.clone(), Rvalue::Read(s.place.clone()))
                };
                let local = self.bind(name, ty, mutable)?;
                self.set(local, value, name.span);
                return Ok(());
            }
            Shape::Product(xs) => (s.clone(), xs),
            Shape::Variant(i, xs) => {
                if xs.is_empty() {
                    return Ok(());
                }
                let ty = Ty::tuple(self.world.payload(&s.ty, *i));
                let mut base = s.clone();
                base.ty = ty.clone();
                if mode.is_none() && !guard {
                    let id = self.value(
                        ty,
                        Rvalue::Unpack(s.place.clone(), *i),
                        self.body.locals[s.place.base].span,
                    );
                    base.place = Place::new(id);
                } else {
                    base.place.path.push(Projection::Variant(*i))
                }
                (base, xs)
            }
        };
        for (i, (q, t)) in children.iter().zip(self.world.fields(&base.ty)).enumerate() {
            let field = Storage {
                ty: t,
                place: base.place.clone().project(Projection::Field(i)),
                writable: base.writable,
            };
            self.commit(q, &field, mode, mutable, guard)?;
        }
        Ok(())
    }
    pub(super) fn destructure(&mut self, pat: &Pattern, src: Local, mutable: bool) -> DResult<()> {
        let (s, mode) = self.match_subject(src, pat.span)?;
        let patterns = self.patterns(pat, &s.ty)?;
        if witness(self.world, &s.ty, &patterns, &Shape::Any, pat.span)?.is_some() {
            return Err(
                Diagnostic::new("E0320", pat.span, "this binding can fail to match")
                    .help("use match to handle other values"),
            );
        }
        if patterns.len() != 1 {
            return Err(Diagnostic::unsupported(
                pat.span,
                "alternatives in an irrefutable binding",
            ));
        }
        self.commit(&patterns[0], &s, mode, mutable, false)
    }
    pub(super) fn take_payload(&mut self, id: Local, index: usize, span: Span) -> Local {
        let fields = self.world.payload(&self.ty(id), index);
        let payload = self.value(
            Ty::tuple(fields.clone()),
            Rvalue::Unpack(Place::new(id), index),
            span,
        );
        self.value(
            fields[0].clone(),
            Rvalue::Read(Place::new(payload).project(Projection::Field(0))),
            span,
        )
    }
    pub(super) fn propagate(
        &mut self,
        e: &Expr,
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        // Only constrain direct outcome constructors. A call returning a
        // Result with a different error type still diagnoses at the '?'.
        let name = match &e.kind {
            ExprKind::Call(callee, _) => callee.path(),
            _ => e.path(),
        };
        let hint = match (&self.sig.output, name.as_deref(), expected) {
            (Ty::Adt(n, args), Some("Ok" | "Err" | ".Ok" | ".Err"), Some(t)) if n == "Result" => {
                Some(Ty::result(t.clone(), args[1].clone()))
            }
            (Ty::Adt(n, _), Some("Some" | "None" | ".Some" | ".None"), Some(t))
                if n == "Option" =>
            {
                Some(Ty::option(t.clone()))
            }
            _ => None,
        };
        let value = self.expr(e, hint.as_ref())?;
        let origin = self.ty(value);
        let result = &self.sig.output;
        let error = || {
            Diagnostic::new(
                "E0331",
                Span {
                    start: span.end - 1,
                    ..span
                },
                format!("cannot propagate '{origin}' from a function returning '{result}'"),
            )
        };
        let (Ty::Adt(name, fields), Ty::Adt(target, outs)) = (&origin, result) else {
            return Err(error());
        };
        if name != target || !matches!(name.as_str(), "Option" | "Result") {
            return Err(error());
        }
        let success = usize::from(name == "Option");
        if name == "Result" {
            self.inf
                .unify(&outs[1], &fields[1], span)
                .map_err(|_| error())?
        }
        let is_ok = self.has_tag(&Place::new(value), success, span);
        let ok = self.new_block();
        let fail = self.new_block();
        self.end(Term::If(is_ok, ok, fail));
        self.current = fail;
        let args = if name == "Result" {
            vec![self.take_payload(value, 1, span)]
        } else {
            vec![]
        };
        let returned = self.value(
            result.clone(),
            Rvalue::Aggregate(Some(1 - success), args),
            span,
        );
        self.return_value(returned, span);
        self.current = ok;
        Ok(self.take_payload(value, success, span))
    }
}
