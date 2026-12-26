//! Lift expression bodies into ordinary functions. Infer capture modes from
//! the operations emitted for each free binding, before rewriting their places.
use super::{expr::arity, place::Storage, *};
use AccessMode::*;

fn names(e: &Expr, bound: &mut Vec<String>, out: &mut Vec<Name>) {
    let mut record = |n: &String| {
        if !bound.contains(n) && !out.iter().any(|x| x.kind == *n) {
            out.push(Name::new(n.clone(), e.span))
        }
    };
    match &e.kind {
        ExprKind::Name(n) => record(n),
        ExprKind::Field(x, _)
        | ExprKind::Repeat(x, _)
        | ExprKind::Unary(_, x)
        | ExprKind::Try(x)
        | ExprKind::Await(x) => names(x, bound, out),
        ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
            names(a, bound, out);
            names(b, bound, out)
        }
        ExprKind::Call(f, args) => {
            names(f, bound, out);
            for (_, arg) in args {
                names(arg, bound, out)
            }
        }
        ExprKind::Tuple(xs) | ExprKind::List(xs) => {
            for x in xs {
                names(x, bound, out)
            }
        }
        ExprKind::Format(parts) => {
            for p in parts {
                if let FormatItem::Expr(expr, _) = p {
                    names(expr, bound, out);
                }
            }
        }
        ExprKind::Match(subj, cases) => {
            names(subj, bound, out);
            for c in cases {
                let len = bound.len();
                pat_names(&c.pat, bound);
                if let Some(g) = &c.guard {
                    names(g, bound, out);
                }
                for s in &c.body {
                    stmt_names(s, bound, out);
                }
                bound.truncate(len);
            }
        }
        ExprKind::Closure(_, args, body) => {
            let len = bound.len();
            bound.extend(args.iter().map(|n| n.kind.clone()));
            names(body, bound, out);
            bound.truncate(len)
        }
        ExprKind::Lit(_) => {}
    }
}

fn pat_names(pat: &Pattern, bound: &mut Vec<String>) {
    match &pat.kind {
        PatKind::Bind(n) => bound.push(n.clone()),
        PatKind::Path(_, Some(ps))
        | PatKind::Sequence(ps, _)
        | PatKind::Tuple(ps)
        | PatKind::Or(ps) => {
            for p in ps {
                pat_names(p, bound);
            }
        }
        PatKind::Record(_, fields, _) => {
            for (_, p) in fields {
                pat_names(p, bound);
            }
        }
        PatKind::At(n, p) => {
            bound.push(n.kind.clone());
            pat_names(p, bound);
        }
        PatKind::Range(..) | PatKind::Wild | PatKind::Lit(_) | PatKind::Path(_, None) => {}
    }
}

fn stmt_names(stmt: &Stmt, bound: &mut Vec<String>, out: &mut Vec<Name>) {
    match &stmt.kind {
        StmtKind::Bind { pat, value, .. } => {
            names(value, bound, out);
            pat_names(pat, bound);
        }
        StmtKind::Assign(a, _, b) => {
            names(a, bound, out);
            names(b, bound, out);
        }
        StmtKind::Expr(e) | StmtKind::Return(Some(e)) => names(e, bound, out),
        StmtKind::If(branches, other) => {
            for (c, b) in branches {
                names(c, bound, out);
                let len = bound.len();
                for s in b {
                    stmt_names(s, bound, out);
                }
                bound.truncate(len);
            }
            if let Some(b) = other {
                let len = bound.len();
                for s in b {
                    stmt_names(s, bound, out);
                }
                bound.truncate(len);
            }
        }
        StmtKind::While(c, b) => {
            names(c, bound, out);
            let len = bound.len();
            for s in b {
                stmt_names(s, bound, out);
            }
            bound.truncate(len);
        }
        StmtKind::For(p, e, b) => {
            names(e, bound, out);
            let len = bound.len();
            pat_names(p, bound);
            for s in b {
                stmt_names(s, bound, out);
            }
            bound.truncate(len);
        }
        StmtKind::Match(subj, cases) => {
            names(subj, bound, out);
            for c in cases {
                let len = bound.len();
                pat_names(&c.pat, bound);
                if let Some(g) = &c.guard {
                    names(g, bound, out);
                }
                for s in &c.body {
                    stmt_names(s, bound, out);
                }
                bound.truncate(len);
            }
        }
        StmtKind::Unsafe(b) => {
            let len = bound.len();
            for s in b {
                stmt_names(s, bound, out);
            }
            bound.truncate(len);
        }
        StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue | StmtKind::Pass => {}
    }
}

fn capture_mode(checker: &Checker<'_>, id: Local) -> AccessMode {
    let mut mode = Shared;
    for inst in checker.body.blocks.iter().flat_map(|b| &b.stmts) {
        let Op::Set(dest, rhs) = &inst.kind else {
            continue;
        };
        if dest.base == id {
            mode = Exclusive;
        }
        match rhs {
            Rvalue::Object(true, p, _) | Rvalue::Borrow(true, p) | Rvalue::Slice(true, p, _)
                if p.base == id =>
            {
                mode = Exclusive
            }
            Rvalue::Read(p) | Rvalue::Unpack(p, _)
                if p.base == id
                    && !checker.world.copy(
                        &checker
                            .inf
                            .defaulted(&checker.world.place_ty(&checker.body, p)),
                    ) =>
            {
                return Consume;
            }
            _ => {}
        }
    }
    mode
}
fn adjust(body: &mut Body, id: Local, mutable: bool) {
    body.locals[id].ty = body.ty(id).clone().reference(mutable);
    for inst in body.blocks.iter_mut().flat_map(|b| &mut b.stmts) {
        // A block closure can assign to a capture. Adjust both sides of
        // the instruction, including when a compound update reads it too.
        if let Op::Set(dest, _) = &mut inst.kind
            && dest.base == id
        {
            dest.path.insert(0, Projection::Deref);
        }
        let p = match &mut inst.kind {
            Op::Bounds(p, _)
            | Op::Reserve(p)
            | Op::Release(p)
            | Op::Set(
                _,
                Rvalue::Read(p)
                | Rvalue::Unpack(p, _)
                | Rvalue::View(p)
                | Rvalue::Len(p)
                | Rvalue::Object(_, p, _)
                | Rvalue::Borrow(_, p)
                | Rvalue::Slice(_, p, _)
                | Rvalue::Tag(p),
            ) => p,
            _ => continue,
        };
        if p.base == id {
            p.path.insert(0, Projection::Deref)
        }
    }
}
impl Checker<'_> {
    pub(super) fn closure(
        &mut self,
        moved: bool,
        params: &[Name],
        expr: &Expr,
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        self.closure_with_capture_policy(moved, params, expr, expected, span, false)
    }

    // A stateless parallel callback can keep its symbol in the closure
    // type across a trampoline. Its empty field tuple occupies no storage,
    // so InvokeEnv calls the symbol directly with just the original inputs.
    // Ordinary stateless closures still coerce to function pointers.
    pub(super) fn closure_with_capture_policy(
        &mut self,
        moved: bool,
        params: &[Name],
        expr: &Expr,
        expected: Option<&Ty>,
        span: Span,
        keep_symbol: bool,
    ) -> DResult<Local> {
        let mut free = vec![];
        let mut bound = params.iter().map(|p| p.kind.clone()).collect();
        names(expr, &mut bound, &mut free);
        free.retain(|n| self.lookup(&n.kind).is_some() || self.guard_storage(&n.kind).is_some());
        let captures = free
            .iter()
            .map(|n| self.storage(&Expr::new(ExprKind::Name(n.kind.clone()), n.span), false))
            .collect::<DResult<Vec<_>>>()?;
        let (inputs, result) =
            if let Some(Ty::Fn(args, out)) = expected.map(|t| self.inf.resolve(t)) {
                arity(params.len(), args.len(), span)?;
                (args, Some(*out))
            } else {
                (
                    params
                        .iter()
                        .map(|p| self.inf.fresh(Class::Any, p.span))
                        .collect(),
                    None,
                )
            };
        let symbol = format!(
            "{}.__closure_{}_{}_{}",
            self.body.name,
            span.file,
            span.start,
            self.body.locals.len()
        );
        let mut sig = Signature {
            args: captures
                .iter()
                .map(|s| s.ty.clone())
                .chain(inputs.clone())
                .collect(),
            output: result
                .clone()
                .unwrap_or_else(|| self.inf.fresh(Class::Any, span)),
            span,
            unsafe_: false,
            export: None,
            import: None,
            inputs: vec![],
            result_life: Regions::new(),
            params: self.sig.params.clone(),
            async_: false,
        };
        let mut child = Checker::new(self.world, &symbol, &sig);
        child.inf = std::mem::take(&mut self.inf);
        for (i, (name, ty)) in free.iter().chain(params).zip(&sig.args).enumerate() {
            child.bind(name, ty.clone(), i < free.len())?;
        }
        // Explicit returns and the tail expression constrain the same
        // result variable. No contextual type is needed for a block.
        let ret = child.expr(expr, Some(&sig.output))?;
        if result.is_none() && child.ty(ret) == Ty::Never {
            child.inf.unify(&sig.output, &Ty::Never, span)?;
        }
        child.return_value(ret, expr.span);
        let output = child.ty(ret);
        let modes: Vec<_> = (0..free.len()).map(|i| capture_mode(&child, i)).collect();
        for (i, mode) in modes.iter().enumerate() {
            if *mode != Consume {
                adjust(&mut child.body, i, *mode == Exclusive)
            }
        }
        self.inf = child.inf;
        self.warnings.extend(child.warnings);
        self.lifted.extend(child.lifted);
        let body = child.body;
        sig.args = body.locals[..body.args]
            .iter()
            .map(|l| l.ty.clone())
            .collect();
        sig.output = output.clone();
        sig.inputs = (0..body.args)
            .map(|i| Regions::from([(vec![], format!("'capture{i}"))]))
            .collect();
        // Only argument loans can escape a noncapturing closure. The
        // callable contract conservatively retains all shared input loans.
        // Validate the fully inferred types before verifying the body.
        if free.is_empty() && !inputs.is_empty() {
            let shared = Regions::from([(vec![], "'#shared".into())]);
            sig.inputs.fill(shared.clone());
            sig.result_life = shared;
        }
        self.lifted.push((sig, body));
        let signature = Ty::Fn(inputs, Box::new(output));
        if free.is_empty() && !keep_symbol {
            return Ok(self.value(signature, Rvalue::Function(symbol), span));
        }
        let mut values = vec![];
        for ((place, name), mode) in captures.into_iter().zip(&free).zip(&modes) {
            let value = if moved || *mode == Consume {
                self.read_storage(place, name.span, None)?
            } else {
                self.borrow_storage(place, *mode == Exclusive, None, name.span)
                    .map_err(|e| e.label(span, format!("closure captures '{}' here", name.kind)))?
            };
            values.push(value)
        }
        let fields = values.iter().map(|id| self.ty(*id)).collect();
        let env = Environment {
            symbol,
            signature,
            fields,
            modes,
            moved,
        };
        Ok(self.value(
            Ty::Closure(Box::new(env)),
            Rvalue::Aggregate(None, values),
            span,
        ))
    }
    pub(super) fn environment_args(
        &mut self,
        mut obj: Storage,
        env: &Environment,
        span: Span,
    ) -> DResult<Vec<Local>> {
        if env.capability() == "FnMut" {
            obj.writable(&self.body, span)
                .map_err(|e| e.help("bind this closure with var to call it mutably"))?
        }
        if env.capability() == "FnOnce" {
            let temp = self.read_storage(obj, span, None)?;
            obj = Storage::temp(temp, self.ty(temp));
        }
        let mut args = vec![];
        for (i, mode) in env.modes.iter().enumerate() {
            let mut s = Storage {
                place: obj.place.clone().project(Projection::Field(i)),
                ty: env.fields[i].clone(),
                writable: obj.writable,
            };
            let value = if *mode == Consume {
                self.read_storage(s, span, None)?
            } else {
                if !env.moved {
                    s = s.deref(span, false)?
                }
                self.borrow_storage(s, *mode == Exclusive, None, span)?
            };
            args.push(value)
        }
        Ok(args)
    }
}
