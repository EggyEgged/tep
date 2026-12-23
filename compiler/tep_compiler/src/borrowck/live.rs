//! Backward may-liveness. Each local retains a witness span for a future use.
use super::*;
pub(crate) type Live = BTreeMap<Local, Span>;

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
            let mut uses = value.inputs();
            if p.path.is_empty() {
                live.remove(&p.base);
            } else {
                uses.extend(p.used())
            }
            uses
        }
        Op::End(id) => {
            live.remove(id);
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
        live.insert(id, stmt.span);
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
                for (&local, &span) in &entries[succ] {
                    live.entry(local).or_insert(span);
                }
            }
            if let Term::If(i, ..) | Term::Return(i) = block.term {
                live.insert(i, body.locals[i].span);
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
