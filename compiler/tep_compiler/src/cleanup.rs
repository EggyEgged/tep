//! Expand ordinary exits and overwrites into conditional drops. Separating direct
//! record/tuple fields permits a partially moved parent to survive a control-flow join.
use crate::{World, mir::*, types::Ty};
use std::collections::BTreeMap;
use tep_frontend::Span;

impl World {
    pub fn needs_drop(&self, t: &Ty) -> bool {
        match t {
            Ty::Closure(env) => env.fields.iter().any(|t| self.needs_drop(t)),
            Ty::Tuple(ts) => ts.iter().any(|t| self.needs_drop(t)),
            Ty::Array(t, n) => *n != 0 && self.needs_drop(t),
            Ty::BoundArray(t, _) => self.needs_drop(t),
            Ty::Future(_) => true,
            Ty::Adt(name, _)
                if matches!(name.as_str(), "Vec" | "String" | "Box" | "VecIntoIter")
                    || matches!(
                        crate::concurrency::builtin_concurrency_adt(self, name),
                        Some(
                            "Arc"
                                | "Weak"
                                | "Rc"
                                | "Mutex"
                                | "MutexGuard"
                                | "RwLock"
                                | "RwLockReadGuard"
                                | "RwLockWriteGuard"
                                | "Condvar"
                                | "Barrier"
                                | "Semaphore"
                                | "SemaphorePermit"
                                | "Once"
                                | "OnceLock"
                                | "JoinHandle"
                                | "ScopedJoinHandle"
                                | "Scope"
                                | "ThreadPool"
                                | "LocalKey"
                                | "Sender"
                                | "Receiver"
                                | "OneshotSender"
                                | "OneshotReceiver"
                                | "Select"
                                | "Runtime"
                                | "Task"
                                | "CancellationToken"
                                | "AsyncMutex"
                                | "AsyncMutexGuard"
                                | "AsyncSender"
                                | "AsyncReceiver"
                                | "ParPool"
                                | "Future"
                                | "LocalFuture"
                        )
                    ) =>
            {
                true
            }
            Ty::Adt(name, args)
                if matches!(
                    crate::concurrency::builtin_concurrency_adt(self, name),
                    Some("Cell" | "RefCell")
                ) =>
            {
                args.first().is_some_and(|t| self.needs_drop(t))
            }
            Ty::Adt(..) => self.def(t).is_some_and(|(d, params)| {
                d.destructor.is_some()
                    || d.fields
                        .iter()
                        .map(|m| &m.ty)
                        .chain(d.variants.iter().flat_map(|v| &v.fields))
                        .any(|t| self.needs_drop(&t.substitute(&params)))
            }),
            _ => false,
        }
    }
    pub(crate) fn leaves(&self, place: Place, t: &Ty, out: &mut BTreeMap<Place, usize>) {
        if !self.needs_drop(t) {
            return;
        }
        if !matches!(
            t,
            Ty::Adt(n, _) if crate::concurrency::builtin_concurrency_adt(self, n).is_some()
        ) && (matches!(t, Ty::Tuple(_) | Ty::Closure(_))
            || self
                .def(t)
                .is_some_and(|(d, _)| !d.is_enum() && d.destructor.is_none()))
        {
            for (i, ty) in self.fields(t).iter().enumerate() {
                self.leaves(place.clone().project(Projection::Field(i)), ty, out)
            }
        } else {
            out.insert(place, out.len());
        }
    }
}

struct Plan<'a> {
    world: &'a World,
    body: &'a Body,
    flags: BTreeMap<Place, usize>,
}
impl Plan<'_> {
    fn below<'a>(&'a self, p: &'a Place) -> impl Iterator<Item = (&'a Place, usize)> {
        self.flags
            .iter()
            .filter(move |(k, _)| k.base == p.base && k.path.starts_with(&p.path))
            .map(|(k, v)| (k, *v))
    }
    fn mark(&self, p: &Place, init: bool, span: Span, out: &mut Vec<Instruction>) {
        for (_, flag) in self.below(p) {
            out.push(Instruction {
                span,
                kind: Op::Flag(flag, init),
            })
        }
    }
    fn destroy(&self, p: &Place, span: Span, out: &mut Vec<Instruction>) {
        if !self.world.needs_drop(&self.world.place_ty(self.body, p)) {
            return;
        }
        let mut found = false;
        for (leaf, flag) in self.below(p) {
            found = true;
            out.push(Instruction {
                span,
                kind: Op::Destroy(leaf.clone(), Some(flag)),
            })
        }
        if !found {
            // An indexed element or a reference projection is always initialized on
            // entry. A prior bounds/permission check dominates this operation.
            out.push(Instruction {
                span,
                kind: Op::Destroy(p.clone(), None),
            })
        }
    }
    fn expand(&self, inst: &Instruction, out: &mut Vec<Instruction>) {
        let span = inst.span;
        match &inst.kind {
            Op::End(id) => self.destroy(&Place::new(*id), span, out),
            Op::Set(dst, value) => {
                match value {
                    Rvalue::Read(p) | Rvalue::Unpack(p, _) => self.mark(p, false, span, out),
                    Rvalue::Await(fut) => self.mark(&Place::new(*fut), false, span, out),
                    Rvalue::BoxObject(src, _) => self.mark(&Place::new(*src), false, span, out),
                    Rvalue::Builtin(Builtin::Drop, args) => {
                        self.destroy(&Place::new(args[0]), span, out)
                    }
                    Rvalue::Virtual(_, args)
                    | Rvalue::InvokeEnv(_, args)
                    | Rvalue::Indirect(_, args)
                    | Rvalue::Call(_, args)
                    | Rvalue::Aggregate(_, args)
                    | Rvalue::Builtin(_, args) => {
                        for id in args {
                            self.mark(&Place::new(*id), false, span, out)
                        }
                    }
                    _ => {}
                }
                self.destroy(dst, span, out);
                out.push(inst.clone());
                self.mark(dst, true, span, out);
                return;
            }
            _ => {}
        }
        out.push(inst.clone());
    }
}

pub fn elaborate(world: &World, body: &mut Body) {
    let mut flags = BTreeMap::new();
    for (i, local) in body.locals.iter().enumerate() {
        world.leaves(Place::new(i), &local.ty, &mut flags)
    }
    if flags.is_empty() {
        return;
    }
    body.drop_flags = flags.len();
    let plan = Plan { world, body, flags };
    let mut blocks = Vec::with_capacity(body.blocks.len());
    for (id, block) in body.blocks.iter().enumerate() {
        let mut stmts = vec![];
        if id == 0 {
            for (p, flag) in &plan.flags {
                stmts.push(Instruction {
                    span: body.locals[p.base].span,
                    kind: Op::Flag(*flag, p.base < body.args),
                })
            }
        }
        for inst in &block.stmts {
            plan.expand(inst, &mut stmts);
        }
        blocks.push(BasicBlock {
            stmts,
            term: block.term.clone(),
        });
    }
    body.blocks = blocks;
}
