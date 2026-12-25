//! Backward may-liveness. Each projected use retains a witness span for a future use.
use super::*;
type Key = (Local, Vec<usize>);
pub(super) type Live = BTreeMap<Key, Span>;

// Backward transfer records how to undo each change to a potential loan
// carrier. Forward visits restore the exact projected use and witness, not
// just a live bit. Space is linear in changes instead of points × live keys.
type Change = (usize, Key, Option<Span>);

#[derive(Default, Clone)]
pub(super) struct Block {
    entry: Live,
    undo: Vec<Change>,
}

impl Block {
    pub fn cursor(&self) -> Cursor<'_> {
        Cursor {
            current: self.entry.clone(),
            undo: &self.undo,
        }
    }
}

pub(super) struct Cursor<'a> {
    current: Live,
    undo: &'a [Change],
}
impl Cursor<'_> {
    pub fn at(&mut self, index: usize) -> &Live {
        while let Some(((step, key, previous), rest)) = self.undo.split_last()
            && *step < index
        {
            if let Some(span) = previous {
                self.current.insert(key.clone(), *span);
            } else {
                self.current.remove(key);
            }
            self.undo = rest;
        }
        &self.current
    }
}

struct Transfer<'a> {
    live: &'a mut Live,
    undo: &'a mut Vec<Change>,
    carriers: &'a [bool],
    index: usize,
}
impl Transfer<'_> {
    fn kill(&mut self, id: Local) {
        let range = (id, vec![])..(id + 1, vec![]);
        for (key, span) in self.live.extract_if(range, |_, _| true) {
            if self.carriers[id] {
                self.undo.push((self.index, key, Some(span)));
            }
        }
    }
    fn generate(&mut self, key: Key, span: Span) {
        if self.carriers[key.0] {
            let previous = self.live.insert(key.clone(), span);
            self.undo.push((self.index, key, previous));
        } else {
            self.live.insert(key, span);
        }
    }
}

fn before(world: &World, body: &Body, stmt: &Instruction, live: &mut Transfer) {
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
                live.kill(p.base);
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
                    live.generate((src.base, path), stmt.span);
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
            live.kill(*id);
            if live.carriers[*id] && world.observes_borrows(body.ty(*id)) {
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
        live.generate((id, vec![]), stmt.span);
    }
}
pub(super) fn solve(world: &World, body: &Body, refs: &[bool]) -> Option<Vec<Block>> {
    // Inputs and whole writes require has_ref. Projected writes and Push
    // can also put a loan into a slot, so conservatively include their roots.
    let mut carriers = refs.to_vec();
    for stmt in body.blocks.iter().flat_map(|b| &b.stmts) {
        if let Op::Set(p, _) = &stmt.kind
            && !p.path.is_empty()
        {
            carriers[p.base] = true;
        }
    }
    if !carriers.contains(&true) {
        // Even Push needs a reference-bearing local argument.
        return None;
    }
    for (slot, local) in carriers.iter_mut().zip(&body.locals) {
        *slot |= local.ty.is_adt("Vec");
    }
    let mut exits = vec![None; body.blocks.len()];
    let mut result = vec![Block::default(); body.blocks.len()];
    loop {
        let mut changed = false;
        for (id, block) in body.blocks.iter().enumerate().rev() {
            let mut live = Live::new();
            for succ in block.term.successors() {
                for (local, &span) in &result[succ].entry {
                    live.entry(local.clone()).or_insert(span);
                }
            }
            if let Term::If(i, ..) | Term::Return(i) = block.term {
                live.insert((i, vec![]), body.locals[i].span);
            }
            // Backward transfer depends only on the fixed block and its exit
            // liveness. Compare witness spans too, even though convergence
            // depends only on the keys. The first visit has no saved exit.
            if exits[id].as_ref() == Some(&live) {
                continue;
            }
            exits[id] = Some(live.clone());
            let output = &mut result[id];
            output.undo.clear();
            for (index, stmt) in block.stmts.iter().enumerate().rev() {
                before(
                    world,
                    body,
                    stmt,
                    &mut Transfer {
                        live: &mut live,
                        undo: &mut output.undo,
                        carriers: &carriers,
                        index,
                    },
                );
            }
            if !output.entry.keys().eq(live.keys()) {
                changed = true;
            }
            output.entry = live;
        }
        if !changed {
            break;
        }
    }
    // Keep all keys until convergence to preserve witness selection across
    // loop iterations. Only loan carriers can influence forward conflicts.
    for block in &mut result {
        block.entry.retain(|(id, _), _| carriers[*id]);
    }
    Some(result)
}
