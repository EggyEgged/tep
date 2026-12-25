//! Trait contracts, structural implementation matching, coherence, and projection.
use crate::{World, data::parameter_key, types::*};
use std::collections::{BTreeMap, BTreeSet};
use tep_frontend::{DResult, Diagnostic, Span, ast::*};

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ImplDef {
    pub id: usize,
    pub trait_name: Option<String>,
    pub params: Vec<Generic>,
    pub target: Ty,
    pub associated: Substitution,
    pub methods: BTreeMap<String, String>,
    pub span: Span,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Default, Clone)]
pub struct Traits {
    pub(crate) drop_instances: BTreeMap<Ty, String>,
    pub callables: BTreeMap<String, (String, Ty)>,
    pub implementations: BTreeMap<(String, String), Span>,
    pub impls: Vec<ImplDef>,
    // Posting lists keep insertion order for coherent lookup and ambiguity notes.
    by_trait: BTreeMap<String, Vec<usize>>,
    by_method: BTreeMap<String, Vec<usize>>,
    pub bounds: BTreeMap<String, BTreeSet<String>>,
    pub projections: BTreeMap<String, Substitution>,
    pub projection_by_trait: BTreeMap<(String, String), Substitution>,
    pub method_types: BTreeMap<String, Substitution>,
    pub associated: BTreeMap<(String, String), Substitution>,
    pub methods: BTreeMap<(String, String), BTreeMap<String, String>>,
    pub requirements: BTreeMap<(String, String), Vec<Generic>>,
}

impl Traits {
    fn register(&mut self, imp: ImplDef) {
        debug_assert_eq!(imp.id, self.impls.len());
        if let Some(name) = &imp.trait_name {
            self.by_trait.entry(name.clone()).or_default().push(imp.id);
        }
        for name in imp.methods.keys() {
            self.by_method.entry(name.clone()).or_default().push(imp.id);
        }
        self.impls.push(imp);
    }

    fn candidates(&self, name: &str) -> impl Iterator<Item = &ImplDef> {
        self.by_method
            .get(name)
            .into_iter()
            .flatten()
            .map(|&i| &self.impls[i])
    }

    fn implementations(&self, name: &str) -> impl Iterator<Item = &ImplDef> {
        self.by_trait
            .get(name)
            .into_iter()
            .flatten()
            .map(|&i| &self.impls[i])
    }
}

fn impl_type_params(generics: &[Generic]) -> BTreeSet<String> {
    generics
        .iter()
        .filter(|g| !g.name.kind.starts_with('\''))
        .map(parameter_key)
        .collect()
}

fn rename_params(ty: &Ty, prefix: &str, params: &BTreeSet<String>) -> Ty {
    match ty {
        Ty::Param(name) if params.contains(name) => Ty::Param(format!("{prefix}{name}")),
        _ => ty.map(|child| rename_params(child, prefix, params)),
    }
}

fn apply_subst(ty: &Ty, subs: &Substitution) -> Ty {
    match ty {
        Ty::Param(name) => match subs.get(name) {
            Some(bound) => apply_subst(bound, subs),
            None => ty.clone(),
        },
        _ => ty.map(|child| apply_subst(child, subs)),
    }
}

fn occurs_param(name: &str, ty: &Ty, depth: usize) -> bool {
    if depth == 0 {
        return true;
    }
    match ty {
        Ty::Param(p) => p == name,
        _ => ty
            .children()
            .into_iter()
            .any(|c| occurs_param(name, c, depth - 1)),
    }
}

fn is_flex(name: &str) -> bool {
    name.starts_with("__L::") || name.starts_with("__R::")
}

fn unify_inner(a: &Ty, b: &Ty, subs: &mut Substitution, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    let a = apply_subst(a, subs);
    let b = apply_subst(b, subs);
    if a == b {
        return true;
    }
    match (&a, &b) {
        (Ty::Param(p), other) if is_flex(p) => {
            if occurs_param(p, other, depth - 1) {
                return false;
            }
            subs.insert(p.clone(), other.clone());
            true
        }
        (other, Ty::Param(p)) if is_flex(p) => {
            if occurs_param(p, other, depth - 1) {
                return false;
            }
            subs.insert(p.clone(), other.clone());
            true
        }
        (Ty::Ref(m1, t1), Ty::Ref(m2, t2)) | (Ty::Raw(m1, t1), Ty::Raw(m2, t2)) => {
            m1 == m2 && unify_inner(t1, t2, subs, depth - 1)
        }
        (Ty::Slice(t1), Ty::Slice(t2)) => unify_inner(t1, t2, subs, depth - 1),
        (Ty::Array(t1, n1), Ty::Array(t2, n2)) => n1 == n2 && unify_inner(t1, t2, subs, depth - 1),
        (Ty::BoundArray(t1, n1), Ty::BoundArray(t2, n2)) => {
            unify_inner(n1, n2, subs, depth - 1) && unify_inner(t1, t2, subs, depth - 1)
        }
        (Ty::BoundArray(t1, n1), Ty::Array(t2, n2))
        | (Ty::Array(t2, n2), Ty::BoundArray(t1, n1)) => {
            unify_inner(n1, &Ty::Const(*n2), subs, depth - 1)
                && unify_inner(t1, t2, subs, depth - 1)
        }
        (Ty::Tuple(ts1), Ty::Tuple(ts2)) if ts1.len() == ts2.len() => ts1
            .iter()
            .zip(ts2)
            .all(|(x, y)| unify_inner(x, y, subs, depth - 1)),
        (Ty::Adt(n1, args1), Ty::Adt(n2, args2)) if n1 == n2 && args1.len() == args2.len() => args1
            .iter()
            .zip(args2)
            .all(|(x, y)| unify_inner(x, y, subs, depth - 1)),
        (Ty::Fn(args1, r1), Ty::Fn(args2, r2)) if args1.len() == args2.len() => {
            args1
                .iter()
                .zip(args2)
                .all(|(x, y)| unify_inner(x, y, subs, depth - 1))
                && unify_inner(r1, r2, subs, depth - 1)
        }
        _ => false,
    }
}

pub(crate) fn unify_impl_targets(
    a: &Ty,
    a_params: &[Generic],
    b: &Ty,
    b_params: &[Generic],
) -> bool {
    let left = rename_params(a, "__L::", &impl_type_params(a_params));
    let right = rename_params(b, "__R::", &impl_type_params(b_params));
    let mut subs = Substitution::new();
    unify_inner(&left, &right, &mut subs, 64)
}

fn match_inner(
    pattern: &Ty,
    actual: &Ty,
    params: &BTreeSet<String>,
    out: &mut Substitution,
    depth: usize,
) -> bool {
    if depth == 0 {
        return false;
    }
    match (pattern, actual) {
        (Ty::Param(p), _) if params.contains(p) => {
            if let Some(existing) = out.get(p) {
                existing == actual
            } else {
                out.insert(p.clone(), actual.clone());
                true
            }
        }
        (Ty::Ref(m1, t1), Ty::Ref(m2, t2)) | (Ty::Raw(m1, t1), Ty::Raw(m2, t2)) => {
            m1 == m2 && match_inner(t1, t2, params, out, depth - 1)
        }
        (Ty::Slice(t1), Ty::Slice(t2)) => match_inner(t1, t2, params, out, depth - 1),
        (Ty::Array(t1, n1), Ty::Array(t2, n2)) => {
            n1 == n2 && match_inner(t1, t2, params, out, depth - 1)
        }
        (Ty::BoundArray(t1, n1), Ty::BoundArray(t2, n2)) => {
            match_inner(n1, n2, params, out, depth - 1)
                && match_inner(t1, t2, params, out, depth - 1)
        }
        (Ty::BoundArray(t1, n1), Ty::Array(t2, n2)) => {
            match_inner(n1, &Ty::Const(*n2), params, out, depth - 1)
                && match_inner(t1, t2, params, out, depth - 1)
        }
        (Ty::Tuple(ts1), Ty::Tuple(ts2)) if ts1.len() == ts2.len() => ts1
            .iter()
            .zip(ts2)
            .all(|(x, y)| match_inner(x, y, params, out, depth - 1)),
        (Ty::Adt(n1, args1), Ty::Adt(n2, args2)) if n1 == n2 && args1.len() == args2.len() => args1
            .iter()
            .zip(args2)
            .all(|(x, y)| match_inner(x, y, params, out, depth - 1)),
        (Ty::Fn(args1, r1), Ty::Fn(args2, r2)) if args1.len() == args2.len() => {
            args1
                .iter()
                .zip(args2)
                .all(|(x, y)| match_inner(x, y, params, out, depth - 1))
                && match_inner(r1, r2, params, out, depth - 1)
        }
        _ => pattern == actual,
    }
}

pub(crate) fn match_impl_target(
    pattern: &Ty,
    actual: &Ty,
    generics: &[Generic],
) -> Option<Substitution> {
    let params = impl_type_params(generics);
    let mut subs = Substitution::new();
    match_inner(pattern, actual, &params, &mut subs, 64).then_some(subs)
}

fn callable_satisfies(found: &str, required: &str) -> bool {
    match required {
        "Fn" => found == "Fn",
        "FnMut" => matches!(found, "Fn" | "FnMut"),
        "FnOnce" => true,
        _ => false,
    }
}

impl World {
    pub(crate) fn user_method_name<'a>(&'a self, key: &'a str) -> &'a str {
        self.items
            .get(key)
            .map(|it| it.name.kind.as_str())
            .unwrap_or_else(|| key.rsplit('.').next().unwrap_or(key))
    }
    pub(crate) fn object_methods(&self, name: &str, span: Span) -> DResult<Vec<Item>> {
        let members = self.requirements(name, span)?;
        for m in &members {
            let error = || {
                Diagnostic::new(
                    "E0504",
                    span,
                    format!("'{name}' cannot be used as a trait object"),
                )
                .label(m.span, "this member requires a concrete implementation")
                .help("use a borrowed self receiver and avoid Self in arguments or results")
            };
            let ItemKind::Function(f) = &m.kind else {
                return Err(error());
            };
            if !m.params.is_empty()
                || !matches!(f.args.first(),Some((n,t)) if n.kind=="self" && matches!(t.kind,TypeKind::Ref(None,_,_)))
            {
                return Err(error());
            }
            for (_, t) in f.args.iter().skip(1) {
                if !object_value_arg(t) {
                    return Err(error());
                }
            }
            // Do not recursively resolve object types here.
            if !object_value(&f.output) {
                return Err(error());
            }
        }
        Ok(members)
    }
    // Marker bounds do not introduce methods or associated type slots.
    // Compare their canonical sets, independent of spelling order.
    fn method_bounds(&self, param: &Generic) -> DResult<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        for bound in &param.bounds {
            let name = match &bound.kind {
                TypeKind::Path(path, args) if args.is_empty() => {
                    self.canonical(&dotted(path), bound.span)
                }
                TypeKind::Lifetime(life) if life == "'static" => life.clone(),
                _ => String::new(),
            };
            if !matches!(
                name.as_str(),
                "Copy" | "Display" | "Send" | "Sync" | "'static"
            ) {
                return Err(Diagnostic::unsupported(
                    bound.span,
                    "generic trait method bounds other than Copy, Display, Send, Sync or 'static",
                ));
            }
            if !out.insert(name) {
                return Err(Diagnostic::new(
                    "E0501",
                    bound.span,
                    "duplicate generic method bound",
                ));
            }
        }
        Ok(out)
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
        if !params.is_empty()
            || items.iter().any(|m| {
                m.params
                    .iter()
                    .any(|p| p.name.kind.starts_with('\'') || p.constant)
            })
        {
            return Err(Diagnostic::unsupported(
                span,
                "constant or lifetime generic trait methods",
            ));
        }
        let mut seen = BTreeMap::new();
        for item in items {
            for param in &item.params {
                self.method_bounds(param)?;
            }
            if let Some(old) = seen.insert(&item.name.kind, item.span) {
                return Err(
                    Diagnostic::new("E0502", item.span, "duplicate trait member")
                        .label(old, "previous declaration"),
                );
            }
        }
        Ok(items.clone())
    }
    pub(crate) fn check_trait_overlap(
        &self,
        trait_name: &str,
        params: &[Generic],
        target: &Ty,
        span: Span,
    ) -> DResult<()> {
        for old in self.traits.implementations(trait_name) {
            if unify_impl_targets(&old.target, &old.params, target, params) {
                return Err(Diagnostic::new(
                    "E0502",
                    span,
                    format!("overlapping implementations of {trait_name} for {target}"),
                )
                .label(old.span, "previous implementation"));
            }
        }
        Ok(())
    }
    pub(crate) fn check_inherent_overlap(
        &self,
        params: &[Generic],
        target: &Ty,
        members: &[Item],
    ) -> DResult<()> {
        for old in &self.traits.impls {
            if old.trait_name.is_none()
                && unify_impl_targets(&old.target, &old.params, target, params)
            {
                for m in members {
                    if let Some(prev_key) = old.methods.get(&m.name.kind) {
                        let prev_span = self
                            .items
                            .get(prev_key)
                            .map(|it| it.name.span)
                            .unwrap_or(old.span);
                        return Err(Diagnostic::new(
                            "E0502",
                            m.name.span,
                            format!("overlapping inherent method '{}' for {target}", m.name.kind),
                        )
                        .label(prev_span, "previous implementation"));
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn implement_inherent(
        &mut self,
        ty: &Ty,
        target_ast: &Type,
        members: &[Item],
        generics: &[Generic],
        span: Span,
    ) -> DResult<()> {
        self.check_inherent_overlap(generics, ty, members)?;
        let impl_id = self.traits.impls.len();
        let mut method_map = BTreeMap::new();
        let rewrite_self = type_has_lifetime(target_ast);
        for member in members {
            if !matches!(member.kind, ItemKind::Function(_)) {
                return Err(Diagnostic::new(
                    "E0501",
                    member.span,
                    "associated types require a trait",
                ));
            }
            let key = if let Ty::Adt(n, _) = ty {
                let plain = format!("{n}.{}", member.name.kind);
                if self.items.contains_key(&plain) {
                    format!("__impl{impl_id}.{}", member.name.kind)
                } else {
                    plain
                }
            } else {
                format!("__impl{impl_id}.{}", member.name.kind)
            };
            if let Some(old) = self.items.get(&key) {
                return Err(crate::resolve::duplicate(&member.name, old.name.span));
            }
            let mut method = member.clone();
            if rewrite_self {
                rewrite_method_self(&mut method, target_ast);
            }
            let existing: BTreeSet<_> = method.params.iter().map(|g| &g.name.kind).collect();
            for g in generics {
                if existing.contains(&g.name.kind) {
                    return Err(Diagnostic::new(
                        "E0202",
                        g.name.span,
                        format!("duplicate parameter '{}'", g.name.kind),
                    ));
                }
            }
            method.params.splice(..0, generics.to_vec());
            method_map.insert(member.name.kind.clone(), key.clone());
            self.methods.insert(key.clone(), ty.clone());
            self.items.insert(key, method);
        }
        self.traits.register(ImplDef {
            id: impl_id,
            trait_name: None,
            params: generics.to_vec(),
            target: ty.clone(),
            associated: Substitution::new(),
            methods: method_map,
            span,
        });
        Ok(())
    }
    pub(crate) fn implement(
        &mut self,
        interface: &Type,
        ty: &Ty,
        target_ast: &Type,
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
        if matches!(name.as_str(), "Send" | "Sync") {
            return Err(Diagnostic::new(
                "E0501",
                interface.span,
                format!(
                    "'{name}' is a compiler-derived marker trait and cannot be implemented manually"
                ),
            ));
        }
        if !args.is_empty() {
            return Err(Diagnostic::unsupported(
                interface.span,
                "parameterized trait implementations",
            ));
        }
        self.check_trait_overlap(&name, generics, ty, interface.span)?;
        let requirements = self.requirements(&name, interface.span)?;
        let impl_id = self.traits.impls.len();
        let owner = match ty {
            Ty::Adt(owner, _) => owner.clone(),
            _ => ty.to_string(),
        };
        let legacy_key = (name.clone(), owner.clone());
        let is_simple_nominal = matches!(ty, Ty::Adt(_, a) if a.len() == generics.iter().filter(|g| !g.name.kind.starts_with('\'')).count())
            || matches!(ty, Ty::Int(_))
            || matches!(ty, Ty::Adt(n, _) if n == "String");
        if is_simple_nominal && !self.traits.implementations.contains_key(&legacy_key) {
            self.traits
                .implementations
                .insert(legacy_key.clone(), interface.span);
            self.traits
                .requirements
                .insert(legacy_key.clone(), generics.to_vec());
        }
        let mut supplied = BTreeMap::new();
        for m in members {
            if m.public || supplied.insert(m.name.kind.clone(), m).is_some() {
                return Err(Diagnostic::new(
                    "E0501",
                    m.span,
                    "expected a unique trait member without pub",
                ));
            }
        }
        let mut params: Substitution = generics
            .iter()
            .filter(|g| !g.name.kind.starts_with('\''))
            .map(|g| (parameter_key(g), Ty::Param(parameter_key(g))))
            .collect();
        params.insert("Self".into(), ty.clone());
        // Populate associated types on impl type parameter bounds (e.g. `T.Item`)
        // before resolving the impl's own associated types and method signatures.
        let mut param_assoc: BTreeMap<String, BTreeMap<String, Ty>> = BTreeMap::new();
        for g in generics {
            if g.name.kind.starts_with('\'') {
                continue;
            }
            for bound in &g.bounds {
                let TypeKind::Path(bpath, bindings) = &bound.kind else {
                    continue;
                };
                let bname = self.canonical(&dotted(bpath), bound.span);
                if matches!(
                    bname.as_str(),
                    "Fn" | "FnMut" | "FnOnce" | "Copy" | "Display" | "Send" | "Sync"
                ) {
                    continue;
                }
                let breqs = self.requirements(&bname, bound.span)?;
                let mut equalities = Substitution::new();
                for arg in bindings {
                    let TypeKind::Binding(field, eq_ty) = &arg.kind else {
                        return Err(Diagnostic::unsupported(
                            arg.span,
                            "positional trait arguments",
                        ));
                    };
                    if equalities
                        .insert(field.kind.clone(), self.value_with(eq_ty, &params)?)
                        .is_some()
                    {
                        return Err(Diagnostic::new(
                            "E0501",
                            arg.span,
                            "duplicate associated type constraint",
                        ));
                    }
                }
                for req in &breqs {
                    if !matches!(req.kind, ItemKind::Associated(_)) {
                        continue;
                    }
                    let field = &req.name.kind;
                    let resolved = equalities
                        .remove(field)
                        .unwrap_or_else(|| Ty::Param(format!("{}.{}", g.name.kind, field)));
                    param_assoc
                        .entry(g.name.kind.clone())
                        .or_default()
                        .entry(field.clone())
                        .or_insert_with(|| resolved.clone());
                    params
                        .entry(format!("{}.{}", g.name.kind, field))
                        .or_insert(resolved);
                }
                if let Some(field) = equalities.keys().next() {
                    return Err(Diagnostic::new(
                        "E0501",
                        bound.span,
                        format!("'{bname}' has no associated type '{field}'"),
                    ));
                }
            }
        }
        let mut assoc = Substitution::new();
        for r in &requirements {
            if !matches!(r.kind, ItemKind::Associated(_)) {
                continue;
            }
            let Some(Item {
                kind: ItemKind::Associated(Some(t)),
                ..
            }) = supplied.remove(&r.name.kind).or(Some(r))
            else {
                return Err(Diagnostic::new(
                    "E0501",
                    interface.span,
                    format!("missing associated type '{}'", r.name.kind),
                )
                .label(r.span, "required here"));
            };
            let actual = self.value_with(t, &params)?;
            params.insert(format!("Self.{}", r.name.kind), actual.clone());
            assoc.insert(r.name.kind.clone(), actual);
        }
        if is_simple_nominal && !self.traits.associated.contains_key(&legacy_key) {
            self.traits.associated.insert(legacy_key, assoc.clone());
        }
        let mut method_map = BTreeMap::new();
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
            if !r
                .params
                .iter()
                .map(|p| &p.name.kind)
                .eq(implementation.params.iter().map(|p| &p.name.kind))
                || implementation.params.iter().any(|p| {
                    generics.iter().any(|g| g.name.kind == p.name.kind)
                        || params.contains_key(&p.name.kind)
                })
                || f.rest
                || f.defaults.iter().any(Option::is_some)
                || f.async_
            {
                return Err(Diagnostic::new(
                    "E0501",
                    implementation.span,
                    "method parameters do not match the trait declaration",
                )
                .label(r.span, "required here"));
            }
            let mut params = params.clone();
            for (p, actual) in r.params.iter().zip(&implementation.params) {
                if self.method_bounds(p)? != self.method_bounds(actual)? {
                    return Err(Diagnostic::new(
                        "E0501",
                        actual.name.span,
                        "generic method bounds do not match the trait declaration",
                    )
                    .label(p.name.span, "required bounds declared here"));
                }
                params.insert(p.name.kind.clone(), Ty::Param(p.name.kind.clone()));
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
            let key = format!("__impl{impl_id}.{}", r.name.kind);
            let mut actual = implementation.clone();
            actual.public = self.items[&name].public;
            actual.params.splice(..0, generics.to_vec());
            if type_has_lifetime(target_ast) {
                rewrite_method_self(&mut actual, target_ast);
            }
            method_map.insert(r.name.kind.clone(), key.clone());
            self.install_method(&owner, &name, ty, &assoc, key, actual, is_simple_nominal)?;
        }
        if let Some(m) = supplied.values().next() {
            return Err(Diagnostic::new("E0501", m.span, "trait has no such member"));
        }
        self.traits.register(ImplDef {
            id: impl_id,
            trait_name: Some(name),
            params: generics.to_vec(),
            target: ty.clone(),
            associated: assoc,
            methods: method_map,
            span: interface.span,
        });
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn install_method(
        &mut self,
        owner: &str,
        name: &str,
        ty: &Ty,
        assoc: &Substitution,
        key: String,
        item: Item,
        register_legacy: bool,
    ) -> DResult<()> {
        if let Some(old) = self.items.get(&key) {
            return Err(Diagnostic::new("E0502", item.span, "conflicting methods")
                .label(old.span, "previous method"));
        }
        if register_legacy {
            self.traits
                .methods
                .entry((owner.into(), item.name.kind.clone()))
                .or_default()
                .entry(name.into())
                .or_insert_with(|| key.clone());
        }
        self.traits.method_types.insert(key.clone(), assoc.clone());
        self.methods.insert(key.clone(), ty.clone());
        self.items.insert(key, item);
        Ok(())
    }
    pub(crate) fn contracts(&mut self) -> DResult<()> {
        // add_bound installs abstract methods. Snapshot just the original
        // obligations, never a copy of every function body in the program.
        let obligations: Vec<_> = self
            .items
            .iter()
            .filter_map(|(key, item)| {
                let interface = matches!(item.kind, ItemKind::Trait(_));
                if interface && !self.prevalidated
                    || matches!(item.kind, ItemKind::Function(_))
                        && !self.functions.contains_key(key)
                        && item.params.iter().any(|g| !g.bounds.is_empty())
                {
                    Some((key.clone(), interface, item.span, item.params.clone()))
                } else {
                    None
                }
            })
            .collect();
        for (key, interface, span, generics) in obligations {
            if interface {
                self.add_bound(
                    &format!("__trait_{key}"),
                    &key,
                    span,
                    true,
                    Substitution::new(),
                )?;
            } else {
                let params: Substitution = generics
                    .iter()
                    .filter(|g| !g.name.kind.starts_with('\''))
                    .map(|g| {
                        (
                            parameter_key(g),
                            Ty::Param(format!("{key}::{}", parameter_key(g))),
                        )
                    })
                    .collect();
                for param in generics {
                    if param.name.kind.starts_with('\'') {
                        continue;
                    }
                    let id = format!("{key}::{}", parameter_key(&param));
                    for bound in param.bounds {
                        if let TypeKind::Lifetime(life) = &bound.kind {
                            if life != "'static" {
                                return Err(Diagnostic::unsupported(
                                    bound.span,
                                    format!("lifetime bound '{life}'; only 'static is supported"),
                                ));
                            }
                            self.traits
                                .bounds
                                .entry(id.clone())
                                .or_default()
                                .insert("'static".into());
                            continue;
                        }
                        let TypeKind::Path(path, args) = bound.kind else {
                            unreachable!()
                        };
                        let name = self.canonical(&dotted(&path), bound.span);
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
                                .insert(id.clone(), (name, Ty::Fn(inputs, Box::new(output))))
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
        if matches!(name, "Copy" | "Display" | "Send" | "Sync") {
            if !equalities.is_empty() {
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    format!("'{name}' does not accept associated type constraints"),
                ));
            }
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
                self.traits
                    .projection_by_trait
                    .entry((param.into(), name.into()))
                    .or_default()
                    .insert(field.clone(), t.clone());
                self.traits
                    .projections
                    .entry(param.into())
                    .or_default()
                    .entry(field.clone())
                    .or_insert_with(|| t.clone());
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
            // Synthesized abstract methods do not occur in the item snapshot
            // used by contracts(). Keep their obligations at generic call sites.
            for generic in &m.params {
                let bounds = self.method_bounds(generic)?;
                if !bounds.is_empty() {
                    self.traits
                        .bounds
                        .insert(format!("{key}::{}", generic.name.kind), bounds);
                }
            }
            self.install_method(param, name, &Ty::Param(param.into()), &assoc, key, m, true)?;
        }
        Ok(())
    }
    fn substitute_with_assoc(
        &self,
        ty: &Ty,
        imp: &ImplDef,
        subs: &Substitution,
        depth: usize,
    ) -> Option<Ty> {
        if depth == 0 {
            return None;
        }
        match ty {
            Ty::Param(s) => {
                if let Some(actual) = subs.get(s) {
                    return Some(actual.clone());
                }
                if let Some((pname, field)) = s.split_once('.') {
                    let g = imp.params.iter().find(|g| g.name.kind == pname)?;
                    let actual = subs.get(pname)?;
                    for bound in &g.bounds {
                        let TypeKind::Path(bpath, _) = &bound.kind else {
                            continue;
                        };
                        let bname = self.canonical(&dotted(bpath), bound.span);
                        if let Some(res) = self.projection_inner(actual, &bname, field, depth - 1) {
                            return Some(res);
                        }
                    }
                    return None;
                }
                Some(ty.clone())
            }
            _ => {
                let mut ok = true;
                let mapped = ty.map(|c| {
                    if let Some(m) = self.substitute_with_assoc(c, imp, subs, depth - 1) {
                        m
                    } else {
                        ok = false;
                        c.clone()
                    }
                });
                ok.then_some(mapped)
            }
        }
    }
    pub(crate) fn check_impl_bounds(
        &self,
        imp: &ImplDef,
        subs: &Substitution,
        depth: usize,
    ) -> bool {
        if depth == 0 {
            return false;
        }
        for g in &imp.params {
            if g.name.kind.starts_with('\'') {
                continue;
            }
            let Some(actual) = subs.get(&parameter_key(g)) else {
                return false;
            };
            for bound in &g.bounds {
                if let TypeKind::Lifetime(life) = &bound.kind {
                    if life != "'static" || !self.is_static_ty(actual) {
                        return false;
                    }
                    continue;
                }
                let TypeKind::Path(path, bindings) = &bound.kind else {
                    return false;
                };
                let trait_name = self.canonical(&dotted(path), bound.span);
                if matches!(trait_name.as_str(), "Fn" | "FnMut" | "FnOnce") {
                    if !self.satisfies_inner(actual, &trait_name, depth - 1) {
                        return false;
                    }
                    continue;
                }
                if !self.satisfies_inner(actual, &trait_name, depth - 1) {
                    return false;
                }
                for binding in bindings {
                    let TypeKind::Binding(field, required) = &binding.kind else {
                        return false;
                    };
                    let Ok(raw_expected) = self.value_with(required, subs) else {
                        return false;
                    };
                    let Some(expected) =
                        self.substitute_with_assoc(&raw_expected, imp, subs, depth - 1)
                    else {
                        return false;
                    };
                    if self
                        .projection_inner(actual, &trait_name, &field.kind, depth - 1)
                        .as_ref()
                        != Some(&expected)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
    fn first_failed_bound(
        &self,
        imp: &ImplDef,
        subs: &Substitution,
        depth: usize,
    ) -> Option<String> {
        if depth == 0 {
            return None;
        }
        for g in &imp.params {
            if g.name.kind.starts_with('\'') {
                continue;
            }
            let actual = subs.get(&parameter_key(g))?;
            for bound in &g.bounds {
                if let TypeKind::Lifetime(life) = &bound.kind {
                    if life != "'static" {
                        return Some(format!("unsupported lifetime bound '{life}'"));
                    }
                    if !self.is_static_ty(actual) {
                        return Some(format!("'{actual}' does not satisfy the 'static bound"));
                    }
                    continue;
                }
                let TypeKind::Path(path, bindings) = &bound.kind else {
                    return Some(format!("'{actual}' does not satisfy a bound"));
                };
                let trait_name = self.canonical(&dotted(path), bound.span);
                let display_trait = self.user_method_name(&trait_name);
                if !self.satisfies_inner(actual, &trait_name, depth - 1) {
                    return Some(format!("'{actual}' does not implement '{display_trait}'"));
                }
                for binding in bindings {
                    let TypeKind::Binding(field, required) = &binding.kind else {
                        return Some(format!("associated type requirement on '{actual}' failed"));
                    };
                    let Ok(raw_expected) = self.value_with(required, subs) else {
                        return Some(format!(
                            "associated type '{}' could not be resolved",
                            field.kind
                        ));
                    };
                    let Some(expected) =
                        self.substitute_with_assoc(&raw_expected, imp, subs, depth - 1)
                    else {
                        return Some(format!(
                            "associated type '{}' could not be resolved",
                            field.kind
                        ));
                    };
                    if self
                        .projection_inner(actual, &trait_name, &field.kind, depth - 1)
                        .as_ref()
                        != Some(&expected)
                    {
                        return Some(format!(
                            "expected '{actual}.{display_trait}.{}' to be '{expected}'",
                            field.kind
                        ));
                    }
                }
            }
        }
        None
    }
    fn find_impl_inner(
        &self,
        ty: &Ty,
        trait_name: &str,
        depth: usize,
    ) -> Option<(&ImplDef, Substitution)> {
        let _phase = tep_frontend::profile::scope("trait_lookup");
        if depth == 0 {
            return None;
        }
        for imp in self.traits.implementations(trait_name) {
            let Some(subs) = match_impl_target(&imp.target, ty, &imp.params) else {
                continue;
            };
            if self.check_impl_bounds(imp, &subs, depth - 1) {
                return Some((imp, subs));
            }
        }
        None
    }
    pub(crate) fn resolve_method_for_ty(
        &self,
        ty: &Ty,
        method: &str,
        explicit: Option<&str>,
        span: Span,
    ) -> DResult<Option<String>> {
        let _phase = tep_frontend::profile::scope("method_lookup");
        if let Ty::Param(p) = ty {
            if let Some(tr) = explicit {
                if let Some(k) = self
                    .traits
                    .methods
                    .get(&(p.clone(), method.into()))
                    .and_then(|m| m.get(tr))
                {
                    return Ok(Some(k.clone()));
                }
                if let Some((imp, _)) = self.find_impl_inner(ty, tr, 32)
                    && let Some(k) = imp.methods.get(method)
                {
                    return Ok(Some(k.clone()));
                }
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    format!("'{ty}' does not implement '{tr}.{method}'"),
                ));
            }
            let mut candidates: Vec<(String, String, Span)> = vec![];
            if let Some(map) = self.traits.methods.get(&(p.clone(), method.into())) {
                for (tr, k) in map {
                    candidates.push((tr.clone(), k.clone(), self.items[k].span));
                }
            }
            for imp in self.traits.candidates(method) {
                let Some(tr) = &imp.trait_name else {
                    continue;
                };
                if candidates.iter().any(|(existing, _, _)| existing == tr) {
                    continue;
                }
                let Some(k) = imp.methods.get(method) else {
                    continue;
                };
                if let Some(subs) = match_impl_target(&imp.target, ty, &imp.params)
                    && self.check_impl_bounds(imp, &subs, 31)
                {
                    candidates.push((tr.clone(), k.clone(), imp.span));
                }
            }
            if candidates.len() > 1 {
                let mut error = Diagnostic::new(
                    "E0503",
                    span,
                    format!("more than one trait supplies '{method}'"),
                )
                .help("select a trait explicitly with Trait.method(receiver, ...)");
                for (tr, _, site) in candidates {
                    error = error.label(site, format!("candidate from {tr}"));
                }
                return Err(error);
            }
            return Ok(candidates.into_iter().next().map(|(_, k, _)| k));
        }
        if let Some(tr) = explicit {
            if let Some((imp, _)) = self.find_impl_inner(ty, tr, 32)
                && let Some(k) = imp.methods.get(method)
            {
                return Ok(Some(k.clone()));
            }
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("'{ty}' does not implement '{tr}.{method}'"),
            ));
        }
        // Inherent impls take precedence over trait impls when unambiguous.
        let mut inherent: Vec<(&ImplDef, String)> = vec![];
        let mut failed_bound: Option<(&ImplDef, Option<String>)> = None;
        for imp in self.traits.candidates(method) {
            if imp.trait_name.is_some() {
                continue;
            }
            let Some(k) = imp.methods.get(method) else {
                continue;
            };
            if let Some(subs) = match_impl_target(&imp.target, ty, &imp.params) {
                if self.check_impl_bounds(imp, &subs, 31) {
                    inherent.push((imp, k.clone()));
                } else if failed_bound.is_none() {
                    let missing = self.first_failed_bound(imp, &subs, 31);
                    failed_bound = Some((imp, missing));
                }
            }
        }
        if inherent.len() > 1 {
            let mut error = Diagnostic::new(
                "E0503",
                span,
                format!("ambiguous inherent method '{method}' for '{ty}'"),
            );
            for (imp, k) in inherent {
                let site = self.items.get(&k).map(|it| it.span).unwrap_or(imp.span);
                error = error.label(site, format!("candidate on {}", imp.target));
            }
            return Err(error);
        }
        if let Some((_, k)) = inherent.into_iter().next() {
            return Ok(Some(k));
        }
        let mut trait_hits: Vec<(&str, String, Span)> = vec![];
        for imp in self.traits.candidates(method) {
            let Some(tr) = imp.trait_name.as_deref() else {
                continue;
            };
            let Some(k) = imp.methods.get(method) else {
                continue;
            };
            if let Some(subs) = match_impl_target(&imp.target, ty, &imp.params) {
                if self.check_impl_bounds(imp, &subs, 31) {
                    trait_hits.push((tr, k.clone(), imp.span));
                } else if failed_bound.is_none() {
                    let missing = self.first_failed_bound(imp, &subs, 31);
                    failed_bound = Some((imp, missing));
                }
            }
        }
        if trait_hits.len() > 1 {
            let mut error = Diagnostic::new(
                "E0503",
                span,
                format!("more than one trait supplies '{method}'"),
            )
            .help("select a trait explicitly with Trait.method(receiver, ...)");
            for (tr, _, site) in trait_hits {
                error = error.label(site, format!("candidate from {tr}"));
            }
            return Err(error);
        }
        if let Some((_, k, _)) = trait_hits.into_iter().next() {
            return Ok(Some(k));
        }
        if let Some((imp, missing)) = failed_bound {
            let detail = missing.map(|m| format!(": {m}")).unwrap_or_default();
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("'{ty}' does not satisfy bounds required for '{method}'{detail}"),
            )
            .label(imp.span, "bounds declared here"));
        }
        Ok(None)
    }
    fn projection_inner(&self, t: &Ty, name: &str, field: &str, depth: usize) -> Option<Ty> {
        if depth == 0 {
            return None;
        }
        if let Ty::Param(p) = t
            && let Some(ty) = self
                .traits
                .projection_by_trait
                .get(&(p.clone(), name.to_owned()))
                .and_then(|m| m.get(field))
        {
            return Some(ty.clone());
        }
        let (imp, subs) = self.find_impl_inner(t, name, depth)?;
        let raw = imp.associated.get(field)?;
        self.substitute_with_assoc(raw, imp, &subs, depth - 1)
    }
    pub fn projection(&self, t: &Ty, name: &str, field: &str) -> Option<Ty> {
        self.projection_inner(t, name, field, 32)
    }
    fn satisfies_inner(&self, t: &Ty, name: &str, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        if matches!(name, "Fn" | "FnMut" | "FnOnce") {
            return match t {
                Ty::Closure(env) => callable_satisfies(env.capability(), name),
                Ty::Fn(..) => true,
                Ty::Param(p) => self
                    .traits
                    .callables
                    .get(p)
                    .is_some_and(|(found, _)| callable_satisfies(found, name)),
                _ => false,
            };
        }
        if let Ty::Param(p) = t {
            if self
                .traits
                .bounds
                .get(p)
                .is_some_and(|set| set.contains(name))
            {
                return true;
            }
            if matches!(name, "Copy" | "Send" | "Sync" | "'static") {
                return false;
            }
        }
        if name == "Copy" {
            return self.copy(t);
        }
        if name == "Send" {
            return self.is_send(t);
        }
        if name == "Sync" {
            return self.is_sync(t);
        }
        if name == "'static" {
            return self.is_static_ty(t);
        }
        if name == "Display" {
            if let Ty::Ref(_, inner) = t {
                return **inner == Ty::Str || self.satisfies_inner(inner, name, depth - 1);
            }
            if t.displayable() {
                return true;
            }
        }
        self.find_impl_inner(t, name, depth - 1).is_some()
    }
    pub fn satisfies(&self, t: &Ty, name: &str) -> bool {
        self.satisfies_inner(t, name, 32)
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

fn object_value_arg(ty: &Type) -> bool {
    match &ty.kind {
        TypeKind::Ref(_, _, inner) => match &inner.kind {
            TypeKind::Path(p, args) if p.len() == 1 && p[0].kind == "str" && args.is_empty() => {
                true
            }
            TypeKind::Array(elem, None) => object_value(elem),
            _ => object_value(inner),
        },
        _ => object_value(ty),
    }
}

fn type_has_lifetime(ty: &Type) -> bool {
    match &ty.kind {
        TypeKind::Lifetime(_) => true,
        TypeKind::Ref(l, _, inner) => l.is_some() || type_has_lifetime(inner),
        TypeKind::Raw(_, inner) | TypeKind::Array(inner, _) => type_has_lifetime(inner),
        TypeKind::Tuple(ts) | TypeKind::Path(_, ts) => ts.iter().any(type_has_lifetime),
        TypeKind::Binding(_, inner) => type_has_lifetime(inner),
        TypeKind::Function(args, out) => {
            args.iter().any(type_has_lifetime) || type_has_lifetime(out)
        }
        _ => false,
    }
}

fn subst_self_ast(ty: &Type, target: &Type) -> Type {
    let kind = match &ty.kind {
        TypeKind::Path(p, args) if p.len() == 1 && p[0].kind == "Self" && args.is_empty() => {
            target.kind.clone()
        }
        TypeKind::Path(p, args) => TypeKind::Path(
            p.clone(),
            args.iter().map(|a| subst_self_ast(a, target)).collect(),
        ),
        TypeKind::Ref(l, m, inner) => {
            TypeKind::Ref(l.clone(), *m, Box::new(subst_self_ast(inner, target)))
        }
        TypeKind::Raw(m, inner) => TypeKind::Raw(*m, Box::new(subst_self_ast(inner, target))),
        TypeKind::Array(inner, n) => {
            TypeKind::Array(Box::new(subst_self_ast(inner, target)), n.clone())
        }
        TypeKind::Tuple(ts) => {
            TypeKind::Tuple(ts.iter().map(|t| subst_self_ast(t, target)).collect())
        }
        TypeKind::Binding(n, inner) => {
            TypeKind::Binding(n.clone(), Box::new(subst_self_ast(inner, target)))
        }
        TypeKind::Function(args, out) => TypeKind::Function(
            args.iter().map(|a| subst_self_ast(a, target)).collect(),
            Box::new(subst_self_ast(out, target)),
        ),
        other => other.clone(),
    };
    Type::new(kind, ty.span)
}

fn rewrite_method_self(item: &mut Item, target_ast: &Type) {
    if let ItemKind::Function(f) = &mut item.kind {
        for (_, t) in &mut f.args {
            *t = subst_self_ast(t, target_ast);
        }
        f.output = subst_self_ast(&f.output, target_ast);
    }
}
