//! Forward, path-sensitive initialization and loan provenance over the same CFG as codegen.
//! Each join unions *missing* paths (intersection of definite initialization), and unions
//! possible origins. Backward liveness limits conflicts to loans with a possible future use.
pub(crate) mod live;
mod state;
use crate::{World, mir::*, types::Ty};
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
    let points = live::solve(world, body);
    let mut states = vec![None; body.blocks.len()];
    states[0] = Some(State::new(world, body, sig));
    let mut todo = VecDeque::from([0]);
    let mut queued = BTreeSet::from([0]);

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
        queued.remove(&id);
        let block = &body.blocks[id];
        let mut state = states[id].as_ref().unwrap().clone();
        for (index, inst) in block.stmts.iter().enumerate() {
            let live = state.reachable_loans(&points[id][index]);
            let mut context = Point {
                world,
                body,
                live: &live,
                state: &mut state,
                span: inst.span,
            };
            context.step(&inst.kind)?;
        }
        if let Term::Return(local) = block.term {
            for origin in &state.origins[local] {
                let valid = match &origin.target.root {
                    Root::Static => true,
                    Root::Input(_, life) => {
                        !sig.result_life.is_empty()
                            && sig.result_life.iter().all(|(path, expected)| {
                                !related(path, &origin.stored) || life == expected
                            })
                            && sig.result_life.keys().any(|p| related(p, &origin.stored))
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
        for succ in block.term.successors() {
            let changed = if let Some(entry) = &mut states[succ] {
                entry.merge(&state)
            } else {
                states[succ] = Some(state.clone());
                true
            };
            if changed && queued.insert(succ) {
                todo.push_back(succ);
            }
        }
    }
    Ok(())
}

fn related(a: &[usize], b: &[usize]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}
fn fields(p: &Place) -> Vec<usize> {
    p.path
        .iter()
        .take_while(|p| !matches!(p, Projection::Deref))
        .map(|p| match p {
            Projection::Field(i) | Projection::Variant(i) => *i,
            _ => usize::MAX,
        })
        .collect()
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
struct Point<'a> {
    world: &'a World,
    body: &'a Body,
    state: &'a mut State,
    live: &'a Live,
    span: Span,
}
impl Point<'_> {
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
                        // Anchor a shared chain at the outer slot. Reachability
                        // keeps all of its transitive referents live. Never
                        // manufacture exclusive authority from the outer loan.
                        if matches!(ty, Ty::Ref(true, _)) {
                            return Err(Diagnostic::unsupported(
                                self.span,
                                "nested exclusive dereference",
                            ));
                        }
                        for (_, origin) in &mut paths {
                            if let Some(o) = origin {
                                o.mutable = false;
                            }
                        }
                        ty = self.world.projection_ty(&ty, proj);
                        continue;
                    }
                    paths = project(&self.state.origins[p.base], &fields(p))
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
        if access != Access::End && !(access == Access::Write && direct) {
            for (missing, &moved) in &self.state.missing {
                if overlaps(p, missing) {
                    let name = self.name(p.base);
                    if matches!(self.body.ty(p.base),Ty::Closure(env) if env.capability()=="FnOnce")
                    {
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
                        .help(
                            "borrow the captured value in the closure body to allow repeated calls",
                        ));
                    }
                    return Err(Diagnostic::new("E0401",self.span,format!("use of moved value '{name}'"))
                        .label(moved,"ownership moved here").help("use the new owner, borrow the value, or explicitly clone it before the move"));
                }
            }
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
                    if let Some((_, &moved)) = self
                        .state
                        .missing
                        .iter()
                        .find(|(missing, _)| prefix(missing, &parent))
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
        for (target, through) in self.targets(p)? {
            if matches!(target.root, Root::Raw | Root::Static) {
                continue;
            }
            if let Some(authority) = &through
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
            for ((slot, path), &future) in self.live {
                for origin in &self.state.origins[*slot] {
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
                mutable,
                loan: dst,
                parents,
                span: self.span,
            });
        }
        Ok(origins)
    }
    fn read(&mut self, p: &Place, consume: bool) -> DResult<Origins> {
        let ty = self.world.place_ty(self.body, p);
        let take = consume && !self.world.copy(&ty);
        self.access(p, if take { Access::Move } else { Access::Read })?;
        let origins = if self.world.has_ref(&ty) {
            if p.path.contains(&Projection::Deref) {
                return Err(Diagnostic::unsupported(
                    self.span,
                    "loading a stored reference through another reference",
                ));
            }
            project(&self.state.origins[p.base], &fields(p))
        } else {
            Origins::new()
        };
        if take {
            self.state.missing.insert(p.clone(), self.span);
            let path = fields(p);
            self.state.origins[p.base].retain(|o| !o.stored.starts_with(&path));
        }
        Ok(origins)
    }
    fn rvalue(&mut self, dst: Local, ty: &Ty, value: &Rvalue) -> DResult<Origins> {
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
            // A shared field viewed through a borrowed container is valid for
            // at most that container loan. Do not extend it to the field's
            // declared lifetime or infer an exclusive permission from it.
            Rvalue::Read(p)
                if matches!(ty, Ty::Ref(false, _)) && p.path.contains(&Projection::Deref) =>
            {
                origins = self.borrow(dst, p, false)?;
            }
            Rvalue::Read(p) => origins = self.read(p, true)?,
            Rvalue::Unpack(p, i) => origins = project(&self.read(p, true)?, &[*i]),
            Rvalue::Object(m, p, _) | Rvalue::Borrow(m, p) | Rvalue::Slice(m, p, _) => {
                origins = self.borrow(dst, p, *m)?
            }
            Rvalue::View(p) => origins = self.borrow(dst, p, false)?,
            Rvalue::Tag(p) | Rvalue::Len(p) => self.access(p, Access::Read)?,
            Rvalue::Virtual(_, args) | Rvalue::InvokeEnv(_, args) => {
                for &arg in args {
                    self.read(&Place::new(arg), true)?;
                }
                if self.world.has_ref(ty) {
                    return Err(Diagnostic::unsupported(
                        self.span,
                        "borrowed closure results",
                    ));
                }
            }
            Rvalue::Indirect(target, args) => {
                self.access(&Place::new(*target), Access::Read)?;
                for &arg in args {
                    self.read(&Place::new(arg), true)?;
                }
                if self.world.has_ref(ty) {
                    return Err(Diagnostic::unsupported(
                        self.span,
                        "borrowed indirect results",
                    ));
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
                    for (input, life) in &sig.inputs[index] {
                        for origin in project(&source, input) {
                            if life == "'static" && origin.target.root != Root::Static {
                                return Err(Diagnostic::new(
                                    "E0411",
                                    self.span,
                                    "argument requires a static lifetime",
                                ));
                            }
                            for (path, output) in &sig.result_life {
                                if output == life {
                                    let mut result = origin.clone();
                                    result.stored = path.clone();
                                    origins.insert(result);
                                }
                            }
                        }
                    }
                }
                for (path, life) in &sig.result_life {
                    if life == "'static" {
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
            Rvalue::Builtin(Builtin::Push, args) if self.world.has_ref(self.body.ty(args[1])) => {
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
                        self.state.origins[id].insert(value);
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
        if !self.world.has_ref(ty) {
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
                let ty = self.world.place_ty(self.body, p);
                let origins = self.rvalue(p.base, &ty, value)?;
                self.access(p, Access::Write)?;
                self.state.mark_init(self.world, self.body, p);
                if p.path.is_empty() {
                    self.state.origins[p.base] = origins;
                } else if self.world.has_ref(&ty) {
                    if p.path.contains(&Projection::Deref)
                        || p.path.iter().any(|x| matches!(x, Projection::Index(_)))
                    {
                        return Err(Diagnostic::unsupported(
                            self.span,
                            "storing a reference through an index or indirection",
                        ));
                    }
                    let path = fields(p);
                    self.state.origins[p.base].retain(|o| !o.stored.starts_with(&path));
                    self.state.origins[p.base].extend(origins.into_iter().map(|mut o| {
                        o.stored.splice(..0, path.clone());
                        o
                    }));
                }
            }
            Op::End(id) => {
                let p = Place::new(*id);
                self.access(&p, Access::End)?;
                self.state.missing.insert(p, self.span);
                self.state.origins[*id].clear();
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
