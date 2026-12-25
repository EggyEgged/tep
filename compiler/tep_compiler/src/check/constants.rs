use super::*;

/// Use the ordinary checker for the whole expression, even if evaluation
/// short-circuited and did not visit the right-hand side of a boolean operator.
pub(super) fn validate(world: &World) -> DResult<()> {
    for (name, item) in &world.items {
        let ItemKind::Constant(ty, expr) = &item.kind else {
            continue;
        };
        let sig = Signature {
            args: vec![],
            output: Ty::Unit,
            span: item.span,
            unsafe_: false,
            async_: false,
            export: None,
            import: None,
            inputs: vec![],
            result_life: Default::default(),
            params: Substitution::new(),
        };
        let mut checker = Checker::new(world, name, &sig);
        checker.expr(expr, Some(&world.value_ty(ty)?))?;
        let result = checker.constant(Ty::Unit, Constant::Unit, expr.span);
        checker.return_value(result, expr.span);
        checker.obligations()?;
        checker.inf.finish()?;
        checker.finish(&sig)?;
        effects(world, &checker.body)?;
    }
    Ok(())
}

/// The evaluator has no native operations, allocation, or storage identities.
/// Check all paths in const functions, including those never called in CTFE.
pub(super) fn effects(world: &World, body: &Body) -> DResult<()> {
    for local in &body.locals {
        if world.needs_drop(&local.ty) || matches!(local.ty, Ty::Raw(..) | Ty::Fn(..)) {
            return Err(Diagnostic::new(
                "E0301",
                local.span,
                "constant evaluation requires plain values without destruction or raw pointers",
            ));
        }
    }
    for inst in body.blocks.iter().flat_map(|b| &b.stmts) {
        let Op::Set(_, value) = &inst.kind else {
            continue;
        };
        match value {
            Rvalue::Constant(_)
            | Rvalue::Read(_)
            | Rvalue::Unary(..)
            | Rvalue::Binary(..)
            | Rvalue::Aggregate(None, _)
            | Rvalue::Len(_)
            | Rvalue::View(_)
            | Rvalue::Builtin(Builtin::Assert | Builtin::Trim | Builtin::NextChar, _) => (),
            Rvalue::Call(key, _)
                if matches!(
                    key.as_str(),
                    "__core.starts_with"
                        | "__core.ends_with"
                        | "__core.contains"
                        | "__core.char_count"
                        | "__core.trim_start"
                        | "__core.trim_end"
                ) => {}
            Rvalue::Call(key, _)
                if world
                    .items
                    .get(key)
                    .is_some_and(|item| item.attr("const").is_some()) => {}
            _ => {
                return Err(Diagnostic::new(
                    "E0301",
                    inst.span,
                    "operation is not allowed in constant evaluation",
                ));
            }
        }
    }
    Ok(())
}

impl Checker<'_> {
    pub(super) fn compile_time_call(
        &mut self,
        module: &str,
        method: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        let (ty, value) = if module == "core.reflect" {
            self.world
                .reflect(method, args, span, &self.sig.params, &mut vec![])?
        } else {
            for (_, expr) in args {
                if let Some(path) = expr.path()
                    && (self.lookup(&path).is_some() || self.guard_storage(&path).is_some())
                {
                    return Err(Diagnostic::new(
                        "E0301",
                        expr.span,
                        "expected a module constant, found a local binding",
                    ));
                }
            }
            self.world.comptime_text(method, args, span, &mut vec![])?
        };
        Ok(self.constant_value(ty, value, span))
    }
}
