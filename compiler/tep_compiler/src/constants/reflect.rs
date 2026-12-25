//! Reflection produces immutable constants, never access to an object's storage.
use super::*;
use std::collections::BTreeSet;
type Args = [(Option<Name>, Expr)];

fn text(value: impl Into<String>) -> (Ty, Value) {
    (Ty::text(), Value::Scalar(Constant::Text(value.into())))
}

fn strings(values: impl IntoIterator<Item = String>, span: Span) -> DResult<(Ty, Value)> {
    let mut remaining = 65_536usize;
    let mut fields = Vec::new();
    for value in values {
        remaining = remaining.checked_sub(1 + value.len()).ok_or_else(|| {
            Diagnostic::new(
                "E0301",
                span,
                "reflection result exceeds the constant memory limit",
            )
        })?;
        fields.push(Value::Scalar(Constant::Text(value)));
    }
    Ok((
        Ty::Array(Box::new(Ty::text()), fields.len()),
        Value::Fields(fields),
    ))
}

impl World {
    fn display_type(&self, ty: &Ty, span: Span) -> String {
        fn visible(world: &World, ty: &Ty, span: Span) -> Ty {
            let mut out = ty.map(|child| visible(world, child, span));
            if let Ty::Adt(name, _) | Ty::Dyn(name) = &mut out {
                *name = world.visible_name(name, span);
            }
            out
        }
        visible(self, ty, span).to_string()
    }

    fn visible_name(&self, name: &str, span: Span) -> String {
        if let Some(item) = self.items.get(name)
            && item.span.file != span.file
            && !item.public
        {
            return "<private>".into();
        }
        if let Some(names) = self.config.names.get(&span.file)
            && let Some((local, _)) = names.iter().find(|(_, key)| *key == name)
        {
            return local.clone();
        }
        if name.starts_with("__") {
            return "<unimported>".into();
        }
        name.to_owned()
    }

    pub(crate) fn reflect(
        &self,
        op: &str,
        args: &Args,
        span: Span,
        params: &Substitution,
        stack: &mut Vec<String>,
    ) -> DResult<(Ty, Value)> {
        let error = |message: &str| Diagnostic::new("E0301", span, message);
        if matches!(op, "size_of" | "align_of" | "offset_of") {
            let n = self.layout_query(op, args, span, params, stack)?;
            return Ok((Ty::USIZE, Value::Scalar(Constant::Int(n.into()))));
        }
        let count = if matches!(op, "payload_types" | "implements") {
            2
        } else {
            1
        };
        if args.len() != count || args.iter().any(|(n, _)| n.is_some()) {
            return Err(error(&format!(
                "reflect.{op} expects {count} positional arguments"
            )));
        }
        let path = |i: usize| {
            args[i]
                .1
                .path()
                .ok_or_else(|| error("reflection expects a declaration name"))
        };
        let name = path(0)?;
        let key = self.canonical(&name, args[0].1.span);
        let ready = || {
            self.signatures_ready.then_some(()).ok_or_else(|| {
                error("this reflection query requires complete signatures and cannot determine a layout")
            })
        };
        if matches!(op, "parameters" | "result") {
            ready()?;
            let sig = self
                .functions
                .get(&key)
                .ok_or_else(|| error("expected a function name"))?;
            if self.methods.contains_key(&key) || self.visible_name(&key, span) == "<private>" {
                return Err(error("expected a visible module function"));
            }
            return if op == "result" {
                Ok(text(self.display_type(&sig.output, span)))
            } else {
                strings(sig.args.iter().map(|ty| self.display_type(ty, span)), span)
            };
        }
        if op == "attributes" {
            let item = self
                .items
                .get(&key)
                .ok_or_else(|| error("expected a declaration"))?;
            if self.methods.contains_key(&key) || (item.span.file != span.file && !item.public) {
                return Err(error("cannot inspect a private declaration"));
            }
            return strings(
                item.attrs.iter().map(|a| match &a.value {
                    Some(value) => format!("{}({value})", a.name.kind),
                    None => a.name.kind.clone(),
                }),
                span,
            );
        }
        let ty = self.ty_inner(&Type::named(Name::new(name, args[0].1.span)), params, stack)?;
        let render = |t: &Ty| self.display_type(t, span);
        let def = self.def(&ty).map(|(d, _)| d);
        if let Ty::Adt(name, _) = &ty
            && self
                .items
                .get(name)
                .is_some_and(|it| !it.public && it.span.file != span.file)
        {
            return Err(Diagnostic::new(
                "E0210",
                span,
                "cannot reflect a private type outside its module",
            ));
        }
        if def.is_some() && !self.opaque(&ty) {
            self.complete_layout(&ty, span)?;
        }
        match op {
            "name" => Ok(text(render(&ty))),
            "category" => Ok(text(match &ty {
                Ty::Unit => "unit",
                Ty::Never => "never",
                Ty::Int(_) => "integer",
                Ty::Float(_) => "float",
                Ty::Bool => "bool",
                Ty::Char => "char",
                Ty::Str => "str",
                Ty::Ref(..) => "reference",
                Ty::Raw(..) => "pointer",
                Ty::Slice(_) => "slice",
                Ty::Tuple(_) => "tuple",
                Ty::Fn(..) => "function",
                Ty::Dyn(_) => "trait_object",
                Ty::Array(..) | Ty::BoundArray(..) => "array",
                Ty::Adt(..) if self.opaque(&ty) => "opaque",
                Ty::Adt(..) if def.is_some_and(|d| d.is_enum()) => "enum",
                Ty::Adt(..) if def.is_some_and(|d| d.storage.union) => "union",
                Ty::Adt(..) if def.is_some() => "struct",
                Ty::Adt(..) => "builtin",
                Ty::Param(_) => "parameter",
                _ => return Err(error("cannot reflect this type")),
            })),
            "arguments" => {
                let Ty::Adt(_, actuals) = &ty else {
                    return Err(error("reflect.arguments expects a nominal type"));
                };
                strings(actuals.iter().map(render), span)
            }
            "fields" | "field_types" => {
                let def = def
                    .filter(|d| !d.is_enum())
                    .ok_or_else(|| error("expected a record"))?;
                let fields = self.fields(&ty);
                strings(
                    def.fields
                        .iter()
                        .zip(fields)
                        .filter(|(f, _)| f.public || f.span.file == span.file)
                        .map(|(field, ty)| {
                            if op == "fields" {
                                field.name.clone()
                            } else {
                                render(&ty)
                            }
                        }),
                    span,
                )
            }
            "variants" | "payload_types" => {
                let def = def
                    .filter(|d| d.is_enum())
                    .ok_or_else(|| error("expected an enum"))?;
                if op == "variants" {
                    return strings(def.variants.iter().map(|arm| arm.name.clone()), span);
                }
                let variant = path(1)?;
                let i = def
                    .variant(&variant)
                    .ok_or_else(|| error(&format!("unknown variant '{variant}'")))?;
                strings(self.payload(&ty, i).iter().map(render), span)
            }
            "implements" | "traits" | "methods" => {
                ready()?;
                let builtins = ["Copy", "Display", "Send", "Sync"];
                if op == "implements" {
                    let tr = self.canonical(&path(1)?, args[1].1.span);
                    if tr == "Drop" {
                        return Ok((
                            Ty::Bool,
                            Value::Scalar(Constant::Bool(
                                def.is_some_and(|d| d.destructor.is_some()),
                            )),
                        ));
                    }
                    if !builtins.contains(&tr.as_str())
                        && !self.items.get(&tr).is_some_and(|i| {
                            matches!(i.kind, ItemKind::Trait(_))
                                && (i.public || i.span.file == span.file)
                        })
                    {
                        return Err(error("expected a visible trait"));
                    }
                    return Ok((
                        Ty::Bool,
                        Value::Scalar(Constant::Bool(self.satisfies(&ty, &tr))),
                    ));
                }
                self.reflect_impls(&ty, op, span)
            }
            _ => Err(error(&format!("unknown core.reflect query '{op}'"))),
        }
    }

    fn reflect_impls(&self, ty: &Ty, op: &str, span: Span) -> DResult<(Ty, Value)> {
        let mut names = BTreeSet::new();
        if op == "traits" {
            for tr in ["Copy", "Display", "Send", "Sync"] {
                if self.satisfies(ty, tr) {
                    names.insert(tr.to_owned());
                }
            }
            if self.def(ty).is_some_and(|(d, _)| d.destructor.is_some()) {
                names.insert("Drop".into());
            }
        }
        let mut remaining = 65_536usize;
        for imp in &self.traits.impls {
            let Some(subs) = crate::traits::match_impl_target(&imp.target, ty, &imp.params) else {
                continue;
            };
            if !self.check_impl_bounds(imp, &subs, 32) {
                continue;
            }
            let mut prefix = String::new();
            if let Some(tr) = &imp.trait_name {
                let tr = self.visible_name(tr, span);
                if tr.starts_with('<') {
                    continue;
                }
                if op == "traits" {
                    names.insert(tr);
                    continue;
                }
                prefix = format!("{tr}.");
            }
            if op != "methods" {
                continue;
            }
            for (name, key) in &imp.methods {
                let item = &self.items[key];
                if !item.public && item.span.file != span.file {
                    continue;
                }
                let sig = &self.functions[key];
                let subst: Substitution = subs
                    .iter()
                    .map(|(param, t)| (format!("{key}::{param}"), t.clone()))
                    .collect();
                let render = |t: &Ty| self.display_type(&t.substitute(&subst), span);
                let params = sig.args.iter().map(render).collect::<Vec<_>>();
                let out = render(&sig.output);
                let signature = format!("{prefix}{name}({}) -> {out}", params.join(", "));
                remaining = remaining.checked_sub(signature.len()).ok_or_else(|| {
                    Diagnostic::new(
                        "E0301",
                        span,
                        "reflected methods exceed the constant memory limit",
                    )
                })?;
                names.insert(signature);
            }
        }
        strings(names, span)
    }
}
