use super::*;
impl Checker<'_> {
    pub(super) fn expr(&mut self, e: &Expr, expected: Option<&Ty>) -> DResult<Local> {
        let span = e.span;
        if let Some(path) = e.path()
            && self.lookup(&path).is_none()
            && self.guard_storage(&path).is_none()
        {
            if let Some(length) = self.sig.params.get(&format!("#{path}")) {
                // Abstract bodies are checked but never emitted. Rechecking each
                // specialization embeds its actual length with the target width.
                let value = match length {
                    Ty::Const(n) => *n as u128,
                    Ty::Param(_) => 0,
                    _ => return Err(Diagnostic::new("E0301", span, "invalid constant argument")),
                };
                let id = self.constant(Ty::USIZE, Constant::Int(value), span);
                if let Some(t) = expected {
                    self.expect(id, t, span)?
                }
                return Ok(id);
            }
            let key = if let Some(member) = path.strip_prefix("Self.")
                && let Some(Ty::Adt(owner, _)) = self.sig.params.get("Self")
                && let key = format!("{owner}.{member}")
                && self
                    .world
                    .items
                    .get(&key)
                    .is_some_and(|it| matches!(it.kind, ItemKind::Constant(..)))
            {
                key
            } else {
                self.world.canonical(&path, span)
            };
            if let Some(sig) = self.world.functions.get(&key) {
                if sig.async_ {
                    return Err(Diagnostic::new(
                        "E0340",
                        span,
                        "async functions cannot be used directly as function values",
                    )
                    .help("call the async function directly or wrap it in a closure"));
                }
                if sig.unsafe_
                    || sig.import.is_some()
                    || sig.export.is_some()
                    || (!sig.params.is_empty()
                        && !matches!(expected.map(|t| self.inf.resolve(t)), Some(Ty::Fn(..))))
                    || (self.world.has_ref(&sig.output)
                        && (!sig.params.is_empty()
                            || !self.world.shared_fn_result(&sig.args, &sig.output)))
                    || sig
                        .inputs
                        .iter()
                        .any(|m| m.values().any(|l| l == "'static"))
                {
                    return Err(Diagnostic::new(
                        "E0303",
                        span,
                        "expected a safe tep function with no static input and an owned or shared-input result, generic values require a concrete fn type",
                    ));
                }
                let subs = self.call_substitutions(sig, span);
                let ty = Ty::Fn(sig.args.clone(), Box::new(sig.output.clone())).substitute(&subs);
                if !subs.is_empty()
                    && let Some(Ty::Fn(args, out)) = expected.map(|t| self.inf.resolve(t))
                    && (self.world.has_ref(&out) || args.iter().any(|t| self.world.has_ref(t)))
                {
                    return Err(Diagnostic::unsupported(
                        span,
                        "generic function pointers with borrows",
                    ));
                }
                let id = self.value(ty, Rvalue::Function(key), span);
                if !subs.is_empty() {
                    self.body.instances.insert(id, subs);
                }
                if let Some(t) = expected {
                    self.expect(id, t, span)?
                }
                return Ok(id);
            }
            if matches!(
                self.world.items.get(&key).map(|item| &item.kind),
                Some(ItemKind::Constant(..))
            ) {
                let (ty, v) = self.world.constant(&key, span)?;
                let id = self.constant_value(ty, v, span);
                if let Some(t) = expected {
                    self.expect(id, t, span)?
                }
                return Ok(id);
            }
        }
        let mut id = match &e.kind {
            ExprKind::Lit(l) => self.literal(l, span),
            ExprKind::Format(parts) => self.format_text(parts, span)?,
            ExprKind::Try(x) => self.propagate(x, expected, span)?,
            ExprKind::Name(name)
                if self.lookup(name).is_none() && self.guard_storage(name).is_none() =>
            {
                self.constructor(name, None, expected, span)?
                    .ok_or_else(|| unknown(name, span))?
            }
            ExprKind::Field(base, field) if self.is_static_path(e) => {
                let path = self.world.canonical(&e.path().unwrap(), span);
                if let Some(Ty::Int(n)) = Ty::primitive(&base.path().unwrap())
                    && matches!(field.kind.as_str(), "MIN" | "MAX")
                {
                    let ptr = self.world.config.pointer_width;
                    let v = if field.kind == "MIN" {
                        n.min_bits(ptr)
                    } else {
                        n.max(ptr)
                    };
                    self.constant(Ty::Int(n), Constant::Int(v), span)
                } else {
                    self.constructor(&path, None, expected, span)?
                        .ok_or_else(|| unknown(&path, span))?
                }
            }
            ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Index(..) => {
                let s = self.storage(e, true)?;
                self.read_storage(s, span, expected)?
            }
            ExprKind::Unary(op, _) if op == "*" => {
                let s = self.storage(e, true)?;
                self.read_storage(s, span, expected)?
            }
            ExprKind::Unary(op, x) if op == "&" || op == "&mut" => {
                self.borrow_expr(x, op == "&mut", expected, span)?
            }
            ExprKind::Repeat(x, count) => self.repeat_array(x, count, expected, span)?,
            ExprKind::List(xs) => self.list(xs, expected, span)?,
            ExprKind::Tuple(xs) => self.tuple(xs, expected, span)?,
            ExprKind::Unary(op, x)
                if op == "-" && matches!(&x.kind, ExprKind::Lit(Literal::Int(_))) =>
            {
                let ExprKind::Lit(Literal::Int(n)) = &x.kind else {
                    unreachable!()
                };
                self.literal(&Literal::Int(format!("-{n}")), span)
            }
            ExprKind::Unary(op, x) => {
                let value = self.expr(x, None)?;
                let ty = self.ty(value);
                if matches!(ty, Ty::Adt(..) | Ty::Param(_)) {
                    self.arithmetic(op, super::place::Storage::temp(value, ty), None, span)?
                } else {
                    self.value(ty, Rvalue::Unary(op.clone(), value), span)
                }
            }
            ExprKind::Binary(op, a, b) if op == "and" || op == "or" => {
                self.logical(op, a, b, span)?
            }
            ExprKind::Binary(op, a, b)
                if matches!(op.as_str(), "==" | "!=" | ">" | "<" | ">=" | "<=") =>
            {
                self.compare(op, a, b, span)?
            }
            ExprKind::Binary(op, a, b) => {
                if matches!(op.as_str(), ".." | "..=") {
                    return Err(Diagnostic::unsupported(span, "a range outside iteration"));
                }
                let left = self.expr(a, None)?;
                let ty = self.ty(left);
                if matches!(ty, Ty::Adt(..) | Ty::Param(_)) {
                    self.arithmetic(op, super::place::Storage::temp(left, ty), Some(b), span)?
                } else {
                    let want = if matches!(op.as_str(), "<<" | ">>") {
                        Ty::U32
                    } else {
                        ty.clone()
                    };
                    let right = self.expr(b, Some(&want))?;
                    self.value(ty, Rvalue::Binary(op.clone(), left, right), span)
                }
            }
            ExprKind::Call(callee, args) => {
                if let Some(chain) = self.par_chain(e) {
                    self.par_pipeline(chain, span)?
                } else if let Some(chain) = self.chain(e) {
                    self.pipeline(chain, None, None, span)?
                } else {
                    self.call(callee, args, expected, span)?
                }
            }
            ExprKind::Await(inner) => {
                if !self.sig.async_ {
                    return Err(Diagnostic::new(
                        "E0340",
                        span,
                        "await expression is only allowed inside an async fn",
                    )
                    .help("mark the enclosing function with 'async fn'"));
                }
                let mut fut = self.expr(inner, None)?;
                let fut_ty = self.ty(fut);
                let out_ty = match &fut_ty {
                    Ty::Future(info) => info.output.clone(),
                    Ty::Adt(n, args)
                        if crate::concurrency::builtin_concurrency_adt(self.world, n)
                            == Some("Task")
                            && args.len() == 1 =>
                    {
                        let fut_ty = Ty::adt(
                            &super::async_rt::sibling_adt(n, "Future"),
                            vec![args[0].clone()],
                        );
                        fut = self.value(
                            fut_ty,
                            Rvalue::Builtin(Builtin::Async(AsyncOp::TaskJoin), vec![fut]),
                            span,
                        );
                        args[0].clone()
                    }
                    Ty::Adt(n, args)
                        if matches!(
                            crate::concurrency::builtin_concurrency_adt(self.world, n),
                            Some("Future" | "LocalFuture")
                        ) && args.len() == 1 =>
                    {
                        args[0].clone()
                    }
                    _ => {
                        return Err(Diagnostic::new(
                            "E0301",
                            inner.span,
                            format!("cannot await '{fut_ty}': expected a Future"),
                        ));
                    }
                };
                self.value(out_ty, Rvalue::Await(fut), span)
            }
            ExprKind::Match(subj, cases) => self.match_expr(subj, cases, expected, span)?,
            ExprKind::Closure(m, names, body) => self.closure(*m, names, body, expected, span)?,
        };
        if let Some(t) = expected {
            let want = self.inf.resolve(t);
            let got = self.ty(id);
            if let (Ty::Adt(wn, wargs), Ty::Adt(gn, gargs)) = (&want, &got)
                && wn == "Box"
                && gn == "Box"
                && let (Some(Ty::Dyn(trait_name)), Some(concrete)) = (wargs.first(), gargs.first())
                && !matches!(concrete, Ty::Dyn(_))
            {
                let table = self.trait_vtable(concrete, trait_name, true, span)?;
                id = self.value(want.clone(), Rvalue::BoxObject(id, table), span);
            }
            id = self.async_coerce_future(id, &want, span)?;
            self.expect(id, t, span)?;
        }
        Ok(id)
    }
    pub(super) fn constant_value(
        &mut self,
        t: Ty,
        v: crate::constants::Value,
        span: Span,
    ) -> Local {
        match v {
            crate::constants::Value::Scalar(c) => self.constant(t, c, span),
            crate::constants::Value::Fields(values) => {
                let fields = if let Ty::Array(elem, n) = &t {
                    vec![(**elem).clone(); *n]
                } else {
                    self.world.fields(&t)
                };
                let ids = fields
                    .into_iter()
                    .zip(values)
                    .map(|(ty, val)| self.constant_value(ty, val, span))
                    .collect();
                self.value(t, Rvalue::Aggregate(None, ids), span)
            }
        }
    }
    pub(super) fn literal(&mut self, l: &Literal, span: Span) -> Local {
        match l {
            Literal::Int(s) | Literal::Float(s) => {
                let class = if matches!(l, Literal::Int(_)) {
                    Class::Integer
                } else {
                    Class::Float
                };
                let ty = self.inf.fresh(class, span);
                self.value(ty, Rvalue::Number(s.clone()), span)
            }
            Literal::Text(s) => self.constant(Ty::text(), Constant::Text(s.clone()), span),
            Literal::Bool(b) => self.constant(Ty::Bool, Constant::Bool(*b), span),
            Literal::Char(c) => self.constant(Ty::Char, Constant::Char(*c), span),
        }
    }
    fn logical(&mut self, op: &str, a: &Expr, b: &Expr, span: Span) -> DResult<Local> {
        let is_or = op == "or";
        let left = self.expr(a, Some(&Ty::Bool))?;
        let rhs = self.new_block();
        let end = self.new_block();
        let result = self.constant(Ty::Bool, Constant::Bool(is_or), span);
        self.end(if is_or {
            Term::If(left, end, rhs)
        } else {
            Term::If(left, rhs, end)
        });
        self.current = rhs;
        let right = self.expr(b, Some(&Ty::Bool))?;
        self.set(result, Rvalue::Read(Place::new(right)), b.span);
        self.jump(end);
        self.current = end;
        Ok(result)
    }
}
pub(super) fn arity(found: usize, expected: usize, span: Span) -> DResult<()> {
    if found == expected {
        Ok(())
    } else {
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected {expected} arguments, found {found}"),
        ))
    }
}
