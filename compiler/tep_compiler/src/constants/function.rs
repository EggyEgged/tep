//! Const functions have ordinary checked run-time bodies. This interpreter
//! only ever operates on initialized, self-contained compile-time values.
use super::*;

pub(super) struct Binding {
    name: String,
    mutable: bool,
    pub(super) ty: Ty,
    pub(super) value: Value,
}

enum Flow {
    Next,
    Return(Value),
    Break,
    Continue,
}

impl Evaluator<'_> {
    pub(super) fn binding(&self, name: &str) -> Option<usize> {
        self.locals.iter().rposition(|local| local.name == name)
    }

    pub(super) fn index(&mut self, expr: &Expr, n: usize) -> DResult<usize> {
        if let Value::Scalar(Constant::Int(index)) = self.expression(expr, Some(&Ty::USIZE))?.1
            && index < n as u128
        {
            return Ok(index as usize);
        }
        Err(Diagnostic::new(
            "E0301",
            expr.span,
            "constant array index out of bounds",
        ))
    }

    fn annotation(&mut self, ty: &Type) -> DResult<Ty> {
        let t = self.world.ty_inner(ty, &self.params, self.stack)?;
        self.world.ensure_sized(&t, ty.span)?;
        Ok(t)
    }

    fn condition(&mut self, expr: &Expr) -> DResult<bool> {
        match self.expression(expr, Some(&Ty::Bool))?.1 {
            Value::Scalar(Constant::Bool(value)) => Ok(value),
            _ => Err(Diagnostic::new(
                "E0301",
                expr.span,
                "expected a boolean constant",
            )),
        }
    }

    pub(super) fn call(
        &mut self,
        callee: &Expr,
        args: &[(Option<Name>, Expr)],
        span: Span,
        want: Option<&Ty>,
    ) -> DResult<(Ty, Value)> {
        let error = |text: &str| Diagnostic::new("E0301", span, text);
        let name = callee.path().map(|n| self.world.canonical(&n, span));
        let name = name.as_deref().unwrap_or("");
        if let Some((alias, method)) = name.split_once('.')
            && self.binding(alias).is_none()
            && let Some(module) = self.world.intrinsics.get(&(span.file, alias.into()))
        {
            if module == "core.reflect" {
                let value =
                    self.world
                        .reflect(method, args, span, &Substitution::new(), self.stack)?;
                self.charge(value.1.cost(), span)?;
                return Ok(value);
            }
            if module == "core.comptime" {
                return self.text_op(method, args, span);
            }
        }
        if self.world.defs.contains_key(name) {
            return self.record(name, args, span, want);
        }
        if args.iter().any(|(label, _)| label.is_some()) {
            return Err(error("only record constructors take labeled arguments"));
        }
        if let Some(item) = self.world.items.get(name) {
            let ItemKind::Function(f) = &item.kind else {
                return Err(error("expected a const function"));
            };
            if item.attr("const").is_none() || f.unsafe_ || f.abi.is_some() || f.async_ {
                return Err(error("constant expressions may only call const functions"));
            }
            let body = f
                .body
                .as_ref()
                .ok_or_else(|| error("const function requires a body"))?;
            if args.len() != f.args.len() {
                return Err(error("wrong number of const function arguments"));
            }
            let (frame, params) = self.call_frame(item, f, args, want, span)?;
            if self.stack.iter().any(|s| s == name) || self.stack.len() >= 48 {
                return Err(error(&format!(
                    "recursive or too deeply nested constant call to '{name}'"
                )));
            }
            self.stack.push(name.into());
            let saved_params = std::mem::replace(&mut self.params, params);
            let output = self.annotation(&f.output)?;
            let saved = std::mem::replace(&mut self.locals, frame);
            let result = self
                .block(body, &output)
                .map_err(|e| e.label(span, format!("evaluating const fn '{name}'")))?;
            self.params = saved_params;
            self.locals = saved;
            self.stack.pop();
            return match result {
                Flow::Return(v) => Ok((output, v)),
                Flow::Next if output == Ty::Unit => Ok((output, Value::Scalar(Constant::Unit))),
                _ => Err(error("expected a const function return value")),
            };
        }
        match name {
            "size_of" | "align_of" | "offset_of" => {
                let value =
                    self.world
                        .layout_query(name, args, span, &Substitution::new(), self.stack)?;
                Ok((Ty::USIZE, Value::Scalar(Constant::Int(u128::from(value)))))
            }
            "cfg" => Ok((
                Ty::Bool,
                Value::Scalar(Constant::Bool(self.world.config.query_flag(args, span)?)),
            )),
            "assert" | "core.mem.assert" if args.len() == 1 => {
                if !self.condition(&args[0].1)? {
                    return Err(error("compile-time assertion failed"));
                }
                Ok((Ty::Unit, Value::Scalar(Constant::Unit)))
            }
            _ => {
                if let ExprKind::Field(base, field) = &callee.kind {
                    let method = field.kind.as_str();
                    let value = self.expression(base, None)?.1;
                    match (method, args, value) {
                        ("len" | "is_empty", [], v) => {
                            let n = match v {
                                Value::Fields(v) => v.len(),
                                Value::Scalar(Constant::Text(s)) => s.len(),
                                _ => return Err(error("expected text or an array")),
                            };
                            if method == "is_empty" {
                                return Ok((Ty::Bool, Value::Scalar(Constant::Bool(n == 0))));
                            }
                            return Ok((Ty::USIZE, Value::Scalar(Constant::Int(n as u128))));
                        }
                        ("char_count", [], Value::Scalar(Constant::Text(s))) => {
                            return Ok((
                                Ty::USIZE,
                                Value::Scalar(Constant::Int(s.chars().count() as u128)),
                            ));
                        }
                        (
                            "trim" | "trim_start" | "trim_end",
                            [],
                            Value::Scalar(Constant::Text(s)),
                        ) => {
                            let space = |c| matches!(c, ' ' | '\t'..='\r');
                            let trimmed = match method {
                                "trim_start" => s.trim_start_matches(space),
                                "trim_end" => s.trim_end_matches(space),
                                _ => s.trim_matches(space),
                            };
                            self.charge(trimmed.len(), span)?;
                            return Ok((Ty::text(), Value::Scalar(Constant::Text(trimmed.into()))));
                        }
                        (
                            "contains" | "starts_with" | "ends_with",
                            [(_, arg)],
                            Value::Scalar(Constant::Text(s)),
                        ) => {
                            let Value::Scalar(Constant::Text(needle)) =
                                self.expression(arg, Some(&Ty::text()))?.1
                            else {
                                return Err(error("expected text"));
                            };
                            let result = match method {
                                "contains" => s.contains(&needle),
                                "starts_with" => s.starts_with(&needle),
                                _ => s.ends_with(&needle),
                            };
                            return Ok((Ty::Bool, Value::Scalar(Constant::Bool(result))));
                        }
                        _ => (),
                    }
                }
                Err(error("expected a const function or record constructor"))
            }
        }
    }

    // Bind const slots from the result context and the actual array lengths.
    // Evaluate each argument in its caller's frame before installing the callee.
    fn call_frame(
        &mut self,
        item: &Item,
        f: &Function,
        args: &[(Option<Name>, Expr)],
        want: Option<&Ty>,
        span: Span,
    ) -> DResult<(Vec<Binding>, Substitution)> {
        use crate::infer::{Class, Inference};
        fn unresolved(t: &Ty) -> bool {
            matches!(t, Ty::Var(_)) || t.children().into_iter().any(unresolved)
        }
        let mut infer = Inference::default();
        let mut params = Substitution::new();
        for p in &item.params {
            params.insert(format!("#{}", p.name.kind), infer.fresh(Class::Any, span));
        }
        if !params.is_empty()
            && let Some(want) = want
        {
            let ret = self.world.ty_inner(&f.output, &params, self.stack)?;
            infer.unify(&ret, want, span)?;
        }
        let mut frame = vec![];
        for ((arg, t), (_, expr)) in f.args.iter().zip(args) {
            let formal = self.world.ty_inner(t, &params, self.stack)?;
            let mut ty = infer.resolve(&formal);
            if let Ty::BoundArray(_, length) = &ty {
                let n = match &expr.kind {
                    ExprKind::List(xs) => Some(Ty::Const(xs.len())),
                    ExprKind::Repeat(_, n) => {
                        Some(self.world.length_argument(n, &self.params, self.stack)?)
                    }
                    _ => None,
                };
                if let Some(n) = n {
                    infer.unify(length, &n, expr.span)?;
                    ty = infer.resolve(&ty);
                }
            }
            let (actual, value) = self.expression(expr, (!unresolved(&ty)).then_some(&ty))?;
            infer.unify(&ty, &actual, expr.span)?;
            frame.push(Binding {
                name: arg.kind.clone(),
                mutable: false,
                ty: actual,
                value,
            });
        }
        infer.finish()?;
        for p in params.values_mut() {
            *p = infer.resolve(p);
        }
        Ok((frame, params))
    }

    fn record(
        &mut self,
        name: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
        want: Option<&Ty>,
    ) -> DResult<(Ty, Value)> {
        let ty = match want {
            Some(t) if t.is_adt(name) => t.clone(),
            _ if self.world.defs[name].params.is_empty() => Ty::adt(name, vec![]),
            _ => {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    "constant record requires a concrete type annotation",
                ));
            }
        };
        self.world.complete_layout(&ty, span)?;
        let def = &self.world.defs[name];
        if def.is_enum()
            || def.destructor.is_some()
            || def.storage.union
            || !def.storage.bits.is_empty()
            || crate::concurrency::builtin_concurrency_adt(self.world, name).is_some()
        {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected a plain constant record without a destructor",
            ));
        }
        let fields = self.world.fields(&ty);
        let mut values = vec![None; fields.len()];
        for (label, expr) in args {
            let label = label
                .as_ref()
                .ok_or_else(|| Diagnostic::new("E0301", expr.span, "name each record field"))?;
            let i = field_index(self.world, &ty, label)?;
            if values[i].is_some() {
                return Err(Diagnostic::new(
                    "E0301",
                    label.span,
                    "duplicate record field",
                ));
            }
            values[i] = Some(self.expression(expr, Some(&fields[i]))?.1);
        }
        let values = values
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Diagnostic::new("E0301", span, "missing constant record field"))?;
        Ok((ty, Value::Fields(values)))
    }

    fn block(&mut self, block: &Block, output: &Ty) -> DResult<Flow> {
        let start = self.locals.len();
        for stmt in block {
            self.budget = self.budget.checked_sub(1).ok_or_else(|| {
                Diagnostic::new("E0301", stmt.span, "constant evaluation limit exceeded")
            })?;
            if self.depth >= 64 {
                return Err(Diagnostic::new(
                    "E0301",
                    stmt.span,
                    "constant block too deeply nested",
                ));
            }
            self.depth += 1;
            let flow = self.statement(stmt, output)?;
            self.depth -= 1;
            if !matches!(flow, Flow::Next) {
                self.locals.truncate(start);
                return Ok(flow);
            }
        }
        self.locals.truncate(start);
        Ok(Flow::Next)
    }

    fn statement(&mut self, stmt: &Stmt, output: &Ty) -> DResult<Flow> {
        let span = stmt.span;
        let error = |text: &str| Diagnostic::new("E0301", span, text);
        match &stmt.kind {
            StmtKind::Bind {
                mutable,
                pat,
                ty,
                value,
            } => {
                let want = ty.as_ref().map(|t| self.annotation(t)).transpose()?;
                let (ty, value) = self.expression(value, want.as_ref())?;
                match &pat.kind {
                    PatKind::Bind(name) => self.locals.push(Binding {
                        name: name.clone(),
                        mutable: *mutable,
                        ty,
                        value,
                    }),
                    PatKind::Wild => (),
                    _ => return Err(error("expected a simple binding in const fn")),
                }
            }
            StmtKind::Return(Some(e)) => {
                return Ok(Flow::Return(self.expression(e, Some(output))?.1));
            }
            StmtKind::Return(None) if output == &Ty::Unit => {
                return Ok(Flow::Return(Value::Scalar(Constant::Unit)));
            }
            StmtKind::Expr(e) => {
                self.expression(e, None)?;
            }
            StmtKind::Pass => (),
            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Assign(dest, op, rhs) => self.assign(dest, op, rhs, span)?,
            StmtKind::If(branches, fallback) => {
                for (condition, block) in branches {
                    if self.condition(condition)? {
                        return self.block(block, output);
                    }
                }
                if let Some(block) = fallback {
                    return self.block(block, output);
                }
            }
            StmtKind::While(condition, body) => {
                while self.condition(condition)? {
                    match self.block(body, output)? {
                        Flow::Next | Flow::Continue => (),
                        Flow::Break => break,
                        result => return Ok(result),
                    }
                }
            }
            StmtKind::For(pat, source, body) => {
                let PatKind::Bind(name) = &pat.kind else {
                    return Err(error("expected a simple loop binding in const fn"));
                };
                let ExprKind::Binary(op, start, end) = &source.kind else {
                    if let ExprKind::Call(callee, args) = &source.kind
                        && args.is_empty()
                        && let ExprKind::Field(text, field) = &callee.kind
                        && field.kind == "chars"
                    {
                        let Value::Scalar(Constant::Text(s)) =
                            self.expression(text, Some(&Ty::text()))?.1
                        else {
                            return Err(error("expected text"));
                        };
                        return self.iterate(
                            name,
                            Ty::Char,
                            s.chars().map(|c| Value::Scalar(Constant::Char(c))),
                            body,
                            output,
                        );
                    }
                    let (Ty::Array(element, _), Value::Fields(values)) =
                        self.expression(source, None)?
                    else {
                        return Err(error("expected a constant array, text.chars() or range"));
                    };
                    return self.iterate(name, *element, values, body, output);
                };
                if !matches!(op.as_str(), ".." | "..=") {
                    return Err(error("expected a range"));
                }
                let (ty, init, limit) = if matches!(start.kind, ExprKind::Lit(Literal::Int(_))) {
                    let (ty, limit) = self.expression(end, None)?;
                    let init = self.expression(start, Some(&ty))?.1;
                    (ty, init, limit)
                } else {
                    let (ty, init) = self.expression(start, None)?;
                    let limit = self.expression(end, Some(&ty))?.1;
                    (ty, init, limit)
                };
                let (
                    Ty::Int(n),
                    Value::Scalar(Constant::Int(mut i)),
                    Value::Scalar(Constant::Int(limit)),
                ) = (&ty, init, limit)
                else {
                    return Err(error("expected integer range bounds"));
                };
                let ptr = self.world.config.pointer_width;
                let cmp = if op == "..=" { "<=" } else { "<" };
                while eval::integer(*n, ptr, cmp, i, limit).map_err(error)? == Constant::Bool(true)
                {
                    self.locals.push(Binding {
                        name: name.clone(),
                        mutable: false,
                        ty: ty.clone(),
                        value: Value::Scalar(Constant::Int(i)),
                    });
                    let flow = self.block(body, output)?;
                    self.locals.pop();
                    match flow {
                        Flow::Next | Flow::Continue => (),
                        Flow::Break => break,
                        result => return Ok(result),
                    }
                    if i == limit {
                        break;
                    }
                    i = i.wrapping_add(1) & n.mask(ptr);
                }
            }
            _ => return Err(error("unsupported statement in const fn")),
        }
        Ok(Flow::Next)
    }

    fn iterate(
        &mut self,
        name: &str,
        ty: Ty,
        values: impl IntoIterator<Item = Value>,
        body: &Block,
        output: &Ty,
    ) -> DResult<Flow> {
        for value in values {
            self.locals.push(Binding {
                name: name.into(),
                mutable: false,
                ty: ty.clone(),
                value,
            });
            let flow = self.block(body, output)?;
            self.locals.pop();
            match flow {
                Flow::Next | Flow::Continue => (),
                Flow::Break => break,
                result => return Ok(result),
            }
        }
        Ok(Flow::Next)
    }

    fn destination(&mut self, e: &Expr, path: &mut Vec<usize>) -> DResult<(usize, Ty)> {
        let error = || Diagnostic::new("E0301", e.span, "expected a mutable local in const fn");
        match &e.kind {
            ExprKind::Name(name) => {
                let i = self.binding(name).ok_or_else(error)?;
                if !self.locals[i].mutable {
                    return Err(error());
                }
                Ok((i, self.locals[i].ty.clone()))
            }
            ExprKind::Index(base, index) => {
                let (i, ty) = self.destination(base, path)?;
                let Ty::Array(inner, n) = ty else {
                    return Err(error());
                };
                path.push(self.index(index, n)?);
                Ok((i, *inner))
            }
            ExprKind::Field(base, field) => {
                let (i, ty) = self.destination(base, path)?;
                let index = field_index(self.world, &ty, field)?;
                path.push(index);
                Ok((i, self.world.fields(&ty)[index].clone()))
            }
            _ => Err(error()),
        }
    }

    fn assign(&mut self, dest: &Expr, op: &str, rhs: &Expr, span: Span) -> DResult<()> {
        let error = |text: &str| Diagnostic::new("E0301", span, text);
        let mut path = vec![];
        let (i, ty) = self.destination(dest, &mut path)?;
        let op = op.trim_end_matches('=');
        let want = if matches!(op, "<<" | ">>") {
            &Ty::U32
        } else {
            &ty
        };
        let (_, rhs) = self.expression(rhs, Some(want))?;
        let mut target = &mut self.locals[i].value;
        for index in path {
            let Value::Fields(fields) = target else {
                return Err(error("invalid constant assignment"));
            };
            target = fields
                .get_mut(index)
                .ok_or_else(|| error("invalid constant assignment"))?;
        }
        *target = if op.is_empty() {
            rhs
        } else if let (Value::Scalar(left), Value::Scalar(right)) = (&*target, rhs) {
            Value::Scalar(
                eval::binary(&ty, self.world.config.pointer_width, op, left, &right)
                    .map_err(error)?,
            )
        } else {
            return Err(error("expected scalar operands for compound assignment"));
        };
        Ok(())
    }
}
