//! Bounded, effect-free evaluation. Operations reuse the oracle's target-width rules.
use crate::{World, eval, mir::Constant, types::*};
mod function;
use tep_frontend::{DResult, Diagnostic, Span, ast::*};

#[derive(Clone, Debug)]
pub enum Value {
    Scalar(Constant),
    Fields(Vec<Value>),
}

impl World {
    pub fn constant(&self, name: &str, span: Span) -> DResult<(Ty, Value)> {
        self.constant_in(name, span, &mut vec![])
    }
    // An annotation can itself depend on a constant as an array length.
    // Keep the same cycle detector across both type and value resolution.
    pub(crate) fn constant_in(
        &self,
        name: &str,
        span: Span,
        stack: &mut Vec<String>,
    ) -> DResult<(Ty, Value)> {
        let mut context = Evaluator {
            world: self,
            stack,
            budget: 65_536,
            locals: vec![],
            depth: 0,
        };
        context.named(name, span)
    }
}
struct Evaluator<'a> {
    world: &'a World,
    stack: &'a mut Vec<String>,
    budget: usize,
    locals: Vec<function::Binding>,
    depth: usize,
}
impl Evaluator<'_> {
    fn named(&mut self, name: &str, span: Span) -> DResult<(Ty, Value)> {
        let Some(Item {
            kind: ItemKind::Constant(annotation, e),
            ..
        }) = self.world.items.get(name)
        else {
            return Err(Diagnostic::new(
                "E0201",
                span,
                format!("unknown constant '{name}'"),
            ));
        };
        if self.stack.len() >= 48 || self.stack.iter().any(|s| s == name) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("cyclic or too deeply nested constant '{name}'"),
            ));
        }
        self.stack.push(name.into());
        let ty = self
            .world
            .ty_inner(annotation, &Substitution::new(), self.stack)?;
        self.world.ensure_sized(&ty, annotation.span)?;
        // Named constants never capture an evaluating function's bindings.
        let locals = std::mem::take(&mut self.locals);
        let (_, value) = self.expression(e, Some(&ty))?;
        self.locals = locals;
        self.stack.pop();
        Ok((ty, value))
    }
    fn expression(&mut self, e: &Expr, want: Option<&Ty>) -> DResult<(Ty, Value)> {
        if self.depth >= 64 {
            return Err(Diagnostic::new(
                "E0301",
                e.span,
                "constant expression nesting limit exceeded (too deeply nested)",
            ));
        }
        self.depth += 1;
        let result = self.evaluate(e, want);
        self.depth -= 1;
        result
    }
    fn evaluate(&mut self, e: &Expr, want: Option<&Ty>) -> DResult<(Ty, Value)> {
        let span = e.span;
        let ptr = self.world.config.pointer_width;
        let error = |text: &str| Diagnostic::new("E0301", span, text);
        self.budget = self
            .budget
            .checked_sub(1)
            .ok_or_else(|| error("constant evaluation limit exceeded"))?;
        let scalar = |v| match v {
            Value::Scalar(c) => Ok(c),
            _ => Err(error("expected a primitive constant")),
        };
        let number = |raw: &str| -> DResult<_> {
            let t = want.cloned().unwrap_or(Ty::I32);
            let Ty::Int(n) = t else {
                return Err(error("expected an integer type"));
            };
            Ok((t, Value::Scalar(Constant::Int(n.literal(raw, ptr, span)?))))
        };
        let (t, v) = match &e.kind {
            ExprKind::Lit(l) => match l {
                Literal::Int(n) => number(n)?,
                Literal::Float(n) => {
                    let ty = want.cloned().unwrap_or(Ty::Float(64));
                    let n = n.replace('_', "");
                    let val = match ty {
                        Ty::Float(32) => n.parse::<f32>().ok().map(f64::from),
                        Ty::Float(64) => n.parse().ok(),
                        _ => None,
                    };
                    (
                        ty,
                        Value::Scalar(Constant::Float(
                            val.filter(|v| v.is_finite())
                                .ok_or_else(|| error("invalid floating constant"))?,
                        )),
                    )
                }
                Literal::Char(c) => (Ty::Char, Value::Scalar(Constant::Char(*c))),
                Literal::Bool(b) => (Ty::Bool, Value::Scalar(Constant::Bool(*b))),
                Literal::Text(s) => (Ty::text(), Value::Scalar(Constant::Text(s.clone()))),
            },
            ExprKind::Name(name) if self.binding(name).is_some() => {
                let local = &self.locals[self.binding(name).unwrap()];
                self.budget = self
                    .budget
                    .checked_sub(local.value.cost())
                    .ok_or_else(|| error("constant evaluation limit exceeded"))?;
                (local.ty.clone(), local.value.clone())
            }
            ExprKind::Name(name) => self.named(&self.world.canonical(name, span), span)?,
            ExprKind::Field(base, field) => {
                if let Some(Ty::Int(i)) = base.path().as_deref().and_then(Ty::primitive)
                    && matches!(field.kind.as_str(), "MIN" | "MAX")
                {
                    (
                        Ty::Int(i),
                        Value::Scalar(Constant::Int(if field.kind == "MIN" {
                            i.min_bits(ptr)
                        } else {
                            i.max(ptr)
                        })),
                    )
                } else if let Some(key) = e.path().map(|n| self.world.canonical(&n, span))
                    && self.world.items.contains_key(&key)
                {
                    self.named(&key, span)?
                } else {
                    let (ty, value) = self.expression(base, None)?;
                    let index = field_index(self.world, &ty, field)?;
                    let field_ty = self.world.fields(&ty)[index].clone();
                    (field_ty, value.project(index, span)?)
                }
            }
            ExprKind::Index(base, index) => {
                let (ty, value) = self.expression(base, None)?;
                let Ty::Array(inner, n) = ty else {
                    return Err(error("expected a constant array"));
                };
                let i = self.index(index, n)?;
                (*inner, value.project(i, span)?)
            }
            ExprKind::Call(callee, args) => self.call(callee, args, span, want)?,
            ExprKind::Unary(op, x) => {
                if let ExprKind::Lit(Literal::Int(raw)) = &x.kind
                    && op == "-"
                {
                    number(&format!("-{raw}"))?
                } else {
                    let (ty, value) = self.expression(x, want)?;
                    let c = eval::unary(&ty, ptr, op, &scalar(value)?).map_err(error)?;
                    (ty, Value::Scalar(c))
                }
            }
            ExprKind::Binary(op, a, b) => {
                let cmp = matches!(op.as_str(), "<" | "<=" | ">" | ">=" | "==" | "!=");
                // A bare literal on the left can take its width from the right.
                // Literals have no effects. Avoid evaluating a function twice.
                let right_first = if cmp
                    && matches!(a.kind, ExprKind::Lit(Literal::Int(_) | Literal::Float(_)))
                {
                    Some(self.expression(b, None)?)
                } else {
                    None
                };
                let hint = if cmp {
                    right_first.as_ref().map(|(t, _)| t)
                } else {
                    want
                };
                let (ty, left) = self.expression(a, hint)?;
                let expected = if matches!(op.as_str(), "<<" | ">>") {
                    &Ty::U32
                } else {
                    &ty
                };
                if let Value::Scalar(Constant::Bool(v)) = &left
                    && ((op == "and" && !v) || (op == "or" && *v))
                {
                    return Ok((Ty::Bool, left));
                }
                let (_, right) = match right_first {
                    Some(v) => v,
                    None => self.expression(b, Some(expected))?,
                };
                if (ty == Ty::Bool || ty == Ty::text())
                    && !matches!(op.as_str(), "==" | "!=" | "and" | "or")
                {
                    return Err(error("invalid comparison"));
                }
                let result =
                    eval::binary(&ty, ptr, op, &scalar(left)?, &scalar(right)?).map_err(error)?;
                (if cmp { Ty::Bool } else { ty }, Value::Scalar(result))
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                let mut values = vec![];
                let ty = match (want, &e.kind) {
                    (Some(Ty::Array(inner, n)), ExprKind::List(_)) if *n == items.len() => {
                        for item in items {
                            values.push(self.expression(item, Some(inner))?.1)
                        }
                        Ty::Array(inner.clone(), *n)
                    }
                    (Some(Ty::Tuple(fields)), ExprKind::Tuple(_))
                        if fields.len() == items.len() =>
                    {
                        for (item, field) in items.iter().zip(fields) {
                            values.push(self.expression(item, Some(field))?.1)
                        }
                        Ty::Tuple(fields.clone())
                    }
                    (Some(Ty::Unit), ExprKind::Tuple(_)) if items.is_empty() => Ty::Unit,
                    _ => return Err(error("constant aggregate does not match its declared type")),
                };
                if ty == Ty::Unit {
                    (ty, Value::Scalar(Constant::Unit))
                } else {
                    (ty, Value::Fields(values))
                }
            }
            _ => {
                return Err(error("unsupported operation in a constant expression"));
            }
        };
        if let Some(expected) = want
            && *expected != t
        {
            return Err(error(&format!("expected {expected}, found {t}")));
        }
        Ok((t, v))
    }
}

impl crate::Config {
    pub(crate) fn query_flag(&self, args: &[(Option<Name>, Expr)], span: Span) -> DResult<bool> {
        if let [
            (
                None,
                Expr {
                    kind: ExprKind::Lit(Literal::Text(key)),
                    ..
                },
            ),
        ] = args
        {
            return Ok(self.flag(key));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            "cfg expects one literal flag string",
        ))
    }
}

fn field_index(world: &World, ty: &Ty, field: &Name) -> DResult<usize> {
    if let Some((def, _)) = world.def(ty)
        && let Some(i) = def.fields.iter().position(|m| m.name == field.kind)
    {
        let member = &def.fields[i];
        if !member.public && member.span.file != field.span.file {
            return Err(Diagnostic::new("E0210", field.span, "field is private")
                .label(member.span, "declared here"));
        }
        return Ok(i);
    }
    Err(Diagnostic::new(
        "E0201",
        field.span,
        format!("'{ty}' has no field '{}'", field.kind),
    ))
}

impl World {
    pub(crate) fn layout_query(
        &self,
        op: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
        params: &Substitution,
        stack: &mut Vec<String>,
    ) -> DResult<u64> {
        let expected = if op == "offset_of" { 2 } else { 1 };
        if args.len() != expected || args.iter().any(|(label, _)| label.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!(
                    "expected {expected} positional arguments, found {}",
                    args.len()
                ),
            ));
        }
        let expr = &args[0].1;
        let name = expr
            .path()
            .ok_or_else(|| Diagnostic::new("E0301", expr.span, "expected a named type"))?;
        let ty = self.ty_inner(&Type::named(Name::new(name, expr.span)), params, stack)?;
        self.ensure_sized(&ty, expr.span)?;
        self.complete_layout(&ty, expr.span)?;
        let layout = self.layout(&ty, expr.span)?;
        match op {
            "size_of" => Ok(layout.size),
            "align_of" => Ok(layout.align),
            _ => {
                let field = &args[1].1;
                let ExprKind::Name(n) = &field.kind else {
                    return Err(Diagnostic::new(
                        "E0301",
                        field.span,
                        "expected a field name",
                    ));
                };
                let i = field_index(self, &ty, &Name::new(n.clone(), field.span))?;
                layout.offsets.get(i).copied().ok_or_else(|| {
                    Diagnostic::new("E0301", field.span, "field has no exposed byte offset")
                })
            }
        }
    }
}

impl Value {
    fn project(self, i: usize, span: Span) -> DResult<Value> {
        if let Value::Fields(mut values) = self
            && i < values.len()
        {
            return Ok(values.swap_remove(i));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            "invalid constant projection",
        ))
    }
    fn cost(&self) -> usize {
        match self {
            Value::Scalar(Constant::Text(t)) => 1 + t.len(),
            Value::Scalar(_) => 1,
            Value::Fields(fields) => 1 + fields.iter().map(Value::cost).sum::<usize>(),
        }
    }
}
