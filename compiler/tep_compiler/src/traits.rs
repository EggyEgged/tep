//! Trait contracts and implementations over uniform nominal heads. A head
//! covers every substitution for its owner, so coherence requires a unique pair.
use crate::{World, types::*};
use std::collections::{BTreeMap, BTreeSet};
use tep_frontend::{DResult, Diagnostic, Span, ast::*};

#[derive(Debug, Default, Clone)]
pub struct Traits {
    pub callables: BTreeMap<String, (String, Ty)>,
    pub implementations: BTreeMap<(String, String), Span>,
    pub bounds: BTreeMap<String, BTreeSet<String>>,
    pub projections: BTreeMap<String, Substitution>,
    pub method_types: BTreeMap<String, Substitution>,
    pub associated: BTreeMap<(String, String), Substitution>,
    pub methods: BTreeMap<(String, String), BTreeMap<String, String>>,
    pub requirements: BTreeMap<(String, String), Vec<Generic>>,
}

impl World {
    pub(crate) fn object_methods(&self, name: &str, span: Span) -> DResult<Vec<Item>> {
        let members = self.requirements(name, span)?;
        for m in &members {
            let error = || {
                Diagnostic::new(
                    "E0504",
                    span,
                    format!("'{name}' cannot be used as a borrowed trait object"),
                )
                .label(m.span, "this member requires a concrete implementation")
                .help("use a borrowed self receiver and avoid Self in arguments or results")
            };
            let ItemKind::Function(f) = &m.kind else {
                return Err(error());
            };
            if !matches!(f.args.first(),Some((n,t)) if n.kind=="self" && matches!(t.kind,TypeKind::Ref(None,_,_)))
            {
                return Err(error());
            }
            for t in f.args.iter().skip(1).map(|(_, t)| t).chain([&f.output]) {
                // Do not recursively resolve object types here.
                if !object_value(t) {
                    return Err(error());
                }
            }
        }
        Ok(members)
    }
    pub(crate) fn requirements(&self, name: &str, span: Span) -> DResult<Vec<Item>> {
        let Some(Item {
            kind: ItemKind::Trait(items),
            params,
            ..
        }) = self.items.get(name)
        else {
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("unknown trait '{name}'"),
            ));
        };
        if !params.is_empty() || items.iter().any(|m| !m.params.is_empty()) {
            return Err(Diagnostic::unsupported(
                span,
                "generic trait declarations or method-level trait parameters",
            ));
        }
        let mut seen = BTreeMap::new();
        for item in items {
            if let Some(old) = seen.insert(&item.name.kind, item.span) {
                return Err(
                    Diagnostic::new("E0502", item.span, "duplicate trait member")
                        .label(old, "previous declaration"),
                );
            }
        }
        Ok(items.clone())
    }
    pub(crate) fn implement(
        &mut self,
        interface: &Type,
        ty: &Ty,
        members: &[Item],
        generics: &[Generic],
    ) -> DResult<()> {
        let TypeKind::Path(path, args) = &interface.kind else {
            return Err(Diagnostic::new(
                "E0501",
                interface.span,
                "expected trait name",
            ));
        };
        let name = self.canonical(&dotted(path), interface.span);
        if !args.is_empty() {
            return Err(Diagnostic::unsupported(
                interface.span,
                "parameterized trait implementations",
            ));
        }
        let scalar;
        let owner = match ty {
            Ty::Adt(owner, _) => owner,
            Ty::Int(_) => {
                scalar = ty.to_string();
                &scalar
            }
            _ => unreachable!(),
        };
        let requirements = self.requirements(&name, interface.span)?;
        let key = (name.clone(), owner.clone());
        self.traits
            .implementations
            .insert(key.clone(), interface.span);
        self.traits
            .requirements
            .insert(key.clone(), generics.to_vec());
        let mut supplied = BTreeMap::new();
        for m in members {
            if m.public || !m.params.is_empty() || supplied.insert(m.name.kind.clone(), m).is_some()
            {
                return Err(Diagnostic::new(
                    "E0501",
                    m.span,
                    "expected a unique trait member without pub or type parameters",
                ));
            }
        }
        let mut params: Substitution = generics
            .iter()
            .map(|g| (g.name.kind.clone(), Ty::Param(g.name.kind.clone())))
            .collect();
        params.insert("Self".into(), ty.clone());
        let mut assoc = Substitution::new();
        for r in &requirements {
            if !matches!(r.kind, ItemKind::Associated(_)) {
                continue;
            }
            let Some(Item {
                kind: ItemKind::Associated(Some(t)),
                ..
            }) = supplied.remove(&r.name.kind)
            else {
                return Err(Diagnostic::new(
                    "E0501",
                    interface.span,
                    format!("missing associated type '{}'", r.name.kind),
                )
                .label(r.span, "required here"));
            };
            let actual = self.value_with(t, &params)?;
            if self.has_ref(&actual) {
                return Err(Diagnostic::unsupported(t.span, "borrowed associated types"));
            }
            params.insert(format!("Self.{}", r.name.kind), actual.clone());
            assoc.insert(r.name.kind.clone(), actual);
        }
        self.traits.associated.insert(key, assoc.clone());
        for r in &requirements {
            let ItemKind::Function(contract) = &r.kind else {
                continue;
            };
            let implementation = supplied.remove(&r.name.kind).unwrap_or(r);
            let ItemKind::Function(f) = &implementation.kind else {
                return Err(Diagnostic::new(
                    "E0501",
                    implementation.span,
                    "expected a method",
                ));
            };
            if f.body.is_none() {
                return Err(Diagnostic::new(
                    "E0501",
                    interface.span,
                    format!("missing required method '{}'", r.name.kind),
                )
                .label(r.span, "required here"));
            }
            let signature = |f: &Function| -> DResult<_> {
                let args = f
                    .args
                    .iter()
                    .map(|(n, t)| Ok((n.kind == "self", self.value_with(t, &params)?)))
                    .collect::<DResult<Vec<_>>>()?;
                Ok((args, self.value_with(&f.output, &params)?, f.unsafe_))
            };
            if signature(contract)? != signature(f)? {
                return Err(Diagnostic::new(
                    "E0501",
                    implementation.span,
                    "method does not match trait signature",
                )
                .label(r.span, "required here"));
            }
            let key = format!("{owner}.__trait_{name}.{}", r.name.kind);
            let mut actual = implementation.clone();
            actual.public = self.items[&name].public;
            actual.params = generics.to_vec();
            self.install_method(owner, &name, ty, &assoc, key, actual)?;
        }
        if let Some(m) = supplied.values().next() {
            return Err(Diagnostic::new("E0501", m.span, "trait has no such member"));
        }
        Ok(())
    }
    fn install_method(
        &mut self,
        owner: &str,
        name: &str,
        ty: &Ty,
        assoc: &Substitution,
        key: String,
        item: Item,
    ) -> DResult<()> {
        if let Some(old) = self.items.get(&key) {
            return Err(Diagnostic::new("E0502", item.span, "conflicting methods")
                .label(old.span, "previous method"));
        }
        self.traits
            .methods
            .entry((owner.into(), item.name.kind.clone()))
            .or_default()
            .insert(name.into(), key.clone());
        self.traits.method_types.insert(key.clone(), assoc.clone());
        self.methods.insert(key.clone(), ty.clone());
        self.items.insert(key, item);
        Ok(())
    }
    pub(crate) fn contracts(&mut self) -> DResult<()> {
        for (key, item) in self.items.clone() {
            if let ItemKind::Trait(_) = item.kind {
                self.add_bound(
                    &format!("__trait_{key}"),
                    &key,
                    item.span,
                    true,
                    Substitution::new(),
                )?;
            } else if matches!(item.kind, ItemKind::Function(_)) {
                let params: Substitution = item
                    .params
                    .iter()
                    .map(|g| {
                        (
                            g.name.kind.clone(),
                            Ty::Param(format!("{key}::{}", g.name.kind)),
                        )
                    })
                    .collect();
                for param in item.params {
                    for bound in param.bounds {
                        let TypeKind::Path(path, args) = bound.kind else {
                            unreachable!()
                        };
                        let name = self.canonical(&dotted(&path), bound.span);
                        let id = format!("{key}::{}", param.name.kind);
                        if matches!(name.as_str(), "Fn" | "FnMut" | "FnOnce") {
                            let Some((output, inputs)) = args.split_last() else {
                                return Err(Diagnostic::new(
                                    "E0501",
                                    bound.span,
                                    "callable bounds require a result type",
                                ));
                            };
                            let inputs = inputs
                                .iter()
                                .map(|t| self.value_with(t, &params))
                                .collect::<DResult<Vec<_>>>()?;
                            let output = self.value_with(output, &params)?;
                            if self.has_ref(&output) {
                                return Err(Diagnostic::unsupported(
                                    bound.span,
                                    "borrowed callable results",
                                ));
                            }
                            if self
                                .traits
                                .callables
                                .insert(id, (name, Ty::Fn(inputs, Box::new(output))))
                                .is_some()
                            {
                                return Err(Diagnostic::new(
                                    "E0501",
                                    bound.span,
                                    "multiple callable bounds for one type",
                                ));
                            }
                            continue;
                        }
                        let mut equalities = Substitution::new();
                        for arg in args {
                            let TypeKind::Binding(field, ty) = arg.kind else {
                                return Err(Diagnostic::unsupported(
                                    arg.span,
                                    "positional trait arguments",
                                ));
                            };
                            if equalities
                                .insert(field.kind, self.value_with(&ty, &params)?)
                                .is_some()
                            {
                                return Err(Diagnostic::new(
                                    "E0501",
                                    arg.span,
                                    "duplicate associated type constraint",
                                ));
                            }
                        }
                        self.add_bound(&id, &name, bound.span, false, equalities)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn add_bound(
        &mut self,
        param: &str,
        name: &str,
        span: Span,
        check_default: bool,
        mut equalities: Substitution,
    ) -> DResult<()> {
        self.traits
            .bounds
            .entry(param.into())
            .or_default()
            .insert(name.into());
        if matches!(name, "Copy" | "Display") && equalities.is_empty() {
            return Ok(());
        }
        let members = self.requirements(name, span)?;
        let mut assoc = Substitution::new();
        for m in &members {
            if matches!(m.kind, ItemKind::Associated(_)) {
                let field = &m.name.kind;
                let t = equalities
                    .remove(field)
                    .unwrap_or_else(|| Ty::Param(format!("{param}.{field}")));
                if self
                    .traits
                    .projections
                    .entry(param.into())
                    .or_default()
                    .insert(field.clone(), t.clone())
                    .is_some()
                {
                    return Err(Diagnostic::new(
                        "E0501",
                        span,
                        format!("ambiguous associated type '{field}'"),
                    ));
                }
                assoc.insert(field.clone(), t);
            }
        }
        if let Some(field) = equalities.keys().next() {
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("'{name}' has no associated type '{field}'"),
            ));
        }
        for mut m in members {
            let ItemKind::Function(f) = &mut m.kind else {
                continue;
            };
            if !check_default {
                f.body = None
            }
            m.public = true;
            let key = format!("{param}.__trait_{name}.{}", m.name.kind);
            self.install_method(param, name, &Ty::Param(param.into()), &assoc, key, m)?;
        }
        Ok(())
    }
    pub fn projection(&self, t: &Ty, name: &str, field: &str) -> Option<Ty> {
        match t {
            Ty::Param(p) => self.traits.projections.get(p)?.get(field).cloned(),
            Ty::Adt(owner, args) => {
                let key = (name.to_owned(), owner.clone());
                let params = self
                    .traits
                    .requirements
                    .get(&key)?
                    .iter()
                    .map(|g| g.name.kind.clone())
                    .zip(args.iter().cloned())
                    .collect();
                Some(
                    self.traits
                        .associated
                        .get(&key)?
                        .get(field)?
                        .substitute(&params),
                )
            }
            _ => None,
        }
    }
    pub fn satisfies(&self, t: &Ty, name: &str) -> bool {
        if let Ty::Param(p) = t {
            return self
                .traits
                .bounds
                .get(p)
                .is_some_and(|set| set.contains(name));
        }
        if name == "Copy" {
            return self.copy(t);
        }
        if name == "Display" {
            if let Ty::Ref(_, inner) = t {
                return **inner == Ty::Str || self.satisfies(inner, name);
            }
            return t.displayable();
        }
        if matches!(t, Ty::Int(_)) {
            return self
                .traits
                .implementations
                .contains_key(&(name.into(), t.to_string()));
        }
        if let Ty::Adt(n, args) = t
            && let Some(params) = self.traits.requirements.get(&(name.into(), n.clone()))
        {
            let substitutions: Substitution = params
                .iter()
                .zip(args)
                .map(|(g, t)| (g.name.kind.clone(), t.clone()))
                .collect();
            return params.iter().zip(args).all(|(g, t)| {
                g.bounds.iter().all(|bound| {
                    let TypeKind::Path(path, bindings) = &bound.kind else {
                        return false;
                    };
                    let trait_name = self.canonical(&dotted(path), bound.span);
                    self.satisfies(t, &trait_name)
                        && bindings.iter().all(|binding| {
                            let TypeKind::Binding(field, required) = &binding.kind else {
                                return false;
                            };
                            let Ok(expected) = self.value_with(required, &substitutions) else {
                                return false;
                            };
                            self.projection(t, &trait_name, &field.kind).as_ref() == Some(&expected)
                        })
                })
            });
        }
        false
    }
}

fn object_value(ty: &Type) -> bool {
    match &ty.kind {
        TypeKind::Path(p, args) => p[0].kind != "Self" && args.iter().all(object_value),
        TypeKind::Tuple(ts) => ts.iter().all(object_value),
        TypeKind::Array(t, _) => object_value(t),
        _ => false,
    }
}
