//! Calls bind written argument expressions to slots before evaluating them.
//! Only the final call operands are permuted. Loans and moves stay in source order.
use super::*;

pub(super) fn positional(args: &[(Option<Name>, Expr)]) -> DResult<()> {
    if let Some(label) = args.iter().find_map(|a| a.0.as_ref()) {
        return Err(Diagnostic::new(
            "E0301",
            label.span,
            "this call takes positional arguments only",
        ));
    }
    Ok(())
}

// A closed literal tree cannot resolve names in the caller's environment,
// introduce hidden borrows or recurse while checking the declaration.
fn closed(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Lit(_) => true,
        ExprKind::Unary(op, x) => {
            op == "-" && matches!(x.kind, ExprKind::Lit(Literal::Int(_) | Literal::Float(_)))
        }
        ExprKind::List(xs) | ExprKind::Tuple(xs) => xs.iter().all(closed),
        _ => false,
    }
}

pub(super) fn validate_defaults(world: &World) -> DResult<()> {
    for (name, item) in &world.items {
        let check = |e: &Expr, ty: &Ty| -> DResult<()> {
            if !closed(e) {
                return Err(Diagnostic::new(
                    "E0301",
                    e.span,
                    "expected a literal, tuple or list as a default value",
                ));
            }
            let sig = Signature {
                args: vec![],
                output: Ty::Unit,
                span: e.span,
                unsafe_: false,
                async_: false,
                export: None,
                import: None,
                inputs: vec![],
                result_life: Default::default(),
                params: Substitution::new(),
            };
            let mut checker = Checker::new(world, name, &sig);
            checker.expr(e, Some(ty))?;
            checker.inf.finish()?;
            for local in &mut checker.body.locals {
                local.ty = checker.inf.resolve(&local.ty);
            }
            checker.finalize()
        };
        match &item.kind {
            ItemKind::Function(f) if world.functions.contains_key(name) => {
                for (e, t) in f.defaults.iter().zip(&world.functions[name].args) {
                    if let Some(e) = e {
                        check(e, t)?;
                    }
                }
            }
            ItemKind::Struct(fields) if world.defs.contains_key(name) => {
                for (field, member) in fields.iter().zip(&world.defs[name].fields) {
                    if let Some(e) = &field.default {
                        if world.defs[name].storage.union {
                            return Err(Diagnostic::unsupported(e.span, "union field defaults"));
                        }
                        check(e, &member.ty)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

impl Checker<'_> {
    pub(super) fn call_arguments(
        &mut self,
        name: &str,
        skip: usize,
        args: &[(Option<Name>, Expr)],
        subs: &Substitution,
        span: Span,
    ) -> DResult<Vec<Local>> {
        let signature = &self.world.functions[name];
        let ItemKind::Function(f) = &self.world.items[name].kind else {
            unreachable!()
        };
        let end = signature.args.len() - usize::from(f.rest);
        let mut slots = vec![None; end - skip];
        let mut named = false;
        let mut tail = Vec::new();
        for (pos, (label, e)) in args.iter().enumerate() {
            let index = if let Some(n) = label {
                named = true;
                f.args[skip..end]
                    .iter()
                    .position(|(arg, _)| arg.kind == n.kind)
                    .ok_or_else(|| {
                        Diagnostic::new("E0301", n.span, format!("unknown argument '{}'", n.kind))
                            .label(signature.span, "function declared here")
                    })?
            } else {
                if named {
                    return Err(Diagnostic::new(
                        "E0301",
                        e.span,
                        "positional arguments must precede named arguments",
                    ));
                }
                if pos >= slots.len() {
                    if f.rest {
                        tail.push(e.clone());
                        continue;
                    }
                    return Err(Diagnostic::new(
                        "E0301",
                        e.span,
                        format!("expected {} arguments, found {}", slots.len(), args.len()),
                    ));
                }
                pos
            };
            if slots[index].is_some() {
                return Err(Diagnostic::new(
                    "E0301",
                    e.span,
                    format!("duplicate argument '{}'", f.args[skip + index].0.kind),
                ));
            }
            let ty = &signature.args[skip + index];
            let expected = ty.substitute(subs);
            let value = if let (Ty::Param(id), ExprKind::Closure(m, names, body)) = (ty, &e.kind)
                && let Some((_, signature)) = self.world.traits.callables.get(id)
            {
                let sig = signature.substitute(subs);
                let value = self.closure(*m, names, body, Some(&sig), e.span)?;
                self.expect(value, &expected, e.span)?;
                value
            } else {
                self.expr(e, Some(&expected))?
            };
            slots[index] = Some(value);
        }
        let mut values = Vec::new();
        for (pos, slot) in slots.into_iter().enumerate() {
            let i = pos + skip;
            values.push(if let Some(value) = slot {
                value
            } else if let Some(Some(default)) = f.defaults.get(i) {
                self.expr(default, Some(&signature.args[i].substitute(subs)))?
            } else {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    format!("missing argument '{}'", f.args[i].0.kind),
                )
                .label(f.args[i].0.span, "required here"));
            });
        }
        if f.rest {
            values.push(self.list(&tail, Some(&signature.args[end].substitute(subs)), span)?);
        }
        Ok(values)
    }
}
