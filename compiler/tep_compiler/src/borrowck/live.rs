//! Backward may-liveness. Each projected use retains a witness span for a future use.
use super::*;
pub(crate) type Live = BTreeMap<(Local, Vec<usize>), Span>;

fn before(world: &World, body: &Body, stmt: &Instruction, live: &mut Live) {
    let uses = match &stmt.kind {
        Op::Flag(..) => vec![],
        Op::Destroy(p, _)
            if world.observes_borrows(body.ty(p.base)) || p.path.contains(&Projection::Deref) =>
        {
            p.used()
        }
        Op::Destroy(..) => vec![],
        Op::Set(p, value) => {
            // Kill the destination before generating uses, including a
            // projected source from the same local.
            if p.path.is_empty() {
                live.retain(|(base, _), _| *base != p.base);
            }
            // Stop at the first pointer or index. Indirect accesses depend
            // on every origin in the referenced subobject.
            let mut uses = match value {
                Rvalue::Read(src)
                | Rvalue::Borrow(_, src)
                | Rvalue::Object(_, src, _)
                | Rvalue::View(src)
                | Rvalue::Len(src)
                | Rvalue::Tag(src) => {
                    let path = src
                        .path
                        .iter()
                        .map_while(|step| match step {
                            Projection::Field(i) | Projection::Variant(i) => Some(*i),
                            _ => None,
                        })
                        .collect();
                    live.insert((src.base, path), stmt.span);
                    src.used().into_iter().skip(1).collect()
                }
                _ => value.inputs(),
            };
            if !p.path.is_empty() {
                uses.extend(p.used())
            }
            uses
        }
        Op::End(id) => {
            live.retain(|(base, _), _| base != id);
            if world.observes_borrows(body.ty(*id)) {
                vec![*id]
            } else {
                vec![]
            }
        }
        Op::Reserve(p) | Op::Release(p) => p.used(),
        Op::Bounds(p, i) => {
            let mut ids = p.used();
            ids.push(*i);
            ids
        }
    };
    for id in uses {
        live.insert((id, vec![]), stmt.span);
    }
}
pub(crate) fn solve(world: &World, body: &Body) -> Vec<Vec<Live>> {
    let mut entries = vec![Live::new(); body.blocks.len()];
    let mut result = vec![Vec::new(); body.blocks.len()];
    loop {
        let mut changed = false;
        for (id, block) in body.blocks.iter().enumerate().rev() {
            let mut live = Live::new();
            for succ in block.term.successors() {
                for (local, &span) in &entries[succ] {
                    live.entry(local.clone()).or_insert(span);
                }
            }
            if let Term::If(i, ..) | Term::Return(i) = block.term {
                live.insert((i, vec![]), body.locals[i].span);
            }
            // Backward transfer depends only on the fixed block and its exit
            // liveness. Compare witness spans too, even though convergence
            // depends only on the keys. The first visit has no saved exit.
            if result[id].last() == Some(&live) {
                continue;
            }
            let mut points = vec![live.clone()];
            for stmt in block.stmts.iter().rev() {
                before(world, body, stmt, &mut live);
                points.push(live.clone());
            }
            if !entries[id].keys().eq(live.keys()) {
                changed = true;
            }
            entries[id] = live;
            points.reverse();
            result[id] = points;
        }
        if !changed {
            break;
        }
    }
    result
}
