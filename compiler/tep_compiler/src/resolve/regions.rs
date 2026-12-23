use super::*;
use std::collections::BTreeSet;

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
    // A key names a stored reference. An empty key covers an entire value
    // when all its references share one lifetime.
    pub(crate) fn regions(
        &self,
        item: &Item,
        f: &Function,
        args: &[Ty],
        result: &Ty,
    ) -> DResult<(Vec<Regions>, Regions)> {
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
                if lives.len() > 1 {
                    if let (TypeKind::Path(_, actual), Ty::Adt(name, _)) = (&t.kind, ty)
                        && let Some(def) = self.items.get(name)
                        && let ItemKind::Struct(fields) = &def.kind
                        && actual.len() == def.params.len()
                        && actual
                            .iter()
                            .all(|a| matches!(a.kind, TypeKind::Lifetime(_)))
                    {
                        let mut paths = Regions::new();
                        for (i, field) in fields.iter().enumerate() {
                            if !self.has_ref(&self.fields(ty)[i]) {
                                continue;
                            }
                            let TypeKind::Ref(Some(l), _, _) = &field.ty.kind else {
                                return Err(Diagnostic::unsupported(
                                    t.span,
                                    "nested mixed lifetime fields",
                                ));
                            };
                            let life = if l == "'static" {
                                l.clone()
                            } else {
                                let index = def
                                    .params
                                    .iter()
                                    .position(|p| p.name.kind == *l)
                                    .ok_or_else(|| {
                                        Diagnostic::new(
                                            "E0411",
                                            field.ty.span,
                                            "undeclared field lifetime",
                                        )
                                    })?;
                                lives[index].clone().unwrap()
                            };
                            paths.insert(vec![i], life);
                        }
                        return Ok(paths);
                    }
                    return Err(Diagnostic::unsupported(
                        t.span,
                        "multiple lifetimes outside direct record fields",
                    ));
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
        let mut inputs = vec![];
        let mut receiver = None;
        for (i, ((name, t), ty)) in f.args.iter().zip(args).enumerate() {
            let life = region(t, ty, Some(format!("'input{i}")), false)?;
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
            if let Ty::Closure(env) = actual {
                for (i, t) in env.fields.iter().enumerate() {
                    if world.has_ref(t) {
                        regions.insert(vec![i], format!("'environment{i}"));
                    }
                }
                return Ok(());
            }
            let mut todo = vec![(formal.clone(), vec![])];
            let mut budget = 8192;
            while let Some((t, path)) = todo.pop() {
                if budget == 0 || path.len() > 64 {
                    return Err(Diagnostic::unsupported(span, "large generic region map"));
                }
                budget -= 1;
                if !world.has_ref(&t.substitute(subs)) {
                    continue;
                }
                match &t {
                    Ty::Param(key) => {
                        if regions
                            .keys()
                            .any(|k| path.starts_with(k) || k.starts_with(&path))
                        {
                            return Err(Diagnostic::unsupported(
                                span,
                                "overlapping explicit and inferred regions",
                            ));
                        }
                        regions.insert(path, format!("#{key}"));
                    }
                    Ty::Ref(..) => {}
                    Ty::Adt(_, _) if world.def(&t).is_some_and(|(d, _)| d.is_enum()) => {
                        let def = world.def(&t).unwrap().0;
                        for i in 0..def.variants.len() {
                            let mut p = path.clone();
                            p.push(i);
                            todo.push((Ty::tuple(world.payload(&t, i)), p));
                        }
                    }
                    Ty::Adt(_, _) if t.is_adt("Box") => {
                        return Err(Diagnostic::unsupported(
                            span,
                            "inferred lifetimes inside Box",
                        ));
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
