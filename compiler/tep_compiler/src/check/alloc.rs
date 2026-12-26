//! Checked interfaces to the owned-buffer intrinsics. Acquire receiver loans before
//! evaluating any other argument, including expressions that could resize a vector.
use super::{expr::arity, place::Storage, *};

impl Checker<'_> {
    pub(super) fn alloc_fn(
        &mut self,
        name: &str,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Alloc, span, name)?;
        arity(
            args.len(),
            usize::from(!matches!(name, "Vec.new" | "String.new")),
            span,
        )?;
        let expected = expected.map(|t| self.inf.resolve(t));
        match name {
            "Box.new" => {
                if let Some(Ty::Adt(n, ts)) = &expected
                    && n == "Box"
                    && let Some(Ty::Dyn(trait_name)) = ts.first()
                {
                    let value = self.expr(&args[0].1, None)?;
                    let concrete = self.ty(value);
                    self.world.ensure_sized(&concrete, args[0].1.span)?;
                    let table = self.trait_vtable(&concrete, trait_name, true, span)?;
                    let boxed = self.value(
                        Ty::adt("Box", vec![concrete]),
                        Rvalue::Builtin(Builtin::BoxNew, vec![value]),
                        span,
                    );
                    return Ok(self.value(
                        Ty::adt("Box", vec![Ty::Dyn(trait_name.clone())]),
                        Rvalue::BoxObject(boxed, table),
                        span,
                    ));
                }
                let inner = if let Some(Ty::Adt(n, ts)) = &expected
                    && n == "Box"
                {
                    ts.first()
                } else {
                    None
                };
                let value = self.expr(&args[0].1, inner)?;
                Ok(self.value(
                    Ty::adt("Box", vec![self.ty(value)]),
                    Rvalue::Builtin(Builtin::BoxNew, vec![value]),
                    span,
                ))
            }
            "VecIntoIter.new" => {
                let inner = if let Some(Ty::Adt(n, ts)) = &expected
                    && n == "VecIntoIter"
                {
                    ts.first().cloned()
                } else {
                    None
                };
                let want = inner.map(Ty::vector);
                let vec_val = self.expr(&args[0].1, want.as_ref())?;
                let Ty::Adt(n, ts) = self.ty(vec_val) else {
                    return Err(Diagnostic::new("E0301", args[0].1.span, "expected a Vec"));
                };
                if n != "Vec" {
                    return Err(Diagnostic::new("E0301", args[0].1.span, "expected a Vec"));
                }
                Ok(self.value(
                    Ty::adt("VecIntoIter", ts),
                    Rvalue::Builtin(Builtin::VecIntoIterNew, vec![vec_val]),
                    span,
                ))
            }
            "String.from" => {
                let value = self.expr(&args[0].1, Some(&Ty::text()))?;
                Ok(self.value(
                    Ty::string(),
                    Rvalue::Builtin(Builtin::BufferClone, vec![value]),
                    span,
                ))
            }
            "String.from_utf8" => {
                let value = self.expr(&args[0].1, Some(&Ty::vector(Ty::U8)))?;
                Ok(self.value(
                    Ty::result(Ty::string(), Ty::string()),
                    Rvalue::Builtin(Builtin::DecodeUtf8, vec![value]),
                    span,
                ))
            }
            _ => {
                let cap = if args.is_empty() {
                    self.constant(Ty::USIZE, Constant::Int(0), span)
                } else {
                    self.expr(&args[0].1, Some(&Ty::USIZE))?
                };
                let ty = if matches!(name, "String.new" | "String.with_capacity") {
                    Ty::string()
                } else if let Some(t) = expected
                    && t.is_adt("Vec")
                {
                    t
                } else {
                    Ty::vector(self.inf.fresh(Class::Any, span))
                };
                Ok(self.value(ty, Rvalue::Builtin(Builtin::BufferNew, vec![cap]), span))
            }
        }
    }
    pub(super) fn contains_item(
        &mut self,
        obj: Storage,
        needle: &Expr,
        span: Span,
    ) -> DResult<Local> {
        let elem = obj.ty.sequence_item().unwrap().clone();
        let seq = self.borrow_storage(obj, false, None, span)?;
        let want = self.expr(needle, Some(&elem.clone().reference(false)))?;
        let target = self.value(
            elem.clone(),
            Rvalue::Read(Place::new(want).project(Projection::Deref)),
            span,
        );
        let p = Place::new(seq).project(Projection::Deref);
        let n = self.value(Ty::USIZE, Rvalue::Len(p.clone()), span);
        let i = self.constant(Ty::USIZE, Constant::Int(0), span);
        let one = self.constant(Ty::USIZE, Constant::Int(1), span);
        let found = self.constant(Ty::Bool, Constant::Bool(false), span);
        let test = self.new_block();
        let run = self.new_block();
        let next = self.new_block();
        let done = self.new_block();
        self.jump(test);
        self.current = test;
        let more = self.value(Ty::Bool, Rvalue::Binary("<".into(), i, n), span);
        self.end(Term::If(more, run, done));
        self.current = run;
        let value = self.value(elem, Rvalue::Read(p.project(Projection::Index(i))), span);
        self.set(found, Rvalue::Binary("==".into(), value, target), span);
        self.end(Term::If(found, done, next));
        self.current = next;
        self.set(i, Rvalue::Binary("+".into(), i, one), span);
        self.jump(test);
        self.current = done;
        Ok(found)
    }
    pub(super) fn buffer_method(
        &mut self,
        obj: &Storage,
        name: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Option<Local>> {
        let ty = &obj.ty;
        let string = ty.is_adt("String");
        if name == "push_display" && string {
            arity(args.len(), 1, span)?;
            // As for push_str, reserve the receiver before checking the
            // argument. Reuse interpolation's Display dispatch and checks.
            let recv = self.borrow_storage(obj.clone(), true, None, span)?;
            let arg = self.print_arg(&args[0].1)?;
            return Ok(Some(self.value(
                Ty::Unit,
                Rvalue::Builtin(
                    Builtin::FormatAppend(FormatSpec::default()),
                    vec![recv, arg],
                ),
                span,
            )));
        }
        if name == "as_str" && string {
            arity(args.len(), 0, span)?;
            return Ok(Some(self.value(
                Ty::text(),
                Rvalue::View(obj.place.clone()),
                span,
            )));
        }
        let elem = ty.sequence_item().cloned().unwrap_or(Ty::Char);
        if name == "insert" && !string {
            arity(args.len(), 2, span)?;
            let recv = self.borrow_storage(obj.clone(), true, None, span)?;
            let index = self.expr(&args[0].1, Some(&Ty::USIZE))?;
            let value = self.expr(&args[1].1, Some(&elem))?;
            return Ok(Some(self.value(
                Ty::Unit,
                Rvalue::Builtin(Builtin::Insert, vec![recv, index, value]),
                span,
            )));
        }
        let error = Ty::adt("AllocError", vec![]);
        let (builtin, mutable, input, output) = match name {
            "reserve" => (Builtin::Reserve(false), true, Some(Ty::USIZE), Ty::Unit),
            "try_reserve" => (
                Builtin::Reserve(true),
                true,
                Some(Ty::USIZE),
                Ty::result(Ty::Unit, error),
            ),
            "try_push" if !string => (
                Builtin::TryPush,
                true,
                Some(elem.clone()),
                Ty::result(Ty::Unit, Ty::Tuple(vec![error, elem])),
            ),
            "clear" => (Builtin::Clear, true, None, Ty::Unit),
            "push" if string => (Builtin::PushChar, true, Some(Ty::Char), Ty::Unit),
            "push_str" if string => (Builtin::PushStr, true, Some(Ty::text()), Ty::Unit),
            "push" => (Builtin::Push, true, Some(elem), Ty::Unit),
            "pop" if string => (Builtin::StringPop, true, None, Ty::option(Ty::Char)),
            "pop" => (Builtin::Pop, true, None, Ty::option(elem)),
            "truncate" if string => (Builtin::StringTruncate, true, Some(Ty::USIZE), Ty::Unit),
            "remove" | "swap_remove" if !string => (
                Builtin::Remove(name == "swap_remove"),
                true,
                Some(Ty::USIZE),
                elem,
            ),
            "capacity" => (Builtin::Capacity, false, None, Ty::USIZE),
            "clone" => (Builtin::BufferClone, false, None, ty.clone()),
            _ => return Ok(None),
        };
        arity(args.len(), usize::from(input.is_some()), span)?;
        let recv = self.borrow_storage(obj.clone(), mutable, None, span)?;
        let mut values = vec![recv];
        if let Some(want) = input {
            values.push(self.expr(&args[0].1, Some(&want))?)
        }
        Ok(Some(self.value(
            output,
            Rvalue::Builtin(builtin, values),
            span,
        )))
    }
    pub(super) fn format_text(&mut self, parts: &[FormatItem], span: Span) -> DResult<Local> {
        let buffer = self.alloc_fn("String.new", &[], None, span)?;
        for part in parts {
            let mut spec = FormatSpec::default();
            let arg = match part {
                FormatItem::Text(s) if s.is_empty() => continue,
                FormatItem::Text(s) => self.constant(Ty::text(), Constant::Text(s.clone()), span),
                FormatItem::Expr(e, options) => {
                    spec = *options;
                    self.print_arg(e)?
                }
            };
            let recv = self.value(
                Ty::string().reference(true),
                Rvalue::Borrow(true, Place::new(buffer)),
                span,
            );
            self.value(
                Ty::Unit,
                Rvalue::Builtin(Builtin::FormatAppend(spec), vec![recv, arg]),
                span,
            );
        }
        Ok(buffer)
    }
}
