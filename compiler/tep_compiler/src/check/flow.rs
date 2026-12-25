use super::*;
impl Checker<'_> {
    pub(super) fn cleanup(&mut self, depth: usize, except: Option<Local>, span: Span) {
        let locals: Vec<_> = self.scopes[depth..]
            .iter()
            .rev()
            .flat_map(|s| s.locals.iter().rev().copied())
            .collect();
        for id in locals {
            if Some(id) != except {
                self.emit(Op::End(id), span)
            }
        }
    }
    pub(super) fn return_value(&mut self, id: Local, span: Span) {
        self.cleanup(0, Some(id), span);
        self.end(Term::Return(id));
    }
    fn scoped(&mut self, body: &ast::Block, span: Span) -> DResult<()> {
        self.scopes.push(Scope::default());
        self.statements(body)?;
        if self.open() {
            self.cleanup(self.scopes.len() - 1, None, span);
        }
        self.scopes.pop();
        Ok(())
    }
    pub(super) fn statements(&mut self, body: &ast::Block) -> DResult<()> {
        for stmt in body {
            if !self.open() {
                self.warnings
                    .push(Diagnostic::new("W0310", stmt.span, "unreachable statement"));
                self.current = self.new_block();
            }
            let before = self.scopes.last().unwrap().locals.len();
            self.statement(stmt)?;
            if self.open() {
                // A direct borrow in a binding retains its temporary until block exit.
                let extend = matches!(&stmt.kind,StmtKind::Bind{value:Expr{kind:ExprKind::Unary(op,_),..},..} if op=="&"||op=="&mut");
                if !extend {
                    self.end_temps(before, None, stmt.span)
                }
            }
        }
        Ok(())
    }
    fn end_temps(&mut self, before: usize, except: Option<Local>, span: Span) {
        let scope = self.scopes.last_mut().unwrap();
        let new = scope.locals.split_off(before);
        let mut dead = vec![];
        for id in new {
            if self.body.locals[id].name.is_some() || Some(id) == except {
                scope.locals.push(id)
            } else {
                dead.push(id)
            }
        }
        for id in dead.into_iter().rev() {
            self.emit(Op::End(id), span)
        }
    }
    fn condition(&mut self, e: &Expr) -> DResult<Local> {
        let before = self.scopes.last().unwrap().locals.len();
        let id = self.expr(e, Some(&Ty::Bool))?;
        self.end_temps(before, Some(id), e.span);
        Ok(id)
    }
    fn statement(&mut self, stmt: &Stmt) -> DResult<()> {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Pass => {}
            StmtKind::Bind {
                mutable,
                pat,
                ty,
                value,
            } => {
                let ty = ty
                    .as_ref()
                    .map(|t| self.world.value_with(t, &self.sig.params))
                    .transpose()?;
                let src = self.expr(value, ty.as_ref())?;
                let ty = ty.unwrap_or_else(|| self.ty(src));
                self.bind_pattern(pat, src, ty, *mutable)?;
            }
            StmtKind::Expr(expr) => {
                let id = self.expr(expr, None)?;
                if self.ty(id).is_adt("Result") {
                    return Err(Diagnostic::new("E0330", expr.span, "unused Result").help(
                        "match the result, propagate it with '?' or acknowledge it with 'let _ ='",
                    ));
                }
                if self.ty(id).is_adt("Option") {
                    self.warnings
                        .push(Diagnostic::new("W0330", expr.span, "unused Option"))
                }
                if let Ty::Adt(name, _) = self.ty(id)
                    && matches!(
                        crate::concurrency::builtin_concurrency_adt(self.world, &name),
                        Some("JoinHandle")
                    )
                {
                    self.warnings.push(Diagnostic::new(
                        "W0401",
                        expr.span,
                        "unused JoinHandle; thread will be detached on drop",
                    ));
                }
            }
            StmtKind::Return(expr) => {
                let id = if let Some(e) = expr {
                    self.expr(e, Some(&self.sig.output))?
                } else {
                    let id = self.constant(Ty::Unit, Constant::Unit, span);
                    self.expect(id, &self.sig.output, span)?;
                    id
                };
                self.return_value(id, span);
            }
            StmtKind::Assign(dest, op, rhs)
                if op == "=" && matches!(dest.kind, ExprKind::Tuple(_)) =>
            {
                let mut targets = vec![];
                let ty = self.tuple_targets(dest, Place::new(0), &mut targets)?;
                // Evaluate the complete right side before replacing any local.
                let tuple = self.expr(rhs, Some(&ty))?;
                for (target, mut field) in targets {
                    field.base = tuple;
                    self.emit(Op::Set(target, Rvalue::Read(field)), span);
                }
            }
            StmtKind::Assign(dest, op, rhs) => {
                let storage = self.storage(dest, false)?;
                storage.writable(&self.body, dest.span)?;
                if op != "=" && matches!(storage.ty, Ty::Adt(..) | Ty::Param(_)) {
                    self.arithmetic(op, storage, Some(rhs), span)?;
                    return Ok(());
                }
                let p = storage.place;
                let ty = storage.ty;
                self.world.ensure_sized(&ty, dest.span)?;
                self.emit(Op::Reserve(p.clone()), dest.span);
                let old = if op != "=" {
                    Some(self.value(ty.clone(), Rvalue::Read(p.clone()), dest.span))
                } else {
                    None
                };
                let op = op.trim_end_matches('=');
                let want = if matches!(op, "<<" | ">>") {
                    Ty::U32
                } else {
                    ty.clone()
                };
                let rhs = self.expr(rhs, Some(&want))?;
                let src = if let Some(old) = old {
                    self.value(ty, Rvalue::Binary(op.into(), old, rhs), span)
                } else {
                    rhs
                };
                self.emit(Op::Release(p.clone()), dest.span);
                self.emit(Op::Set(p, Rvalue::Read(Place::new(src))), span)
            }
            StmtKind::If(branches, fallback) => {
                let exit = self.new_block();
                for (condition, body) in branches {
                    let yes = self.new_block();
                    let no = self.new_block();
                    let test = self.condition(condition)?;
                    self.end(Term::If(test, yes, no));
                    self.current = yes;
                    self.scoped(body, span)?;
                    self.jump(exit);
                    self.current = no;
                }
                if let Some(body) = fallback {
                    self.scoped(body, span)?;
                }
                self.jump(exit);
                self.current = exit;
            }
            StmtKind::While(condition, body) => {
                let test = self.new_block();
                let run = self.new_block();
                let exit = self.new_block();
                self.jump(test);
                self.current = test;
                let value = self.condition(condition)?;
                if matches!(condition.kind, ExprKind::Lit(Literal::Bool(true))) {
                    self.end(Term::Goto(run))
                } else {
                    self.end(Term::If(value, run, exit))
                }
                self.current = run;
                self.loops.push(Loop {
                    advance: test,
                    exit,
                    depth: self.scopes.len(),
                });
                self.scoped(body, span)?;
                self.loops.pop();
                self.jump(test);
                self.current = exit;
            }
            StmtKind::For(pat, source, body) => self.for_loop(pat, source, body, span)?,
            StmtKind::Break | StmtKind::Continue => {
                let Some(Loop {
                    exit,
                    advance,
                    depth,
                }) = self.loops.last()
                else {
                    return Err(Diagnostic::new(
                        "E0311",
                        span,
                        "loop control outside a loop",
                    ));
                };
                let target = if matches!(stmt.kind, StmtKind::Break) {
                    *exit
                } else {
                    *advance
                };
                self.cleanup(*depth, None, span);
                self.end(Term::Goto(target));
            }
            StmtKind::Unsafe(block) => {
                self.unsafe_depth += 1;
                self.scoped(block, span)?;
                self.unsafe_depth -= 1;
            }
            StmtKind::Match(expr, cases) => self.choice(expr, cases, span)?,
        }
        Ok(())
    }
    fn tuple_targets(
        &mut self,
        dest: &Expr,
        path: Place,
        targets: &mut Vec<(Place, Place)>,
    ) -> DResult<Ty> {
        match &dest.kind {
            ExprKind::Tuple(xs) => {
                let fields = xs
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        self.tuple_targets(x, path.clone().project(Projection::Field(i)), targets)
                    })
                    .collect::<DResult<_>>()?;
                Ok(Ty::tuple(fields))
            }
            ExprKind::Name(_) => {
                let target = self.storage(dest, false)?;
                target.writable(&self.body, dest.span)?;
                if targets.iter().any(|(p, _)| *p == target.place) {
                    return Err(Diagnostic::new(
                        "E0301",
                        dest.span,
                        "duplicate tuple assignment target",
                    ));
                }
                targets.push((target.place, path));
                Ok(target.ty)
            }
            _ => Err(Diagnostic::new(
                "E0301",
                dest.span,
                "tuple assignment requires mutable local names",
            )),
        }
    }

    pub(super) fn repeat_array(
        &mut self,
        item: &Expr,
        count: &Name,
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        let length = self
            .world
            .length_argument(count, &self.sig.params, &mut vec![])?;
        let len = match &length {
            Ty::Const(n) => *n,
            // No abstract MIR is emitted. Check the one evaluated element and
            // enforce Copy here, then expand the aggregate at specialization.
            Ty::Param(_) => 1,
            _ => {
                return Err(Diagnostic::new(
                    "E0301",
                    count.span,
                    "expected an array length",
                ));
            }
        };
        // The aggregate MIR lists each operand, unlike the compact array type.
        if len > 65536 {
            return Err(Diagnostic::unsupported(
                count.span,
                "array repetition above 65536 elements",
            ));
        }
        let want = expected.map(|t| self.inf.resolve(t));
        let element = match &want {
            Some(Ty::Array(t, _) | Ty::BoundArray(t, _)) => Some(t.as_ref()),
            _ => None,
        };
        let id = self.expr(item, element)?;
        let ty = self.ty(id);
        if (len > 1 || matches!(length, Ty::Param(_))) && !self.world.copy(&ty) {
            return Err(Diagnostic::new(
                "E0401",
                item.span,
                "array repetition requires a Copy element",
            ));
        }
        Ok(self.value(
            Ty::array(ty, length),
            Rvalue::Aggregate(None, vec![id; len]),
            span,
        ))
    }

    pub(super) fn bind_pattern(
        &mut self,
        pat: &Pattern,
        src: Local,
        ty: Ty,
        mutable: bool,
    ) -> DResult<()> {
        match &pat.kind {
            PatKind::Wild => {
                if ty.is_adt("Result") {
                    self.warnings.push(Diagnostic::new(
                        "W0331",
                        pat.span,
                        "explicitly discarded Result",
                    ))
                }
                self.emit(Op::End(src), pat.span);
            }
            PatKind::Bind(name) => {
                let id = self.bind(&Name::new(name.clone(), pat.span), ty, mutable)?;
                self.set(id, Rvalue::Read(Place::new(src)), pat.span);
            }
            _ => self.destructure(pat, src, mutable)?,
        }
        Ok(())
    }
    fn for_loop(
        &mut self,
        pat: &Pattern,
        source: &Expr,
        body: &ast::Block,
        span: Span,
    ) -> DResult<()> {
        if let Some(chain) = self.chain(source) {
            self.pipeline(chain, None, Some((pat, body)), span)?;
            return Ok(());
        }
        let mut text_iter = None;
        let mut inclusive = false;
        let mut step = None;
        let range_source = if let ExprKind::Call(callee, args) = &source.kind
            && let ExprKind::Field(base, method) = &callee.kind
            && method.kind == "step_by"
            && matches!(&base.kind, ExprKind::Binary(op, _, _) if op == ".." || op == "..=")
        {
            super::expr::arity(args.len(), 1, source.span)?;
            if args[0].0.is_some() {
                return Err(Diagnostic::new(
                    "E0301",
                    source.span,
                    "pass the range step positionally",
                ));
            }
            (base.as_ref(), Some(&args[0].1))
        } else {
            (source, None)
        };
        let (index, limit, sequence) = if let ExprKind::Call(callee, args) = &source.kind
            && let ExprKind::Field(base, method) = &callee.kind
            && matches!(method.kind.as_str(), "lines" | "chars")
        {
            super::expr::arity(args.len(), 0, source.span)?;
            let s = self.storage(base, true)?.auto(base.span)?;
            if s.ty != Ty::Str && !s.ty.is_adt("String") {
                return Err(Diagnostic::new(
                    "E0301",
                    source.span,
                    "expected a string for text iteration",
                ));
            }
            let view = self.value(Ty::text(), Rvalue::View(s.place), source.span);
            let n = self.value(
                Ty::USIZE,
                Rvalue::Len(Place::new(view).project(Projection::Deref)),
                source.span,
            );
            let index = self.constant(Ty::USIZE, Constant::Int(0), source.span);
            text_iter = Some((view, method.kind == "lines"));
            (index, n, None)
        } else if let ExprKind::Binary(op, a, b) = &range_source.0.kind
            && matches!(op.as_str(), ".." | "..=")
        {
            let numeric = self.inf.fresh(Class::Integer, source.span);
            let index = self.expr(a, Some(&numeric))?;
            let limit = self.expr(b, Some(&numeric))?;
            inclusive = op == "..=";
            if let Some(e) = range_source.1 {
                let stride = self.expr(e, Some(&numeric))?;
                let zero = self.constant(numeric, Constant::Int(0), e.span);
                let valid = self.value(Ty::Bool, Rvalue::Binary(">".into(), stride, zero), e.span);
                self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Assert, vec![valid]),
                    e.span,
                );
                step = Some(stride);
            }
            (index, limit, None)
        } else {
            let source_id = self.expr(source, None)?;
            let source_ty = self.ty(source_id);
            if !source_ty.is_adt("Vec")
                && (self.world.satisfies(&source_ty, "Iterator")
                    || self.world.satisfies(&source_ty, "IntoIterator"))
            {
                return self.custom_loop(source_id, pat, body, span);
            }
            let id = self.sequence_owner(source_id, source.span);
            let it = self.ty(id);
            let (seq, mode, place) = match it {
                Ty::Ref(m, inner) => (*inner, Some(m), Place::new(id).project(Projection::Deref)),
                t => (t, None, Place::new(id)),
            };
            let Some(elem) = seq.sequence_item().cloned() else {
                return Err(Diagnostic::new(
                    "E0501",
                    source.span,
                    format!("'{seq}' is not iterable"),
                ));
            };
            if mode.is_none() && !self.world.copy(&elem) && !seq.is_adt("Vec") {
                return Err(Diagnostic::unsupported(
                    source.span,
                    "owning iteration of noncopyable elements",
                ));
            }
            let start = self.constant(Ty::USIZE, Constant::Int(0), source.span);
            let end = self.value(Ty::USIZE, Rvalue::Len(place.clone()), source.span);
            (start, end, Some((place, mode, elem)))
        };
        let ty = self.ty(index);
        let test = self.new_block();
        let run = self.new_block();
        let advance = self.new_block();
        let exit = self.new_block();
        self.jump(test);
        self.current = test;
        let more = self.value(
            Ty::Bool,
            Rvalue::Binary(if inclusive { "<=" } else { "<" }.into(), index, limit),
            source.span,
        );
        self.end(Term::If(more, run, exit));
        self.current = run;
        self.loops.push(Loop {
            advance,
            exit,
            depth: self.scopes.len(),
        });
        self.scopes.push(Scope::default());
        let element = if let Some((view, lines)) = text_iter {
            self.value(
                if lines { Ty::text() } else { Ty::Char },
                Rvalue::Builtin(
                    if lines {
                        Builtin::NextLine
                    } else {
                        Builtin::NextChar
                    },
                    vec![view, index],
                ),
                pat.span,
            )
        } else if let Some((seq, mode, t)) = sequence {
            // The preceding comparison proves the index is in bounds. The source is
            // evaluated once and its loan covers every future iterator access.
            let p = seq.clone().project(Projection::Index(index));
            if let Some(m) = mode {
                self.value(t.reference(m), Rvalue::Borrow(m, p), pat.span)
            } else if !self.world.copy(&t) {
                self.cursor_next(seq.base, t, pat.span)?
            } else {
                self.value(t, Rvalue::Read(p), pat.span)
            }
        } else {
            self.value(ty.clone(), Rvalue::Read(Place::new(index)), pat.span)
        };
        self.bind_pattern(pat, element, self.ty(element), false)?;
        self.statements(body)?;
        if self.open() {
            self.cleanup(self.scopes.len() - 1, None, span);
        }
        self.scopes.pop();
        self.loops.pop();
        self.jump(advance);
        self.current = advance;
        if let Some(stride) = step {
            // Overshooting the maximum is a normal end condition.
            let next = self.value(
                Ty::option(ty),
                Rvalue::Builtin(Builtin::Checked("add".into()), vec![index, stride]),
                source.span,
            );
            let more = self.has_tag(&Place::new(next), 1, source.span);
            let update = self.new_block();
            self.end(Term::If(more, update, exit));
            self.current = update;
            let value = self.take_payload(next, 1, source.span);
            self.set(index, Rvalue::Read(Place::new(value)), source.span);
        } else if text_iter.is_none() {
            if inclusive {
                let done = self.value(
                    Ty::Bool,
                    Rvalue::Binary("==".into(), index, limit),
                    source.span,
                );
                let update = self.new_block();
                self.end(Term::If(done, exit, update));
                self.current = update;
            }
            let one = self.constant(ty, Constant::Int(1), source.span);
            self.set(index, Rvalue::Binary("+".into(), index, one), source.span);
        }
        self.end(Term::Goto(test));
        self.current = exit;
        Ok(())
    }
}
