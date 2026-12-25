use super::*;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Sentinel step in region/origin stored paths for dereferencing through a `Ty::Ref` or `Box`.
/// Distinct from `usize::MAX` (sequence element) and `usize::MAX - 1` / `usize::MAX - 2` (split halves).
pub(crate) const DEREF_STEP: usize = usize::MAX - 3;

#[derive(Clone)]
struct RegionScope {
    lt_env: BTreeMap<String, String>,
    ty_env: BTreeMap<String, (Type, Rc<RegionScope>)>,
}

fn collect(t: &Type, lives: &mut Vec<Option<String>>) {
    match &t.kind {
        TypeKind::Ref(l, _, inner) => {
            lives.push(l.clone());
            collect(inner, lives)
        }
        TypeKind::Lifetime(l) => lives.push(Some(l.clone())),
        TypeKind::Tuple(ts) | TypeKind::Path(_, ts) => {
            for t in ts {
                collect(t, lives);
            }
        }
        TypeKind::Array(t, _) => collect(t, lives),
        _ => {}
    }
}
impl World {
    /// Resolve each explicit (or elided) lifetime in the *declaring* type's scope.
    /// Payloads use `[variant, field]`, sequences use `[usize::MAX]`, and
    /// nested references / `Box` payloads use `[DEREF_STEP]`.
    #[allow(clippy::too_many_arguments)]
    fn named_regions(
        &self,
        t: &Type,
        ty: &Ty,
        scope: &Rc<RegionScope>,
        path: Vec<usize>,
        elision: Option<&str>,
        out: &mut Regions,
        budget: &mut usize,
    ) -> DResult<()> {
        if !self.has_ref(ty) {
            return Ok(());
        }
        if *budget == 0 || path.len() > 64 {
            return Err(Diagnostic::unsupported(t.span, "large named region map"));
        }
        *budget -= 1;
        let lookup = |l: &String| {
            if l == "'static" {
                Ok(l.clone())
            } else {
                scope.lt_env.get(l).cloned().ok_or_else(|| {
                    Diagnostic::new("E0411", t.span, format!("undeclared field lifetime {l}"))
                })
            }
        };
        let child = |i| {
            let mut next = path.clone();
            next.push(i);
            next
        };
        let unsupported = || {
            Diagnostic::unsupported(
                t.span,
                "mixed lifetimes require explicit, independently stored references",
            )
        };
        if let TypeKind::Path(p, args) = &t.kind
            && args.is_empty()
            && let Some((mapped_ty, mapped_scope)) = scope.ty_env.get(&dotted(p))
        {
            return self.named_regions(mapped_ty, ty, mapped_scope, path, elision, out, budget);
        }
        match (&t.kind, ty) {
            (TypeKind::Ref(life, _, inner_ast), Ty::Ref(_, inner_ty)) => {
                let resolved = match life {
                    Some(l) => lookup(l)?,
                    None => elision.map(str::to_owned).ok_or_else(|| {
                        Diagnostic::new(
                            "E0411",
                            t.span,
                            "the returned borrow has more than one possible source",
                        )
                        .help("use a named lifetime to connect the return type to its inputs")
                    })?,
                };
                out.insert(path.clone(), resolved);
                if self.has_ref(inner_ty) {
                    self.named_regions(
                        inner_ast,
                        inner_ty,
                        scope,
                        child(DEREF_STEP),
                        elision,
                        out,
                        budget,
                    )?;
                }
            }
            (TypeKind::Tuple(ts), Ty::Tuple(types)) => {
                for (i, (field, ft)) in ts.iter().zip(types).enumerate() {
                    self.named_regions(field, ft, scope, child(i), elision, out, budget)?;
                }
            }
            (
                TypeKind::Array(inner_ast, _),
                Ty::Array(inner_ty, _) | Ty::BoundArray(inner_ty, _) | Ty::Slice(inner_ty),
            ) => {
                self.named_regions(
                    inner_ast,
                    inner_ty,
                    scope,
                    child(usize::MAX),
                    elision,
                    out,
                    budget,
                )?;
            }
            (TypeKind::Path(_, actual), Ty::Adt(name, actual_tys)) if name == "Box" => {
                if actual.len() != 1 || actual_tys.len() != 1 {
                    return Err(unsupported());
                }
                self.named_regions(
                    &actual[0],
                    &actual_tys[0],
                    scope,
                    child(DEREF_STEP),
                    elision,
                    out,
                    budget,
                )?;
            }
            (TypeKind::Path(_, actual), Ty::Adt(name, actual_tys))
                if name == "Vec" || name == "VecIntoIter" =>
            {
                if actual.len() != 1 || actual_tys.len() != 1 {
                    return Err(unsupported());
                }
                self.named_regions(
                    &actual[0],
                    &actual_tys[0],
                    scope,
                    child(usize::MAX),
                    elision,
                    out,
                    budget,
                )?;
            }
            (TypeKind::Path(_, actual), Ty::Adt(name, actual_tys)) if name == "SliceIterMut" => {
                let Some(TypeKind::Lifetime(life)) = actual.first().map(|a| &a.kind) else {
                    return Err(unsupported());
                };
                if actual.len() != 2 || actual_tys.len() != 1 {
                    return Err(unsupported());
                }
                out.insert(child(0), lookup(life)?);
                self.named_regions(
                    &actual[1],
                    &actual_tys[0],
                    scope,
                    child(usize::MAX),
                    elision,
                    out,
                    budget,
                )?;
            }
            (TypeKind::Path(raw_path, actual), Ty::Adt(name, _)) => {
                let canonical = self.canonical(&dotted(raw_path), t.span);
                let def_item = self
                    .items
                    .get(&canonical)
                    .or_else(|| self.items.get(name))
                    .ok_or_else(unsupported)?;
                let mut lt_actuals = vec![];
                let mut ty_actuals = vec![];
                for arg in actual {
                    if let TypeKind::Lifetime(l) = &arg.kind {
                        lt_actuals.push(l);
                    } else {
                        ty_actuals.push(arg);
                    }
                }
                let lt_params: Vec<_> = def_item
                    .params
                    .iter()
                    .filter(|p| p.name.kind.starts_with('\''))
                    .collect();
                let ty_params: Vec<_> = def_item
                    .params
                    .iter()
                    .filter(|p| !p.name.kind.starts_with('\''))
                    .collect();
                if lt_actuals.len() != lt_params.len() || ty_actuals.len() != ty_params.len() {
                    return Err(unsupported());
                }
                let mut local_lt = BTreeMap::new();
                for (param, l) in lt_params.iter().zip(lt_actuals) {
                    local_lt.insert(param.name.kind.clone(), lookup(l)?);
                }
                let mut local_ty = BTreeMap::new();
                for (param, arg) in ty_params.iter().zip(ty_actuals) {
                    local_ty.insert(param.name.kind.clone(), (arg.clone(), Rc::clone(scope)));
                }
                let child_scope = Rc::new(RegionScope {
                    lt_env: local_lt,
                    ty_env: local_ty,
                });
                match &def_item.kind {
                    ItemKind::Alias(aliased) => {
                        self.named_regions(aliased, ty, &child_scope, path, elision, out, budget)?;
                    }
                    ItemKind::Struct(fields) => {
                        for (i, (field, ft)) in fields.iter().zip(self.fields(ty)).enumerate() {
                            self.named_regions(
                                &field.ty,
                                &ft,
                                &child_scope,
                                child(i),
                                elision,
                                out,
                                budget,
                            )?;
                        }
                    }
                    ItemKind::Enum(variants) => {
                        for (v, variant) in variants.iter().enumerate() {
                            for (i, (field, ft)) in
                                variant.fields.iter().zip(self.payload(ty, v)).enumerate()
                            {
                                let mut p = child(v);
                                p.push(i);
                                self.named_regions(
                                    field,
                                    &ft,
                                    &child_scope,
                                    p,
                                    elision,
                                    out,
                                    budget,
                                )?;
                            }
                        }
                    }
                    _ => return Err(unsupported()),
                }
            }
            (TypeKind::Path(raw_path, actual), _) => {
                // Handle type aliases expanding to tuples, references, arrays, etc.
                let canonical = self.canonical(&dotted(raw_path), t.span);
                let Some(def_item) = self.items.get(&canonical) else {
                    return Err(unsupported());
                };
                let ItemKind::Alias(aliased) = &def_item.kind else {
                    return Err(unsupported());
                };
                let mut lt_actuals = vec![];
                let mut ty_actuals = vec![];
                for arg in actual {
                    if let TypeKind::Lifetime(l) = &arg.kind {
                        lt_actuals.push(l);
                    } else {
                        ty_actuals.push(arg);
                    }
                }
                let lt_params: Vec<_> = def_item
                    .params
                    .iter()
                    .filter(|p| p.name.kind.starts_with('\''))
                    .collect();
                let ty_params: Vec<_> = def_item
                    .params
                    .iter()
                    .filter(|p| !p.name.kind.starts_with('\''))
                    .collect();
                if lt_actuals.len() != lt_params.len() || ty_actuals.len() != ty_params.len() {
                    return Err(unsupported());
                }
                let mut local_lt = BTreeMap::new();
                for (param, l) in lt_params.iter().zip(lt_actuals) {
                    local_lt.insert(param.name.kind.clone(), lookup(l)?);
                }
                let mut local_ty = BTreeMap::new();
                for (param, arg) in ty_params.iter().zip(ty_actuals) {
                    local_ty.insert(param.name.kind.clone(), (arg.clone(), Rc::clone(scope)));
                }
                let child_scope = Rc::new(RegionScope {
                    lt_env: local_lt,
                    ty_env: local_ty,
                });
                self.named_regions(aliased, ty, &child_scope, path, elision, out, budget)?;
            }
            _ => return Err(unsupported()),
        }
        Ok(())
    }
    // A key names a stored reference. An empty key covers an entire value
    // when all its references share one lifetime.
    pub(crate) fn regions(
        &self,
        item: &Item,
        f: &Function,
        args: &[Ty],
        result: &Ty,
    ) -> DResult<(Vec<Regions>, Regions)> {
        let _phase = tep_frontend::profile::scope("signature_regions");
        let declared: BTreeSet<_> = item.params.iter().map(|p| p.name.kind.as_str()).collect();
        let region =
            |t: &Type, ty: &Ty, elision: Option<String>, output: bool| -> DResult<Regions> {
                if !self.has_ref(ty) {
                    return Ok(Regions::new());
                }
                let mut lives = vec![];
                collect(t, &mut lives);
                for l in lives.iter().flatten() {
                    if l != "'static" && !declared.contains(l.as_str()) {
                        return Err(Diagnostic::new(
                            "E0411",
                            t.span,
                            format!("undeclared lifetime {l}"),
                        ));
                    }
                }
                if lives.len() > 1
                    && lives.iter().all(Option::is_none)
                    && elision.is_some()
                    && matches!(t.kind, TypeKind::Path(_, _) | TypeKind::Tuple(_))
                    && output
                {
                    lives.truncate(1);
                }
                if lives.len() > 1
                    && lives[0].is_some()
                    && lives.iter().all(|l| l == &lives[0])
                    && !matches!(t.kind, TypeKind::Ref(..))
                {
                    lives.truncate(1);
                }
                if lives.len() > 1 {
                    let scope = Rc::new(RegionScope {
                        lt_env: declared
                            .iter()
                            .map(|l| (l.to_string(), l.to_string()))
                            .collect(),
                        ty_env: BTreeMap::new(),
                    });
                    let mut paths = Regions::new();
                    self.named_regions(
                        t,
                        ty,
                        &scope,
                        vec![],
                        elision.as_deref(),
                        &mut paths,
                        &mut 8192,
                    )?;
                    return Ok(paths);
                }
                let life = lives.pop().flatten().or(elision).ok_or_else(|| {
                    Diagnostic::new(
                        "E0411",
                        t.span,
                        "the returned borrow has more than one possible source",
                    )
                    .help("use a named lifetime to connect the return type to its inputs")
                })?;
                Ok(Regions::from([(vec![], life)]))
            };
        // A scoped handle has no user-spelled lifetime parameter. When a
        // helper returns one directly, tie it conservatively to every elided
        // input, including the scope. Explicit lifetimes keep their old rules.
        let scoped_helper = matches!(result, Ty::Adt(name, _) if
            crate::concurrency::builtin_concurrency_adt(self, name) == Some("ScopedJoinHandle"))
            && args.iter().any(|arg| {
                matches!(arg, Ty::Ref(false, t) if
                matches!(t.as_ref(), Ty::Adt(name, _) if
                    crate::concurrency::builtin_concurrency_adt(self, name) == Some("Scope")))
            })
            && f.args.iter().all(|(_, t)| {
                let mut lives = vec![];
                collect(t, &mut lives);
                lives.iter().all(Option::is_none)
            });
        let mut inputs = vec![];
        let mut receiver = None;
        for (i, ((name, t), ty)) in f.args.iter().zip(args).enumerate() {
            let implicit = if scoped_helper {
                "'#scoped".to_owned()
            } else {
                format!("'input{i}")
            };
            let life = region(t, ty, Some(implicit), false)?;
            if name.kind == "self" {
                receiver = life.get(&vec![]).cloned()
            }
            inputs.push(life);
        }
        let all: BTreeSet<_> = inputs.iter().flat_map(|m| m.values().cloned()).collect();
        let implied = receiver.or_else(|| match all.len() {
            0 => Some("'static".into()),
            1 => all.first().cloned(),
            _ => None,
        });
        Ok((inputs, region(&f.output, result, implied, true)?))
    }
}

impl Signature {
    /// An opaque shared-reference argument gets one region per template
    /// parameter. Follow parameter identity, not the substituted type (A and B
    /// may be the same reference type but have independent lifetimes).
    pub(crate) fn instantiate(
        &self,
        world: &World,
        subs: &Substitution,
        span: Span,
    ) -> DResult<Self> {
        let mut sig = self.clone();
        sig.output = self.output.substitute(subs);
        for t in sig.args.iter_mut().chain(sig.params.values_mut()) {
            *t = t.substitute(subs)
        }
        if !subs.values().any(|t| world.has_ref(t)) {
            return Ok(sig);
        }
        let map = |formal: &Ty, actual: &Ty, regions: &mut Regions| -> DResult<()> {
            if !world.has_ref(actual) {
                return Ok(());
            }
            let explicit_root = regions.contains_key(&vec![]);
            let mut inferred = BTreeSet::new();
            let mut todo = vec![(formal.clone(), vec![])];
            let mut budget = 8192;
            while let Some((t, path)) = todo.pop() {
                if budget == 0 || path.len() > 64 {
                    return Err(Diagnostic::unsupported(span, "large generic region map"));
                }
                budget -= 1;
                let concrete = t.substitute(subs);
                if !world.has_ref(&concrete) {
                    continue;
                }
                match &t {
                    Ty::Param(key) => {
                        let conflict = regions.keys().any(|k| {
                            if k.is_empty() && !path.is_empty() && explicit_root {
                                return false;
                            }
                            path.starts_with(k) || k.starts_with(&path)
                        });
                        if conflict
                            || inferred
                                .iter()
                                .any(|k: &Vec<usize>| path.starts_with(k) || k.starts_with(&path))
                        {
                            return Err(Diagnostic::unsupported(
                                span,
                                "overlapping explicit and inferred regions",
                            ));
                        }
                        if let Ty::Closure(env) = &concrete {
                            for (i, field) in env.fields.iter().enumerate() {
                                if world.has_ref(field) {
                                    let mut p = path.clone();
                                    p.push(i);
                                    inferred.insert(p.clone());
                                    regions.insert(p, format!("'environment_{key}_{i}"));
                                }
                            }
                        } else {
                            inferred.insert(path.clone());
                            regions.insert(path, format!("#{key}"));
                        }
                    }
                    Ty::Closure(env) => {
                        for (i, field) in env.fields.iter().enumerate() {
                            if world.has_ref(field) {
                                let mut p = path.clone();
                                p.push(i);
                                inferred.insert(p.clone());
                                regions.insert(p, format!("'environment{i}"));
                            }
                        }
                    }
                    Ty::Ref(_, inner) => {
                        let mut p = path;
                        p.push(DEREF_STEP);
                        todo.push((inner.as_ref().clone(), p));
                    }
                    Ty::Adt(_, _) if world.def(&t).is_some_and(|(d, _)| d.is_enum()) => {
                        let def = world.def(&t).unwrap().0;
                        for i in 0..def.variants.len() {
                            let mut p = path.clone();
                            p.push(i);
                            todo.push((Ty::tuple(world.payload(&t, i)), p));
                        }
                    }
                    Ty::Adt(_, args) if t.is_adt("Box") => {
                        let mut p = path;
                        p.push(DEREF_STEP);
                        todo.push((args[0].clone(), p));
                    }
                    Ty::Adt(_, args) if t.is_adt("VecIntoIter") => {
                        let mut p = path;
                        p.push(usize::MAX);
                        todo.push((args[0].clone(), p));
                    }
                    Ty::Adt(_, args) if t.is_adt("SliceIterMut") => {
                        if !args.is_empty() && world.has_ref(&args[0]) {
                            let mut p = path;
                            p.push(usize::MAX);
                            todo.push((args[0].clone(), p));
                        }
                    }
                    _ if t.sequence_item().is_some() => {
                        let mut p = path;
                        p.push(usize::MAX);
                        todo.push((t.sequence_item().unwrap().clone(), p));
                    }
                    _ => {
                        for (i, field) in world.fields(&t).into_iter().enumerate() {
                            let mut p = path.clone();
                            p.push(i);
                            todo.push((field, p))
                        }
                    }
                }
            }
            if regions.is_empty() {
                return Err(Diagnostic::new(
                    "E0411",
                    span,
                    "cannot infer a lifetime for this specialization",
                ));
            }
            Ok(())
        };
        for ((formal, actual), regions) in self.args.iter().zip(&sig.args).zip(&mut sig.inputs) {
            map(formal, actual, regions)?;
        }
        map(&self.output, &sig.output, &mut sig.result_life)?;
        Ok(sig)
    }
}
