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
            StmtKind::Assign(dest, op, rhs) => {
                let storage = self.storage(dest, false)?;
                storage.writable(&self.body, dest.span)?;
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
        } else if let ExprKind::Binary(op, a, b) = &source.kind
            && op == ".."
        {
            let numeric = self.inf.fresh(Class::Integer, source.span);
            let index = self.expr(a, Some(&numeric))?;
            let limit = self.expr(b, Some(&numeric))?;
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
            Rvalue::Binary("<".into(), index, limit),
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
        if text_iter.is_none() {
            let one = self.constant(ty, Constant::Int(1), source.span);
            self.set(index, Rvalue::Binary("+".into(), index, one), source.span);
        }
        self.end(Term::Goto(test));
        self.current = exit;
        Ok(())
    }
}
