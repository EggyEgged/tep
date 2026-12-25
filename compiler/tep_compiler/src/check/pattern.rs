use super::place::Storage;
use super::*;
use crate::coverage::{Domain, Shape};

fn product(columns: Vec<Vec<Shape>>, span: Span) -> DResult<Vec<Vec<Shape>>> {
    let mut rows = vec![vec![]];
    for column in columns {
        if rows.len().saturating_mul(column.len()) > 256 {
            return Err(Diagnostic::unsupported(
                span,
                "more than 256 alternatives in a pattern",
            ));
        }
        let mut expanded = vec![];
        for row in rows {
            for shape in &column {
                let mut r = row.clone();
                r.push(shape.clone());
                expanded.push(r)
            }
        }
        rows = expanded;
    }
    Ok(rows)
}

impl Checker<'_> {
    pub(super) fn patterns(&mut self, p: &Pattern, t: &Ty) -> DResult<Vec<Shape>> {
        let span = p.span;
        let error = || Diagnostic::new("E0301", span, format!("pattern does not match '{t}'"));
        Ok(match &p.kind {
            PatKind::Wild => vec![Shape::Any],
            PatKind::Bind(n) => vec![Shape::Bind(Name::new(n.clone(), span))],
            PatKind::Range(a, b, inclusive) => {
                let ty = self.inf.defaulted(t);
                self.inf.unify(t, &ty, span)?;
                let domain = match ty {
                    Ty::Char => Domain::Char,
                    Ty::Int(i) => Domain::Int(i, self.world.config.pointer_width),
                    _ => return Err(error()),
                };
                let lo = domain.key(a, span)?;
                let hi = domain.key(b, span)?;
                if lo > hi || (!inclusive && lo == hi) {
                    return Err(Diagnostic::new("E0301", span, "empty range pattern"));
                }
                vec![Shape::Range(domain, lo, hi - u128::from(!inclusive))]
            }
            PatKind::Sequence(ps, rest) => {
                let Some(item) = t.sequence_item() else {
                    return Err(error());
                };
                if ps.len() > 32 {
                    return Err(Diagnostic::unsupported(
                        span,
                        "more than 32 explicit elements in a sequence pattern",
                    ));
                }
                if let Ty::Array(_, n) = t
                    && (*n < ps.len() || rest.is_none() && *n != ps.len())
                {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("pattern cannot match an array of length {n}"),
                    ));
                }
                let columns = ps
                    .iter()
                    .map(|p| self.patterns(p, item))
                    .collect::<DResult<_>>()?;
                product(columns, span)?
                    .into_iter()
                    .map(|xs| Shape::Sequence(xs, *rest))
                    .collect()
            }
            PatKind::At(name, sub) => self
                .patterns(sub, t)?
                .into_iter()
                .map(|q| Shape::At(name.clone(), Box::new(q)))
                .collect(),
            PatKind::Lit(v) => {
                let literal = match v {
                    Literal::Int(raw) => {
                        let Ty::Int(i) = self.inf.defaulted(t) else {
                            return Err(error());
                        };
                        i.literal(raw, self.world.config.pointer_width, span)?;
                        let unsigned = parse_uint(raw.trim_start_matches('-')).ok_or_else(error)?;
                        Literal::Int(if raw.starts_with('-') && unsigned != 0 {
                            format!("-{unsigned}")
                        } else {
                            unsigned.to_string()
                        })
                    }
                    Literal::Text(_) if *t == Ty::text() => v.clone(),
                    Literal::Bool(_) if *t == Ty::Bool => v.clone(),
                    Literal::Char(_) if *t == Ty::Char => v.clone(),
                    _ => return Err(error()),
                };
                vec![Shape::Lit(literal)]
            }
            PatKind::Or(alts) => {
                let mut all = vec![];
                for pat in alts {
                    all.extend(self.patterns(pat, t)?);
                }
                if all.len() > 256 {
                    return Err(Diagnostic::unsupported(
                        span,
                        "more than 256 alternatives in a pattern",
                    ));
                }
                all
            }
            PatKind::Tuple(pats) => {
                if !matches!(t, Ty::Unit | Ty::Tuple(_)) {
                    return Err(error());
                }
                let fields = self.world.fields(t);
                if pats.len() != fields.len() {
                    return Err(error());
                }
                let columns = pats
                    .iter()
                    .zip(fields)
                    .map(|(p, ty)| self.patterns(p, &ty))
                    .collect::<DResult<_>>()?;
                product(columns, span)?
                    .into_iter()
                    .map(Shape::Product)
                    .collect()
            }
            PatKind::Record(path, fields, rest) => {
                if !t.is_adt(&self.world.canonical(&dotted(path), span)) {
                    return Err(error());
                }
                let Some((def, _)) = self.world.def(t) else {
                    return Err(error());
                };
                if def.is_enum() {
                    return Err(error());
                }
                if def.storage.union {
                    return Err(
                        Diagnostic::new("E0601", span, "union patterns are not supported")
                            .help("access the desired field directly in an unsafe block"),
                    );
                }
                for (field, _) in fields {
                    if def
                        .fields
                        .iter()
                        .any(|m| m.name == field.kind && !m.public && m.span.file != span.file)
                    {
                        return Err(Diagnostic::new("E0210", field.span, "field is private"));
                    }
                }
                let types = self.world.fields(t);
                let mut seen = std::collections::BTreeSet::new();
                let mut columns = vec![vec![Shape::Any]; types.len()];
                for (name, p) in fields {
                    let index = def
                        .fields
                        .iter()
                        .position(|m| m.name == name.kind)
                        .ok_or_else(error)?;
                    if !seen.insert(index) {
                        return Err(Diagnostic::new(
                            "E0301",
                            name.span,
                            "duplicate record pattern field",
                        ));
                    }
                    columns[index] = self.patterns(p, &types[index])?;
                }
                if !rest && seen.len() != types.len() {
                    return Err(error().help("name all fields or add '..'"));
                }
                product(columns, span)?
                    .into_iter()
                    .map(Shape::Product)
                    .collect()
            }
            PatKind::Path(path, pats) => {
                let text = self.world.canonical(&dotted(path), span);
                let (owner, variant) = match text.as_str() {
                    "Some" | "None" => ("Option", text.as_str()),
                    "Ok" | "Err" => ("Result", text.as_str()),
                    _ => text.rsplit_once('.').ok_or_else(|| unknown(&text, span))?,
                };
                if !t.is_adt(owner) {
                    return Err(error());
                }
                let (def, _) = self.world.def(t).ok_or_else(error)?;
                let i = def.variant(variant).ok_or_else(|| unknown(&text, span))?;
                let fields = self.world.payload(t, i);
                let pats = pats.as_deref().unwrap_or_default();
                if fields.len() != pats.len() {
                    return Err(error());
                }
                let columns = pats
                    .iter()
                    .zip(fields)
                    .map(|(p, ty)| self.patterns(p, &ty))
                    .collect::<DResult<_>>()?;
                product(columns, span)?
                    .into_iter()
                    .map(|xs| Shape::Variant(i, xs))
                    .collect()
            }
        })
    }
    pub(super) fn bindings(
        &self,
        shape: &Shape,
        ty: &Ty,
        bindings: &mut BTreeMap<String, Ty>,
    ) -> DResult<()> {
        match shape {
            Shape::At(n, sub) => {
                self.bindings(&Shape::Bind(n.clone()), ty, bindings)?;
                self.bindings(sub, ty, bindings)?;
            }
            Shape::Sequence(xs, _) => {
                for p in xs {
                    self.bindings(p, ty.sequence_item().unwrap(), bindings)?;
                }
            }
            Shape::Bind(n) => {
                if bindings.insert(n.kind.clone(), ty.clone()).is_some() {
                    return Err(Diagnostic::new(
                        "E0202",
                        n.span,
                        "duplicate binding in pattern",
                    ));
                }
            }
            Shape::Product(xs) | Shape::Variant(_, xs) => {
                let fields = if let Shape::Variant(i, _) = shape {
                    self.world.payload(ty, *i)
                } else {
                    self.world.fields(ty)
                };
                for (p, t) in xs.iter().zip(fields) {
                    self.bindings(p, &t, bindings)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn match_subject(&self, id: Local, span: Span) -> DResult<(Storage, Option<bool>)> {
        let mut s = Storage::temp(id, self.ty(id));
        if s.ty != Ty::text() && matches!(&s.ty, Ty::Ref(..)) {
            s = s.deref(span, false)?;
            let m = s.writable;
            Ok((s, Some(m)))
        } else {
            Ok((s, None))
        }
    }
}
