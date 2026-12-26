//! Monomorphize reachable calls, function pointers and destructor edges.
//! Rechecking concrete bodies resolves static methods and specialized drop paths.
use super::*;
use std::collections::{BTreeSet, VecDeque};

type Trail = Vec<(Span, String)>;

#[derive(Default)]
struct Work {
    queue: VecDeque<(String, Trail)>,
    instances: BTreeMap<(String, Substitution), String>,
    seen: BTreeSet<Ty>,
}

pub(super) fn expand(world: &mut World, bodies: &mut BTreeMap<String, Body>) -> DResult<()> {
    let _phase = tep_frontend::profile::scope("specialization");
    let mut work = Work::default();
    let generic_drop = world
        .defs
        .values()
        .any(|d| d.destructor.is_some() && !d.params.is_empty());
    work.queue.extend(
        bodies
            .iter()
            .filter(|(_, body)| generic_drop || !body.instances.is_empty())
            .map(|(k, _)| (k.clone(), vec![])),
    );
    while let Some((caller, chain)) = work.queue.pop_front() {
        let mut body = bodies.remove(&caller).unwrap();
        for block in &mut body.blocks {
            for inst in &mut block.stmts {
                let Op::Set(dst, Rvalue::Call(name, _) | Rvalue::Function(name)) = &mut inst.kind
                else {
                    continue;
                };
                let Some(subs) = body.instances.get(&dst.base) else {
                    continue;
                };
                *name = work.instance(world, bodies, name, subs, inst.span, &chain)?;
                if let Ty::Future(info) = &mut body.locals[dst.base].ty {
                    info.symbol = name.clone();
                }
            }
        }
        if generic_drop {
            for local in &body.locals {
                work.destructors(world, bodies, &local.ty, local.span, &chain)?;
            }
        }
        bodies.insert(caller, body);
    }
    Ok(())
}

impl Work {
    fn destructors(
        &mut self,
        world: &mut World,
        bodies: &mut BTreeMap<String, Body>,
        ty: &Ty,
        span: Span,
        chain: &Trail,
    ) -> DResult<()> {
        if matches!(ty, Ty::Raw(..) | Ty::Fn(..)) {
            return Ok(());
        }
        ty.check_complexity(span)?;
        if !self.seen.insert(ty.clone()) {
            return Ok(());
        }
        if let Some((def, params)) = world.def(ty) {
            let fields = def
                .fields
                .iter()
                .map(|f| &f.ty)
                .chain(def.variants.iter().flat_map(|v| &v.fields))
                .map(|t| t.substitute(&params))
                .collect::<Vec<_>>();
            if let Some(name) = def.destructor.clone()
                && !def.params.is_empty()
            {
                let Ty::Adt(_, args) = ty else { unreachable!() };
                if args.iter().any(|t| world.has_ref(t)) {
                    return Err(Diagnostic::unsupported(
                        span,
                        "borrowed type arguments in generic destructors",
                    ));
                }
                let subs = world.items[&name]
                    .params
                    .iter()
                    .zip(args)
                    .map(|(g, t)| {
                        (
                            format!("{name}::{}", crate::data::parameter_key(g)),
                            t.clone(),
                        )
                    })
                    .collect();
                let symbol = self.instance(world, bodies, &name, &subs, span, chain)?;
                world.traits.drop_instances.insert(ty.clone(), symbol);
            }
            for field in fields {
                self.destructors(world, bodies, &field, span, chain)?;
            }
        }
        for t in ty.children() {
            self.destructors(world, bodies, t, span, chain)?;
        }
        Ok(())
    }

    fn instance(
        &mut self,
        world: &mut World,
        bodies: &mut BTreeMap<String, Body>,
        name: &str,
        subs: &Substitution,
        span: Span,
        chain: &Trail,
    ) -> DResult<String> {
        for ty in subs.values() {
            ty.check_complexity(span)?;
        }
        let key = (name.to_owned(), subs.clone());
        if let Some(symbol) = self.instances.get(&key) {
            tep_frontend::profile::count("instance_hit", 1);
            return Ok(symbol.clone());
        }
        tep_frontend::profile::count("instance_miss", 1);
        let item = &world.items[name];
        let mut trail = chain.clone();
        trail.push((span, item.name.kind.clone()));
        let explain = |mut e: Diagnostic| {
            for (site, name) in trail.iter().rev() {
                let note = format!("while specializing '{name}'");
                if !e.labels.contains(&(*site, note.clone())) {
                    e = e.label(*site, note);
                }
            }
            e
        };
        if chain.len() >= 32 || self.instances.len() >= 4096 {
            return Err(explain(Diagnostic::new(
                "E0501",span,format!("specialization limit reached in '{}'",item.name.kind),
            ).help("check whether recursive calls keep adding another container to a type argument")));
        }
        let symbol = format!("__instance{}_{}", self.instances.len(), name);
        let sig = world.functions[name].instantiate(world, subs, span)?;
        // Record provenance here instead of matching a generated symbol in
        // the backend. No custom comparison, drop glue or stability payload.
        if matches!(name, "Vec.sort" | "Vec.sort_unstable" | "Vec.dedup")
            && world.builtin_methods.contains(name)
            && let [Ty::Ref(true, vec)] = sig.args.as_slice()
            && vec.is_adt("Vec")
            && let Some(Ty::Int(int)) = vec.sequence_item()
            && int.bits <= 64
        {
            let operation = if name == "Vec.dedup" { "dedup" } else { "sort" };
            world
                .integer_vectors
                .insert(symbol.clone(), (operation, *int));
        }
        world.functions.insert(symbol.clone(), sig);
        world.items.insert(symbol.clone(), item.clone());
        let ItemKind::Function(f) = &world.items[name].kind else {
            unreachable!()
        };
        let checker = Checker::new(world, &symbol, &world.functions[&symbol]);
        let stmts = f.body.as_ref().ok_or_else(|| {
            Diagnostic::new("E0501", span, "cannot specialize an abstract method")
        })?;
        let Checked {
            body: concrete,
            lifted,
            ..
        } = checker.function(f, stmts).map_err(explain)?;
        for (sig, child) in lifted {
            self.queue.push_back((child.name.clone(), trail.clone()));
            world.functions.insert(child.name.clone(), sig);
            bodies.insert(child.name.clone(), child);
        }
        self.instances.insert(key, symbol.clone());
        bodies.insert(symbol.clone(), concrete);
        self.queue.push_back((symbol.clone(), trail));
        Ok(symbol)
    }
}
