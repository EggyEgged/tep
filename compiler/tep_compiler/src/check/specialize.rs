//! Monomorphize reachable calls. Only instances of checked templates are enqueued.
//! Rechecking concrete bodies resolves static methods and specializes drop paths.
use super::*;
use std::collections::VecDeque;

pub(super) fn expand(world: &mut World, bodies: &mut BTreeMap<String, Body>) -> DResult<()> {
    let mut work: VecDeque<_> = bodies
        .keys()
        .map(|k| (k.clone(), Vec::<(Span, String)>::new()))
        .collect();
    let mut instances = BTreeMap::new();
    while let Some((caller, chain)) = work.pop_front() {
        let mut body = bodies.remove(&caller).unwrap();
        for block in &mut body.blocks {
            for inst in &mut block.stmts {
                let Op::Set(dst, Rvalue::Call(name, _)) = &mut inst.kind else {
                    continue;
                };
                let Some(subs) = body.instances.get(&dst.base) else {
                    continue;
                };
                for ty in subs.values() {
                    ty.check_complexity(inst.span)?;
                }
                let key = (name.clone(), subs.clone());
                if let Some(symbol) = instances.get(&key) {
                    name.clone_from(symbol);
                    if let Ty::Future(info) = &mut body.locals[dst.base].ty {
                        info.symbol = symbol.clone();
                    }
                    continue;
                }
                let item = world.items[name].clone();
                let mut trail = chain.clone();
                trail.push((inst.span, item.name.kind.clone()));
                let explain = |mut e: Diagnostic| {
                    for (site, name) in trail.iter().rev() {
                        let note = format!("while specializing '{name}'");
                        if !e.labels.contains(&(*site, note.clone())) {
                            e = e.label(*site, note)
                        }
                    }
                    e
                };
                if chain.len() >= 32 || instances.len() >= 4096 {
                    return Err(explain(Diagnostic::new(
                        "E0501",inst.span,format!("specialization limit reached in '{}'", item.name.kind),
                    ).help("check whether recursive calls keep adding another container to a type argument")));
                }
                let symbol = format!("__instance{}_{}", instances.len(), name);
                let sig = world.functions[name].instantiate(world, subs, inst.span)?;
                world.functions.insert(symbol.clone(), sig);
                world.items.insert(symbol.clone(), item.clone());
                let ItemKind::Function(f) = &item.kind else {
                    unreachable!()
                };
                let checker = Checker::new(world, &symbol, &world.functions[&symbol]);
                let Checked {
                    body: concrete,
                    lifted,
                    ..
                } = checker
                    .function(f, f.body.as_ref().unwrap())
                    .map_err(explain)?;
                for (sig, child) in lifted {
                    work.push_back((child.name.clone(), trail.clone()));
                    world.functions.insert(child.name.clone(), sig);
                    bodies.insert(child.name.clone(), child);
                }
                instances.insert(key, symbol.clone());
                bodies.insert(symbol.clone(), concrete);
                work.push_back((symbol.clone(), trail));
                *name = symbol;
                if let Ty::Future(info) = &mut body.locals[dst.base].ty {
                    info.symbol = name.clone();
                }
            }
        }
        bodies.insert(caller, body);
    }
    Ok(())
}
