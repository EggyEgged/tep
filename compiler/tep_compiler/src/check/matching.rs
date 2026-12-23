//! Test a constructor before projecting its payload. Bindings are tentative while a
//! guard runs. Commit a move only on the successful edge.
use super::place::Storage;
use super::*;
use crate::coverage::{Shape, witness};

impl Checker<'_> {
    pub(super) fn choice(&mut self, expr: &Expr, cases: &[Case], span: Span) -> DResult<()> {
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
        let exit = self.new_block();
        for (case, alts) in arms {
            let next_case = self.new_block();
            for q in alts {
                let next_alt = self.new_block();
                self.test_shape(&q, &subject, next_alt, case.pat.span)?;
                if let Some(guard) = &case.guard {
                    self.scopes.push(Scope::default());
                    self.guarding = Some(subject.place.base);
                    self.commit(&q, &subject, mode, false, true)?;
                    let value = self.expr(guard, Some(&Ty::Bool))?;
                    self.guarding = None;
                    self.cleanup(self.scopes.len() - 1, Some(value), guard.span);
                    self.scopes.pop();
                    let success = self.new_block();
                    self.end(Term::If(value, success, next_case));
                    self.current = success;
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
    fn test_shape(&mut self, q: &Shape, s: &Storage, fail: BlockId, span: Span) -> DResult<()> {
        let (base, children) = match q {
            Shape::Any | Shape::Bind(_) => return Ok(()),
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
                let test = self.has_tag(&s.place, *i, span);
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
            Shape::Any | Shape::Lit(_) => return Ok(()),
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
    pub(super) fn propagate(&mut self, e: &Expr, span: Span) -> DResult<Local> {
        let value = self.expr(e, None)?;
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
