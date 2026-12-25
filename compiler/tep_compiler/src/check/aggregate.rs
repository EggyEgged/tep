use super::expr::arity;
use super::*;
impl Checker<'_> {
    pub(super) fn tuple(
        &mut self,
        xs: &[Expr],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        if xs.is_empty() {
            return Ok(self.constant(Ty::Unit, Constant::Unit, span));
        }
        let expected = expected.map(|t| self.inf.resolve(t));
        let mut args = vec![];
        for (i, x) in xs.iter().enumerate() {
            let want = if let Some(Ty::Tuple(ts)) = &expected {
                ts.get(i)
            } else {
                None
            };
            args.push(self.expr(x, want)?);
        }
        let ty = Ty::Tuple(args.iter().map(|id| self.ty(*id)).collect());
        Ok(self.value(ty, Rvalue::Aggregate(None, args), span))
    }
    pub(super) fn list(
        &mut self,
        xs: &[Expr],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        let want = expected.map(|t| self.inf.resolve(t));
        let (ty, element) = if let Some(Ty::Array(t, n)) = &want {
            if xs.len() != *n {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    format!("expected {n} elements, found {}", xs.len()),
                ));
            }
            (Ty::Array(t.clone(), *n), (**t).clone())
        } else if let Some(Ty::BoundArray(t, length)) = &want {
            self.inf.unify(length, &Ty::Const(xs.len()), span)?;
            (Ty::Array(t.clone(), xs.len()), (**t).clone())
        } else {
            self.world.require(Layer::Alloc, span, "a vector literal")?;
            let element = if let Some(Ty::Adt(n, args)) = &want
                && n == "Vec"
            {
                args[0].clone()
            } else {
                self.inf.fresh(Class::Any, span)
            };
            (Ty::vector(element.clone()), element)
        };
        let args = xs
            .iter()
            .map(|x| self.expr(x, Some(&element)))
            .collect::<DResult<_>>()?;
        Ok(self.value(ty, Rvalue::Aggregate(None, args), span))
    }
    fn construct_type(&mut self, n: &str, want: Option<&Ty>, span: Span) -> DResult<Ty> {
        let def = self.world.defs.get(n).ok_or_else(|| unknown(n, span))?;
        if let Some(t) = want.map(|t| self.inf.resolve(t))
            && t.is_adt(n)
        {
            return Ok(t);
        }
        let ts = def
            .params
            .iter()
            .map(|_| self.inf.fresh(Class::Any, span))
            .collect();
        Ok(Ty::adt(n, ts))
    }
    pub(super) fn constructor(
        &mut self,
        name: &str,
        args: Option<&[(Option<Name>, Expr)]>,
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Option<Local>> {
        let (owner, variant) = match name {
            "Some" | "None" => ("Option", Some(name)),
            "Ok" | "Err" => ("Result", Some(name)),
            _ => {
                if let Some((n, v)) = name.rsplit_once('.') {
                    (n, Some(v))
                } else {
                    (name, None)
                }
            }
        };
        let inferred;
        let owner = if owner.is_empty() {
            inferred = expected.map(|ty| self.inf.resolve(ty));
            let Some(Ty::Adt(n, _)) = &inferred else {
                return Err(Diagnostic::new(
                    "E0302",
                    span,
                    "a leading-dot variant needs an expected enum type",
                )
                .help("qualify the variant or annotate the result"));
            };
            n.as_str()
        } else if owner == "Self" {
            if let Some(Ty::Adt(n, _)) = self.sig.params.get("Self") {
                n.as_str()
            } else {
                return Err(unknown("Self", span));
            }
        } else {
            owner
        };
        let Some(def) = self.world.defs.get(owner) else {
            return Ok(None);
        };
        if let Some(v) = variant {
            let Some(index) = def.variant(v) else {
                return Ok(None);
            };
            let ty = self.construct_type(owner, expected, span)?;
            let fields = self.world.payload(&ty, index);
            if fields.is_empty() == args.is_some() {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    if args.is_some() {
                        "a fieldless variant takes no parentheses"
                    } else {
                        "variant requires a payload"
                    },
                ));
            }
            let args = args.unwrap_or_default();
            arity(args.len(), fields.len(), span)?;
            let mut values = vec![];
            for ((label, x), field) in args.iter().zip(&fields) {
                if label.is_some() {
                    return Err(Diagnostic::new(
                        "E0301",
                        x.span,
                        "enum fields are positional",
                    ));
                }
                values.push(self.expr(x, Some(field))?);
            }
            return Ok(Some(self.value(
                ty,
                Rvalue::Aggregate(Some(index), values),
                span,
            )));
        }
        let Some(args) = args else { return Ok(None) };
        if def.is_enum() {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "choose a variant to construct an enum",
            ));
        }
        let ty = self.construct_type(owner, expected, span)?;
        self.world.ensure_sized(&ty, span)?;
        let fields = self.world.fields(&ty);
        if def.storage.union && args.len() != 1 {
            return Err(Diagnostic::new(
                "E0610",
                span,
                "initialize exactly one union field",
            ));
        }
        let mut values = vec![None; fields.len()];
        for (pos, (label, x)) in args.iter().enumerate() {
            let shorthand;
            let label = if let Some(label) = label {
                label
            } else if let ExprKind::Name(n) = &x.kind {
                shorthand = Name::new(n.clone(), x.span);
                &shorthand
            } else {
                return Err(Diagnostic::new(
                    "E0301",
                    x.span,
                    "name this record field or use a same-named local",
                ));
            };
            if label.kind == ".." {
                if pos + 1 != args.len() || def.storage.overlaps() || def.destructor.is_some() {
                    return Err(Diagnostic::new(
                        "E0301",
                        x.span,
                        "record update requires a final base and a plain record without Drop",
                    ));
                }
                let base = self.expr(x, Some(&ty))?;
                for (i, slot) in values.iter_mut().enumerate() {
                    if slot.is_none() {
                        let p = Place::new(base).project(Projection::Field(i));
                        *slot = Some(self.value(fields[i].clone(), Rvalue::Read(p), x.span));
                    }
                }
                continue;
            }
            let i = def
                .fields
                .iter()
                .position(|m| m.name == label.kind)
                .ok_or_else(|| unknown(&label.kind, label.span))?;
            if !def.fields[i].public && def.fields[i].span.file != span.file {
                return Err(Diagnostic::new("E0210", label.span, "field is private")
                    .label(def.fields[i].span, "declared here"));
            }
            if values[i].is_some() {
                return Err(Diagnostic::new(
                    "E0301",
                    label.span,
                    "duplicate record field",
                ));
            }
            let value = self.expr(x, Some(&fields[i]))?;
            if def.storage.union {
                return Ok(Some(self.value(
                    ty,
                    Rvalue::Aggregate(Some(i), vec![value]),
                    span,
                )));
            }
            values[i] = Some(value);
        }
        for (i, field) in def.fields.iter().enumerate() {
            if !field.public && field.span.file != span.file {
                return Err(Diagnostic::new("E0210", span, "field is private")
                    .label(field.span, "declared here"));
            }
            if values[i].is_none()
                && let Some(Item {
                    kind: ItemKind::Struct(syntax),
                    ..
                }) = self.world.items.get(owner)
                && let Some(default) = &syntax[i].default
            {
                values[i] = Some(self.expr(default, Some(&fields[i]))?);
            }
        }
        let values = values
            .into_iter()
            .enumerate()
            .map(|(i, x)| {
                x.ok_or_else(|| {
                    Diagnostic::new(
                        "E0301",
                        span,
                        format!("missing field '{}'", def.fields[i].name),
                    )
                })
            })
            .collect::<DResult<_>>()?;
        Ok(Some(self.value(ty, Rvalue::Aggregate(None, values), span)))
    }
}
