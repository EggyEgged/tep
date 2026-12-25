//! Forward, path-sensitive initialization and loan provenance over the same CFG as codegen.
//! Each join unions *missing* paths (intersection of definite initialization), and unions
//! possible origins. Backward liveness limits conflicts to loans with a possible future use.
mod live;
mod state;
use crate::{World, mir::*, resolve::DEREF_STEP, types::Ty};
use live::Live;
use state::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use tep_frontend::{DResult, Diagnostic, Span};

#[derive(Copy, Clone, PartialEq, Eq)]
enum Access {
    Read,
    Move,
    Write,
    Shared,
    Exclusive,
    End,
}
impl Access {
    fn mutates(self) -> bool {
        matches!(self, Self::Move | Self::Write | Self::Exclusive | Self::End)
    }
}

pub fn verify(world: &World, body: &Body) -> DResult<()> {
    verify_signature(world, body, &world.functions[&body.name])
}
pub(crate) fn verify_signature(
    world: &World,
    body: &Body,
    sig: &crate::resolve::Signature,
) -> DResult<()> {
    verify_inner(world, body, sig, &BTreeSet::new())
}
/// Verify a body where `ThreadOp::ScopeSpawn` may additionally borrow local owners
/// strictly declared outside the scope callback (`outside_owners`).
pub fn verify_scope(
    world: &World,
    body: &Body,
    sig: &crate::resolve::Signature,
    outside_owners: &BTreeSet<Local>,
) -> DResult<()> {
    verify_inner(world, body, sig, outside_owners)
}
fn verify_inner(
    world: &World,
    body: &Body,
    sig: &crate::resolve::Signature,
    outside_owners: &BTreeSet<Local>,
) -> DResult<()> {
    // Local type queries recur at every set, read and loop visit. The world
    // and local types are immutable throughout this verification.
    let refs = {
        let mut by_type = BTreeMap::new();
        body.locals
            .iter()
            .map(|local| {
                *by_type
                    .entry(&local.ty)
                    .or_insert_with(|| world.has_ref(&local.ty))
            })
            .collect::<Vec<_>>()
    };
    let points = live::solve(world, body, &refs);
    let empty = Live::new();
    let mut states = vec![None; body.blocks.len()];
    states[0] = Some(State::new(world, body, sig));
    let mut todo = VecDeque::from([0]);
    let mut queued = vec![false; body.blocks.len()];
    queued[0] = true;
    // An entry can be consumed once all its incoming edges have sent their
    // final state. Cycles keep at least one outstanding predecessor, so back
    // edges still join into the saved entry in the original worklist order.
    let mut pending = vec![0usize; body.blocks.len()];
    for block in &body.blocks {
        for succ in block.term.successors() {
            pending[succ] += 1;
        }
    }

    let mut budget = body
        .blocks
        .len()
        .saturating_mul(body.locals.len() + 10)
        .saturating_mul(4);
    while let Some(id) = todo.pop_front() {
        if budget == 0 {
            return Err(Diagnostic::unsupported(
                sig.span,
                "ownership analysis of this complex loop",
            ));
        }
        budget -= 1;
        queued[id] = false;
        let block = &body.blocks[id];
        let settled = pending[id] == 0;
        let mut state = if settled {
            states[id].take().unwrap()
        } else {
            states[id].as_ref().unwrap().clone()
        };
        let mut cursor = points.as_ref().map(|points| points[id].cursor());
        for (index, inst) in block.stmts.iter().enumerate() {
            let live = cursor
                .as_mut()
                .map(|cursor| state.reachable_loans(cursor.at(index)));
            let mut context = Point {
                world,
                body,
                refs: &refs,
                live: live.as_deref().unwrap_or(&empty),
                state: &mut state,
                outside_owners,
                span: inst.span,
            };
            context.step(&inst.kind)?;
        }
        if let Term::Return(local) = block.term {
            for origin in state.origins(local) {
                let valid = match &origin.target.root {
                    Root::Static => true,
                    Root::Input(_, life) if life == "'static" => true,
                    Root::Input(_, life) => {
                        let matches = match_regions(&sig.result_life, &origin.stored);
                        !matches.is_empty() && matches.iter().all(|(_, expected)| life == *expected)
                    }
                    Root::Owner(_) | Root::Raw => false,
                };
                if !valid {
                    return Err(Diagnostic::new(
                        "E0411",
                        body.locals[local].span,
                        "returned borrow is not valid for the declared lifetime",
                    )
                    .label(origin.span, "borrow originates here")
                    .help("return an owned value or borrow from the declared input"));
                }
            }
        }
        let mut successors = block.term.successors().into_iter();
        while let Some(succ) = successors.next() {
            if settled {
                pending[succ] -= 1;
            }
            let changed = if let Some(entry) = &mut states[succ] {
                entry.merge(&state)
            } else if successors.len() == 0 {
                states[succ] = Some(state);
                queued[succ] = true;
                todo.push_back(succ);
                break;
            } else {
                states[succ] = Some(state.clone());
                true
            };
            if changed && !queued[succ] {
                queued[succ] = true;
                todo.push_back(succ);
            }
        }
    }
    Ok(())
}

fn related(a: &[usize], b: &[usize]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}
/// Longest-prefix region match; falls back to covered descendants when `stored` is coarser.
fn match_regions<'a>(
    regions: &'a crate::resolve::Regions,
    stored: &[usize],
) -> Vec<(&'a Vec<usize>, &'a String)> {
    if let Some(best) = regions
        .iter()
        .filter(|(k, _)| stored.starts_with(k))
        .max_by_key(|(k, _)| k.len())
    {
        return vec![best];
    }
    regions
        .iter()
        .filter(|(k, _)| k.starts_with(stored))
        .collect()
}
fn has_non_box_deref(world: &World, body: &Body, p: &Place) -> bool {
    let mut ty = body.ty(p.base).clone();
    for proj in &p.path {
        if matches!(proj, Projection::Deref) && !ty.is_adt("Box") {
            return true;
        }
        ty = world.projection_ty(&ty, proj);
    }
    false
}
fn non_box_deref_count(world: &World, body: &Body, p: &Place) -> usize {
    let mut ty = body.ty(p.base).clone();
    let mut count = 0;
    for proj in &p.path {
        if matches!(proj, Projection::Deref) && !ty.is_adt("Box") {
            count += 1;
        }
        ty = world.projection_ty(&ty, proj);
    }
    count
}
fn origin_path(world: &World, body: &Body, p: &Place) -> Vec<usize> {
    let mut ty = body.ty(p.base).clone();
    let mut out = vec![];
    for proj in &p.path {
        match proj {
            Projection::Deref if ty.is_adt("Box") => out.push(DEREF_STEP),
            Projection::Deref => break,
            Projection::Field(i) | Projection::Variant(i) => out.push(*i),
            Projection::Index(_) => out.push(usize::MAX),
        }
        ty = world.projection_ty(&ty, proj);
    }
    out
}
fn project(origins: &Origins, path: &[usize]) -> Origins {
    origins
        .iter()
        .filter(|o| related(&o.stored, path))
        .cloned()
        .map(|mut o| {
            o.stored.drain(..path.len().min(o.stored.len()));
            o
        })
        .collect()
}
/// Select the origin(s) of the reference itself at `path`, excluding nested
/// references stored behind a further `DEREF_STEP`.
fn project_deref(origins: &Origins, path: &[usize]) -> Origins {
    origins
        .iter()
        .filter(|o| related(&o.stored, path))
        .filter(|o| o.stored.get(path.len()) != Some(&DEREF_STEP))
        .cloned()
        .map(|mut o| {
            o.stored.drain(..path.len().min(o.stored.len()));
            o
        })
        .collect()
}
struct Point<'a> {
    world: &'a World,
    body: &'a Body,
    refs: &'a [bool],
    state: &'a mut State,
    live: &'a Live,
    outside_owners: &'a BTreeSet<Local>,
    span: Span,
}
fn collect_static_param_paths(
    world: &World,
    formal: &Ty,
    path: Vec<usize>,
    out: &mut Vec<Vec<usize>>,
    active: &mut BTreeSet<Ty>,
    budget: &mut usize,
) {
    if *budget == 0 || path.len() > 64 {
        return;
    }
    *budget -= 1;
    match formal {
        Ty::Param(id) => {
            if world
                .traits
                .bounds
                .get(id)
                .is_some_and(|set| set.contains("'static"))
            {
                out.push(path);
            }
        }
        Ty::Ref(_, inner) => {
            let mut next = path;
            next.push(DEREF_STEP);
            collect_static_param_paths(world, inner, next, out, active, budget);
        }
        Ty::Array(inner, _) | Ty::BoundArray(inner, _) | Ty::Slice(inner) => {
            let mut next = path;
            next.push(usize::MAX);
            collect_static_param_paths(world, inner, next, out, active, budget);
        }
        Ty::Tuple(ts) => {
            for (i, field) in ts.iter().enumerate() {
                let mut next = path.clone();
                next.push(i);
                collect_static_param_paths(world, field, next, out, active, budget);
            }
        }
        Ty::Closure(env) => {
            for (i, field) in env.fields.iter().enumerate() {
                let mut next = path.clone();
                next.push(i);
                collect_static_param_paths(world, field, next, out, active, budget);
            }
        }
        Ty::Future(info) => {
            if has_static_param(world, &info.output, budget) {
                out.push(path);
            }
        }
        Ty::Adt(name, args) if name == "Box" => {
            if let Some(inner) = args.first() {
                let mut next = path;
                next.push(DEREF_STEP);
                collect_static_param_paths(world, inner, next, out, active, budget);
            }
        }
        Ty::Adt(name, args) if name == "Vec" || name == "VecIntoIter" => {
            if let Some(inner) = args.first() {
                let mut next = path;
                next.push(usize::MAX);
                collect_static_param_paths(world, inner, next, out, active, budget);
            }
        }
        Ty::Adt(_, args) => {
            if !active.insert(formal.clone()) {
                return;
            }
            if let Some((def, _)) = world.def(formal) {
                if def.is_enum() {
                    for v in 0..def.variants.len() {
                        for (i, field) in world.payload(formal, v).into_iter().enumerate() {
                            let mut next = path.clone();
                            next.push(v);
                            next.push(i);
                            collect_static_param_paths(world, &field, next, out, active, budget);
                        }
                    }
                } else {
                    for (i, field) in world.fields(formal).into_iter().enumerate() {
                        let mut next = path.clone();
                        next.push(i);
                        collect_static_param_paths(world, &field, next, out, active, budget);
                    }
                }
            } else if args.iter().any(|a| has_static_param(world, a, budget)) {
                out.push(path);
            }
            active.remove(formal);
        }
        _ => {}
    }
}

fn has_static_param(world: &World, ty: &Ty, budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    match ty {
        Ty::Param(id) => world
            .traits
            .bounds
            .get(id)
            .is_some_and(|set| set.contains("'static")),
        _ => ty
            .children()
            .into_iter()
            .any(|child| has_static_param(world, child, budget)),
    }
}

impl Point<'_> {
    fn check_static_origins(&self, formal: &Ty, source: &Origins) -> DResult<()> {
        let mut paths = vec![];
        let mut active = BTreeSet::new();
        let mut budget = 8192;
        collect_static_param_paths(
            self.world,
            formal,
            vec![],
            &mut paths,
            &mut active,
            &mut budget,
        );
        if paths.is_empty() {
            return Ok(());
        }
        for static_path in &paths {
            self.check_static_at_path(source, static_path, 0)?;
        }
        Ok(())
    }

    fn check_static_at_path(&self, origins: &Origins, path: &[usize], depth: usize) -> DResult<()> {
        if depth > 64 {
            return Err(Diagnostic::unsupported(
                self.span,
                "deep 'static provenance check",
            ));
        }
        for origin in origins {
            if let Some(rest) = path.strip_prefix(&origin.stored[..]) {
                if let Some(pos) = rest.iter().position(|&step| step == DEREF_STEP) {
                    // Only follow origins stored behind the deref, not the outer reference itself.
                    if pos == 0
                        && let Root::Owner(owner_id) = origin.target.root
                    {
                        let mut sub_path = origin.target.path.clone();
                        sub_path.extend_from_slice(&rest[1..]);
                        self.check_static_at_path(
                            self.state.origins(owner_id),
                            &sub_path,
                            depth + 1,
                        )?;
                    }
                    continue;
                }
            } else if !origin.stored.starts_with(path) {
                continue;
            }
            if !origin.target.root.is_static() {
                return Err(Diagnostic::new(
                    "E0411",
                    self.span,
                    "argument must satisfy 'static and cannot borrow local data",
                )
                .label(origin.span, "borrow originates here")
                .help("move owned data into the value or closure instead of borrowing"));
            }
        }
        Ok(())
    }

    fn check_scope_spawn_origins(&self, source: &Origins) -> DResult<()> {
        for origin in source {
            // A reborrow through a local reference slot keeps the slot live
            // for conflict checking. The worker receives the pointed-to
            // value, not the address of the slot. Require a proof for every
            // reaching definition and never extend this to a raw pointer.
            if let Root::Owner(slot) = origin.target.root
                && origin.slot_reborrow
                && origin.target.path.is_empty()
                && matches!(self.body.ty(slot), Ty::Ref(..))
            {
                let sources = self.state.origins(slot);
                if !sources.is_empty()
                    && sources.iter().all(|inner| {
                        inner.target.root.allows_scope(self.outside_owners)
                            && (!origin.mutable || inner.mutable)
                    })
                {
                    continue;
                }
            }
            if !origin.target.root.allows_scope(self.outside_owners) {
                return Err(Diagnostic::new(
                    "E0411",
                    self.span,
                    "scoped thread cannot borrow data declared inside the scope",
                )
                .label(origin.span, "borrow originates here")
                .help("declare the borrowed value outside the scope or move it into the closure"));
            }
        }
        Ok(())
    }

    fn name(&self, id: Local) -> &str {
        self.body.locals[id].name.as_deref().unwrap_or("temporary")
    }
    /// Direct accesses have no authority. Projection through a reference carries the
    /// originating permission, including parents suspended by a shorter reborrow.
    fn targets(&self, p: &Place) -> DResult<Vec<(Target, Option<Origin>)>> {
        let mut paths: Vec<(Target, Option<Origin>)> = vec![(Target::owner(p.base), None)];
        let mut ty = self.body.ty(p.base).clone();
        let mut derefs = 0;
        for proj in &p.path {
            match proj {
                Projection::Deref if matches!(ty, Ty::Ref(..)) => {
                    derefs += 1;
                    if derefs > 1 {
                        // Anchor a nested chain at the outer slot. Reachability
                        // keeps all of its transitive referents live. Never
                        // manufacture exclusive authority from a shared outer loan.
                        let inner_mut = matches!(ty, Ty::Ref(true, _));
                        for (_, origin) in &mut paths {
                            if let Some(o) = origin {
                                o.mutable = o.mutable && inner_mut;
                            }
                        }
                        ty = self.world.projection_ty(&ty, proj);
                        continue;
                    }
                    paths = project_deref(
                        self.state.origins(p.base),
                        &origin_path(self.world, self.body, p),
                    )
                    .iter()
                    .map(|o| (o.target.clone(), Some(o.clone())))
                    .collect();
                    if paths.is_empty() {
                        return Err(Diagnostic::new(
                            "E0411",
                            self.span,
                            "cannot establish the origin of this reference",
                        ));
                    }
                }
                Projection::Deref if matches!(ty, Ty::Raw(..)) => {
                    paths = vec![(
                        Target {
                            root: Root::Raw,
                            path: vec![],
                        },
                        None,
                    )]
                }
                Projection::Deref => {}
                Projection::Index(_) => {
                    for (target, _) in &mut paths {
                        target.path.push(usize::MAX)
                    }
                }
                Projection::Field(i) | Projection::Variant(i) => {
                    for (target, _) in &mut paths {
                        target.path.push(*i)
                    }
                }
            }
            ty = self.world.projection_ty(&ty, proj);
        }
        if paths.iter().any(|(t, _)| t.path.len() > 64) {
            return Err(Diagnostic::unsupported(
                self.span,
                "unbounded reference projection",
            ));
        }
        Ok(paths)
    }
    fn access(&self, p: &Place, access: Access) -> DResult<()> {
        let direct = p.path.iter().all(|x| matches!(x, Projection::Field(_)));
        // An overlapping member write may read the rest of the storage word.
        // It cannot serve as partial re-initialization after moving the owner.
        let init = access == Access::Write
            && direct
            && !self
                .world
                .record_field(self.body, p)
                .is_some_and(|(d, _)| d.storage.overlaps());
        if access != Access::End
            && !init
            && let Some(moved) = self
                .state
                .first_missing(p.base, |missing| overlaps(p, missing))
        {
            let name = self.name(p.base);
            if matches!(self.body.ty(p.base),Ty::Closure(env) if env.capability()=="FnOnce") {
                return Err(Diagnostic::new(
                    "E0401",
                    self.span,
                    format!("closure '{name}' has already been consumed"),
                )
                .label(moved, "the environment moved here")
                .label(
                    self.body.locals[p.base].span,
                    "this closure consumes a captured value",
                )
                .help("borrow the captured value in the closure body to allow repeated calls"));
            }
            return Err(Diagnostic::new(
                "E0401",
                self.span,
                format!("use of moved value '{name}'"),
            )
            .label(moved, "ownership moved here")
            .help("use the new owner, borrow the value, or explicitly clone it before the move"));
        }
        if access == Access::Move && !direct {
            return Err(Diagnostic::new(
                "E0401",
                self.span,
                "cannot move through a borrow, index or borrowed payload",
            )
            .help("borrow the element or use a removal operation"));
        }
        // A user destructor owns one drop flag for the whole object. Reinitializing
        // a field would otherwise run cleanup against storage already transferred.
        if direct && matches!(access, Access::Move | Access::Write) {
            let mut parent = Place::new(p.base);
            for proj in &p.path {
                let ty = self.world.place_ty(self.body, &parent);
                if self
                    .world
                    .def(&ty)
                    .is_some_and(|(d, _)| d.destructor.is_some())
                {
                    if access == Access::Move {
                        return Err(Diagnostic::new(
                            "E0401",
                            self.span,
                            "cannot move a field from a type with a destructor",
                        ));
                    }
                    if let Some(moved) = self
                        .state
                        .first_missing(p.base, |missing| prefix(missing, &parent))
                    {
                        return Err(Diagnostic::new(
                            "E0401",
                            self.span,
                            format!("cannot assign a field of moved '{ty}'"),
                        )
                        .label(moved, "ownership moved here")
                        .help("initialize the whole value before changing its fields"));
                    }
                }
                parent.path.push(proj.clone());
            }
        }
        if matches!(access, Access::Move | Access::Exclusive | Access::Write)
            && self.state.reserved.iter().any(|r| overlaps(r, p))
        {
            return Err(Diagnostic::new(
                "E0410",
                self.span,
                "assignment destination is reserved until the write completes",
            ));
        }
        // Only a dereference can introduce a permission check. With no
        // possible aliases, a short direct path needs no target allocation.
        // Keep the projection depth diagnostic even when nothing is live.
        if self.live.is_empty() && p.path.len() <= 64 && !p.path.contains(&Projection::Deref) {
            return Ok(());
        }
        let targets: &[_] = if p.path.is_empty() {
            &[(Target::owner(p.base), None)]
        } else {
            &self.targets(p)?
        };
        for (target, through) in targets {
            // Storage lifetime and the permission to write are independent.
            // A shared outer reference remains shared even when static or
            // derived from raw storage inside an unsafe wrapper.
            if let Some(authority) = through
                && access.mutates()
                && !authority.mutable
            {
                return Err(Diagnostic::new(
                    "E0402",
                    self.span,
                    "cannot write through a shared borrow",
                )
                .label(authority.span, "shared borrow here"));
            }
            if matches!(target.root, Root::Raw | Root::Static) {
                continue;
            }
            for ((slot, path), &future) in self.live {
                for origin in self.state.origins(*slot) {
                    if !related(path, &origin.stored) {
                        continue;
                    }
                    if !target.overlap(&origin.target) || (!access.mutates() && !origin.mutable) {
                        continue;
                    }
                    if through
                        .as_ref()
                        .is_some_and(|parent| parent.through(origin))
                    {
                        continue;
                    }
                    let name = self.name(p.base);
                    if access == Access::End {
                        return Err(Diagnostic::new(
                            "E0411",
                            future,
                            format!("borrow of '{name}' escapes its owner"),
                        )
                        .label(origin.span, "borrow starts here")
                        .label(self.body.locals[p.base].span, "owner declared here")
                        .help("keep the owner alive or return an owned value"));
                    }
                    let help = if target.path.contains(&usize::MAX)
                        || (access == Access::Read && origin.target.path.contains(&usize::MAX))
                    {
                        "finish the first borrow or split the work into separate accesses"
                    } else if origin.target.path.contains(&usize::MAX)
                        && self.body.ty(p.base).is_adt("Vec")
                    {
                        "finish using the borrowed element before changing the vector, since it may relocate its elements"
                    } else {
                        "finish using the earlier reference before this access"
                    };
                    return Err(Diagnostic::new(
                        "E0410",
                        self.span,
                        format!("conflicting access to '{name}' while borrowed"),
                    )
                    .label(
                        origin.span,
                        if origin.mutable {
                            "exclusive borrow starts here"
                        } else {
                            "shared borrow starts here"
                        },
                    )
                    .label(future, "reference is still needed here")
                    .help(help));
                }
            }
        }
        Ok(())
    }
    fn borrow(&self, dst: Local, p: &Place, mutable: bool) -> DResult<Origins> {
        self.access(
            p,
            if mutable {
                Access::Exclusive
            } else {
                Access::Shared
            },
        )?;
        let mut origins = Origins::new();
        for (target, parent) in self.targets(p)? {
            let mut parents = BTreeSet::new();
            if let Some(parent) = parent {
                parents = parent.parents;
                parents.insert(parent.loan);
                if parents.contains(&dst) {
                    return Err(Diagnostic::unsupported(self.span, "a cyclic reborrow"));
                }
            }
            origins.insert(Origin {
                stored: vec![],
                target,
                slot_reborrow: false,
                mutable,
                loan: dst,
                parents,
                span: self.span,
            });
        }
        Ok(origins)
    }
    // Keep the outer slot as an aliasing and liveness anchor. Mark only
    // the exact value reborrow, never an ordinary borrow of the slot.
    fn slot_reborrow(&self, dst: Local, p: &Place, mutable: bool) -> DResult<Origins> {
        let origins = self.borrow(dst, p, mutable)?;
        Ok(origins
            .into_iter()
            .map(|mut origin| {
                if let Root::Owner(slot) = origin.target.root
                    && origin.target.path.is_empty()
                    && matches!(self.body.ty(slot), Ty::Ref(..))
                {
                    origin.slot_reborrow = true;
                }
                origin
            })
            .collect())
    }
    fn read(&mut self, p: &Place, consume: bool) -> DResult<Origins> {
        let ty = if p.path.is_empty() {
            self.body.ty(p.base)
        } else {
            &self.world.place_ty(self.body, p)
        };
        let take = consume && !self.world.copy(ty);
        self.access(p, if take { Access::Move } else { Access::Read })?;
        let origins = if self.has_ref(p, ty) {
            if has_non_box_deref(self.world, self.body, p) {
                return Err(Diagnostic::unsupported(
                    self.span,
                    "loading a stored reference through another reference",
                ));
            }
            project(
                self.state.origins(p.base),
                &origin_path(self.world, self.body, p),
            )
        } else {
            Origins::new()
        };
        if take {
            self.state.mark_missing(p, self.span);
            if !self.state.origins(p.base).is_empty() {
                let path = origin_path(self.world, self.body, p);
                self.state
                    .origins_mut(p.base)
                    .retain(|o| !o.stored.starts_with(&path));
            }
        }
        Ok(origins)
    }
    fn has_ref(&self, p: &Place, ty: &Ty) -> bool {
        if p.path.is_empty() {
            self.refs[p.base]
        } else {
            self.world.has_ref(ty)
        }
    }
    fn rvalue(&mut self, dst: Local, ty: &Ty, has_ref: bool, value: &Rvalue) -> DResult<Origins> {
        let mut origins = Origins::new();
        match value {
            Rvalue::Constant(Constant::Text(_)) => {
                origins.insert(Origin::new(Root::Static, false, dst, self.span));
            }
            Rvalue::Builtin(Builtin::RawSlice, _) => {
                origins.insert(Origin::new(Root::Raw, false, dst, self.span));
            }
            Rvalue::Unpack(p, _)
                if self
                    .world
                    .def(&self.world.place_ty(self.body, p))
                    .is_some_and(|(d, _)| d.destructor.is_some()) =>
            {
                return Err(Diagnostic::new(
                    "E0401",
                    self.span,
                    "cannot move a payload out of an enum with a destructor",
                ));
            }
            // A reference viewed through a borrowed container is valid for at most
            // that container loan. For a Copy shared reference field (e.g. `&'a T`
            // inside `&mut RefIter['a, T]`), preserve its explicit stored origin
            // when tracked separately behind `DEREF_STEP`.
            Rvalue::Borrow(m, p)
                if p.path == [Projection::Deref, Projection::Deref]
                    && matches!(self.body.ty(p.base), Ty::Ref(_, t) if matches!(t.as_ref(), Ty::Ref(..))) =>
            {
                origins = self.slot_reborrow(dst, p, *m)?;
            }
            Rvalue::Read(p)
                if p.path == [Projection::Deref]
                    && matches!(self.body.ty(p.base), Ty::Ref(..))
                    && matches!(ty, Ty::Ref(..)) =>
            {
                origins = self.slot_reborrow(dst, p, matches!(ty, Ty::Ref(true, _)))?;
            }
            Rvalue::Read(p)
                if matches!(ty, Ty::Ref(false, _))
                    && has_non_box_deref(self.world, self.body, p) =>
            {
                let inner_origins =
                    if non_box_deref_count(self.world, self.body, p) == 1 && p.path.len() >= 2 {
                        let mut path = vec![];
                        let mut cur_ty = self.body.ty(p.base).clone();
                        for proj in &p.path {
                            match proj {
                                Projection::Deref => path.push(DEREF_STEP),
                                Projection::Field(i) | Projection::Variant(i) => path.push(*i),
                                Projection::Index(_) => path.push(usize::MAX),
                            }
                            cur_ty = self.world.projection_ty(&cur_ty, proj);
                        }
                        self.state
                            .origins(p.base)
                            .iter()
                            .filter(|o| o.stored.starts_with(&path))
                            .cloned()
                            .map(|mut o| {
                                o.stored.drain(..path.len());
                                o
                            })
                            .collect()
                    } else {
                        Origins::new()
                    };
                if !inner_origins.is_empty() {
                    self.access(p, Access::Read)?;
                    origins = inner_origins;
                } else {
                    origins = self.borrow(dst, p, false)?;
                }
            }
            Rvalue::Read(p)
                if matches!(ty, Ty::Ref(true, _))
                    && has_non_box_deref(self.world, self.body, p)
                    && non_box_deref_count(self.world, self.body, p) == 1 =>
            {
                origins = self.borrow(dst, p, true)?;
            }
            Rvalue::Read(p) => origins = self.read(p, true)?,
            Rvalue::Unpack(p, i) => origins = project(&self.read(p, true)?, &[*i]),
            Rvalue::Object(m, p, _) | Rvalue::Borrow(m, p) | Rvalue::Slice(m, p, _) => {
                origins = self.borrow(dst, p, *m)?
            }
            Rvalue::BoxObject(src, _) => {
                self.read(&Place::new(*src), true)?;
            }
            Rvalue::View(p) => origins = self.borrow(dst, p, false)?,
            Rvalue::Tag(p) | Rvalue::Len(p) => self.access(p, Access::Read)?,
            Rvalue::Virtual(_, args) | Rvalue::InvokeEnv(_, args) => {
                for &arg in args {
                    self.read(&Place::new(arg), true)?;
                }
                if has_ref {
                    return Err(Diagnostic::unsupported(
                        self.span,
                        "borrowed closure results",
                    ));
                }
            }
            Rvalue::Indirect(target, args) => {
                self.access(&Place::new(*target), Access::Read)?;
                if has_ref {
                    let Ty::Fn(inputs, output) = self.body.ty(*target) else {
                        return Err(Diagnostic::unsupported(
                            self.span,
                            "borrowed generic callable results",
                        ));
                    };
                    if !self.world.shared_fn_result(inputs, output) || args.len() != inputs.len() {
                        return Err(Diagnostic::unsupported(
                            self.span,
                            "borrowed indirect results",
                        ));
                    }
                    // The pointer type erases which shared input was
                    // selected. Preserve every possible origin, including
                    // for subviews, while consuming ordinary value arguments.
                    for &arg in args {
                        origins.extend(self.read(&Place::new(arg), true)?);
                    }
                } else {
                    for &arg in args {
                        self.read(&Place::new(arg), true)?;
                    }
                }
            }
            Rvalue::Call(name, args) => {
                let template = &self.world.functions[name];
                let concrete = self
                    .body
                    .instances
                    .get(&dst)
                    .map(|subs| template.instantiate(self.world, subs, self.span))
                    .transpose()?;
                let sig = concrete.as_ref().unwrap_or(template);
                for (index, &arg) in args.iter().enumerate() {
                    let source = self.read(&Place::new(arg), true)?;
                    self.check_static_origins(&template.args[index], &source)?;
                    // The frame captures all argument borrows, even when its
                    // eventual result contains none. Await consumes the frame.
                    if sig.async_ {
                        for mut origin in source.iter().cloned() {
                            origin.stored.clear();
                            origins.insert(origin);
                        }
                    }
                    // Scope.spawn is a generic library function. Validate captures at
                    // the caller, before they become abstract input regions.
                    if index == 1
                        && self.world.config.library_files.contains(&sig.span.file)
                        && let Ty::Ref(_, receiver) = &sig.args[0]
                        && let Ty::Adt(name, _) = receiver.as_ref()
                        && crate::concurrency::builtin_concurrency_adt(self.world, name)
                            == Some("Scope")
                    {
                        self.check_scope_spawn_origins(&source)?;
                        for mut origin in source.iter().cloned() {
                            // Payload of Result.Ok(ScopedJoinHandle).
                            origin.stored = vec![0, 0];
                            origins.insert(origin);
                        }
                    }
                    for origin in &source {
                        for (input, life) in match_regions(&sig.inputs[index], &origin.stored) {
                            if life == "'static" && !origin.target.root.is_static() {
                                return Err(Diagnostic::new(
                                    "E0411",
                                    self.span,
                                    "argument requires a static lifetime",
                                ));
                            }
                            let tail = if origin.stored.starts_with(input) {
                                &origin.stored[input.len()..]
                            } else {
                                &[]
                            };
                            for (path, output) in &sig.result_life {
                                if output == life {
                                    let mut result = origin.clone();
                                    result.stored = path.clone();
                                    result.stored.extend_from_slice(tail);
                                    origins.insert(result);
                                }
                            }
                        }
                    }
                    // When passing `&T` / `&mut T` of a local owner holding stored references
                    // (e.g. `&mut RefIter['a, T]`), resolve deeper `[DEREF_STEP, ...]` region
                    // entries through the local owner's stored origins.
                    for (input, life) in &sig.inputs[index] {
                        if input.first() != Some(&DEREF_STEP) {
                            continue;
                        }
                        let tail = &input[1..];
                        for owner in &source {
                            let Root::Owner(owner_id) = owner.target.root else {
                                continue;
                            };
                            if !owner.target.path.is_empty() {
                                continue;
                            }
                            for elem_origin in project(self.state.origins(owner_id), tail) {
                                if life == "'static" && !elem_origin.target.root.is_static() {
                                    return Err(Diagnostic::new(
                                        "E0411",
                                        self.span,
                                        "argument requires a static lifetime",
                                    ));
                                }
                                for (path, output) in &sig.result_life {
                                    if output == life {
                                        let mut result = elem_origin.clone();
                                        result.stored = path.clone();
                                        origins.insert(result);
                                    }
                                }
                            }
                        }
                    }
                }
                for (path, life) in &sig.result_life {
                    if life == "'static"
                        && !origins
                            .iter()
                            .any(|o| &o.stored == path && o.target.root.is_static())
                    {
                        let mut o = Origin::new(Root::Static, false, dst, self.span);
                        o.stored = path.clone();
                        origins.insert(o);
                    }
                }
            }
            Rvalue::Aggregate(tag, args) => {
                for (i, &arg) in args.iter().enumerate() {
                    let index = if ty.sequence_item().is_some() {
                        usize::MAX
                    } else {
                        i
                    };
                    for mut origin in self.read(&Place::new(arg), true)? {
                        origin.stored.insert(0, index);
                        if let Some(v) = tag {
                            origin.stored.insert(0, *v);
                        }
                        origins.insert(origin);
                    }
                }
            }
            Rvalue::Builtin(Builtin::Split, args) => {
                for origin in self.read(&Place::new(args[0]), true)? {
                    for i in 0..2 {
                        let mut half = origin.clone();
                        half.stored = vec![i];
                        // Only these sibling projections can prove disjointness.
                        half.target.path.push(usize::MAX - 1 - i);
                        origins.insert(half);
                    }
                }
                self.read(&Place::new(args[1]), true)?;
            }
            Rvalue::Builtin(Builtin::Push, args) if self.refs[args[1]] => {
                let owners = self.read(&Place::new(args[0]), true)?;
                let values = self.read(&Place::new(args[1]), true)?;
                for owner in owners {
                    let Root::Owner(id) = owner.target.root else {
                        return Err(Diagnostic::unsupported(
                            self.span,
                            "storing a reference in an external vector",
                        ));
                    };
                    if !owner.target.path.is_empty() || !self.body.ty(id).is_adt("Vec") {
                        return Err(Diagnostic::unsupported(
                            self.span,
                            "storing a reference in an indirect vector",
                        ));
                    }
                    for mut value in values.clone() {
                        value.stored.insert(0, usize::MAX);
                        self.state.origins_mut(id).insert(value);
                    }
                }
            }
            Rvalue::Builtin(Builtin::BoxNew, args) => {
                for mut origin in self.read(&Place::new(args[0]), true)? {
                    origin.stored.insert(0, DEREF_STEP);
                    origins.insert(origin);
                }
            }
            Rvalue::Builtin(Builtin::SliceIterMutNew, args) => {
                for mut origin in self.read(&Place::new(args[0]), true)? {
                    origin.stored = vec![0];
                    origins.insert(origin);
                }
            }
            Rvalue::Builtin(Builtin::SliceIterMutNext | Builtin::SliceIterMutNextBack, args) => {
                let owners = self.read(&Place::new(args[0]), true)?;
                for owner in owners {
                    match &owner.target.root {
                        Root::Owner(id) if owner.target.path.is_empty() => {
                            let found: Origins = self
                                .state
                                .origins(*id)
                                .iter()
                                .filter(|o| o.stored.starts_with(&[0]))
                                .cloned()
                                .collect();
                            if !found.is_empty() {
                                for mut elem in found {
                                    elem.stored = vec![1, 0];
                                    origins.insert(elem);
                                }
                                continue;
                            }
                        }
                        Root::Input(id, _) => {
                            let found: Origins = self
                                .state
                                .origins(*id)
                                .iter()
                                .filter(|o| o.stored.starts_with(&[DEREF_STEP, 0]))
                                .cloned()
                                .collect();
                            if !found.is_empty() {
                                for mut elem in found {
                                    elem.stored = vec![1, 0];
                                    origins.insert(elem);
                                }
                                continue;
                            }
                        }
                        _ => {}
                    }
                    let mut clamped = owner;
                    clamped.stored = vec![1, 0];
                    origins.insert(clamped);
                }
            }
            Rvalue::Builtin(Builtin::VecIntoIterNew, args) => {
                origins = self.read(&Place::new(args[0]), true)?;
            }
            Rvalue::Builtin(Builtin::VecIntoIterNext | Builtin::VecIntoIterNextBack, args) => {
                let owners = self.read(&Place::new(args[0]), true)?;
                if has_ref {
                    for owner in owners {
                        if let Root::Owner(id) = owner.target.root
                            && owner.target.path.is_empty()
                            && !self.state.origins(id).is_empty()
                        {
                            for mut elem in self.state.origins(id).clone() {
                                if elem.stored.first() == Some(&usize::MAX) {
                                    elem.stored.remove(0);
                                }
                                elem.stored.splice(..0, [1, 0]);
                                origins.insert(elem);
                            }
                        } else {
                            let mut clamped = owner;
                            clamped.stored = vec![1, 0];
                            origins.insert(clamped);
                        }
                    }
                }
            }
            Rvalue::Await(fut) => {
                for mut origin in self.read(&Place::new(*fut), true)? {
                    origin.stored.clear();
                    origins.insert(origin);
                }
            }
            Rvalue::Builtin(Builtin::Sync(SyncOp::OnceLockGetOrInit), args) => {
                for (i, &arg) in args.iter().enumerate() {
                    let source = self.read(&Place::new(arg), true)?;
                    if i == 0 {
                        for mut origin in source {
                            origin.stored.clear();
                            origins.insert(origin);
                        }
                    }
                }
            }
            Rvalue::Builtin(Builtin::Thread(ThreadOp::TlsGet), args) => {
                let is_mut = matches!(ty, Ty::Ref(true, _));
                for &arg in args {
                    for mut origin in self.read(&Place::new(arg), true)? {
                        origin.stored.clear();
                        origin.mutable = origin.mutable || is_mut;
                        origins.insert(origin);
                    }
                }
            }
            Rvalue::Builtin(Builtin::Thread(ThreadOp::ScopeSpawn), args) => {
                for (i, &arg) in args.iter().enumerate() {
                    let source = self.read(&Place::new(arg), true)?;
                    if i > 0 {
                        self.check_scope_spawn_origins(&source)?;
                        // The public call carries capture loans separately from
                        // the scope receiver lifetime.
                        continue;
                    }
                    for mut origin in source {
                        origin.stored.clear();
                        origins.insert(origin);
                    }
                }
            }
            Rvalue::Builtin(_, args) => {
                for &arg in args {
                    for mut origin in self.read(&Place::new(arg), true)? {
                        origin.stored.clear();
                        origins.insert(origin);
                    }
                }
            }
            _ => {
                for id in value.inputs() {
                    self.access(&Place::new(id), Access::Read)?;
                }
            }
        }
        if !has_ref {
            origins.clear()
        }
        Ok(origins)
    }
    fn step(&mut self, op: &Op) -> DResult<()> {
        match op {
            Op::Flag(..) | Op::Destroy(..) => {
                unreachable!("drop elaboration must follow borrow checking")
            }
            Op::Set(p, value) => {
                let ty = if p.path.is_empty() {
                    self.body.ty(p.base)
                } else {
                    &self.world.place_ty(self.body, p)
                };
                let has_ref = self.has_ref(p, ty);
                let origins = self.rvalue(p.base, ty, has_ref, value)?;
                self.access(p, Access::Write)?;
                self.state.mark_init(self.world, self.body, p);
                if p.path.is_empty() {
                    self.state.set_origins(p.base, origins);
                } else if has_ref {
                    if has_non_box_deref(self.world, self.body, p)
                        || p.path.iter().any(|x| matches!(x, Projection::Index(_)))
                    {
                        return Err(Diagnostic::unsupported(
                            self.span,
                            "storing a reference through an index or indirection",
                        ));
                    }
                    let path = origin_path(self.world, self.body, p);
                    self.state
                        .origins_mut(p.base)
                        .retain(|o| !o.stored.starts_with(&path));
                    self.state
                        .origins_mut(p.base)
                        .extend(origins.into_iter().map(|mut o| {
                            o.stored.splice(..0, path.clone());
                            o
                        }));
                }
            }
            Op::End(id) => {
                let p = Place::new(*id);
                self.access(&p, Access::End)?;
                self.state.mark_missing(&p, self.span);
                self.state.set_origins(*id, Origins::new());
            }
            Op::Bounds(p, _) => self.access(p, Access::Read)?,
            Op::Reserve(p) => {
                self.state.reserved.insert(p.clone());
            }
            Op::Release(p) => {
                self.state.reserved.remove(p);
            }
        }
        Ok(())
    }
}
