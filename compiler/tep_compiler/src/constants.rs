//! Bounded, effect-free evaluation. Operations reuse the oracle's target-width rules.
use crate::{World, eval, mir::Constant, types::*};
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
            budget: 8192,
        };
        context.named(name, span)
    }
}
struct Evaluator<'a> {
    world: &'a World,
    stack: &'a mut Vec<String>,
    budget: usize,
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
        let (_, value) = self.expression(e, Some(&ty))?;
        self.stack.pop();
        Ok((ty, value))
    }
    fn expression(&mut self, e: &Expr, want: Option<&Ty>) -> DResult<(Ty, Value)> {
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
            ExprKind::Name(_) | ExprKind::Field(..) => {
                let raw = e.path().ok_or_else(|| error("expected constant path"))?;
                if let Some((n, field)) = raw.split_once('.')
                    && let Some(Ty::Int(i)) = Ty::primitive(n)
                    && matches!(field, "MIN" | "MAX")
                {
                    (
                        Ty::Int(i),
                        Value::Scalar(Constant::Int(if field == "MIN" {
                            i.min_bits(ptr)
                        } else {
                            i.max(ptr)
                        })),
                    )
                } else {
                    self.named(&self.world.canonical(&raw, span), span)?
                }
            }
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
                let (ty, left) = self.expression(a, if cmp { None } else { want })?;
                let expected = if matches!(op.as_str(), "<<" | ">>") {
                    &Ty::U32
                } else {
                    &ty
                };
                let (_, right) = self.expression(b, Some(expected))?;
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
                (ty, Value::Fields(values))
            }
            _ => {
                return Err(error(
                    "constant expressions cannot call functions or allocate",
                ));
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
