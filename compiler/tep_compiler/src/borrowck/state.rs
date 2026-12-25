use super::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Root {
    Owner(Local),
    Input(Local, String),
    Static,
    Raw,
}
impl Root {
    pub fn is_static(&self) -> bool {
        matches!(self, Self::Static) || matches!(self, Self::Input(_, life) if life == "'static")
    }
    pub fn allows_scope(&self, outside_owners: &BTreeSet<Local>) -> bool {
        match self {
            Self::Static | Self::Input(..) => true,
            Self::Owner(owner) => outside_owners.contains(owner),
            Self::Raw => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Target {
    pub root: Root,
    pub path: Vec<usize>,
}
impl Target {
    pub fn overlap(&self, other: &Target) -> bool {
        if self.root != other.root {
            return false;
        }
        for (&a, &b) in self.path.iter().zip(&other.path) {
            if a != b {
                // A split adds an extra path component. An unsplit index
                // overlaps either half regardless of subsequent projections.
                return a == usize::MAX || b == usize::MAX;
            }
        }
        true
    }
    pub fn owner(id: Local) -> Self {
        Self {
            root: Root::Owner(id),
            path: vec![],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Origin {
    pub target: Target,
    /// Path within the value carrying this loan, distinct from the referent.
    pub stored: Vec<usize>,
    /// The loan refers through a local reference slot. Do not put this
    /// marker in the referent path, where it could split alias checks.
    pub slot_reborrow: bool,
    pub mutable: bool,
    pub loan: Local,
    pub parents: BTreeSet<Local>,
    pub span: Span,
}
impl Origin {
    pub fn new(root: Root, mutable: bool, loan: Local, span: Span) -> Self {
        Self {
            target: Target { root, path: vec![] },
            stored: vec![],
            slot_reborrow: false,
            mutable,
            loan,
            parents: BTreeSet::new(),
            span,
        }
    }
    pub fn through(&self, other: &Origin) -> bool {
        self.loan == other.loan || self.parents.contains(&other.loan)
    }
}
pub(super) type Origins = BTreeSet<Origin>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct State {
    // Every non-argument starts missing. Direct whole-local access is the
    // common case, but a join can also retain missing fields of that root.
    missing: Vec<Option<Span>>,
    fields: BTreeMap<Place, Span>,
    origins: Vec<Origins>,
    pub reserved: BTreeSet<Place>,
}
fn expand_region_path(
    world: &World,
    ty: &Ty,
    path: Vec<usize>,
    inputs: &crate::resolve::Regions,
    out: &mut Vec<(Vec<usize>, bool)>,
    active: &mut BTreeSet<Ty>,
    budget: &mut usize,
) {
    if *budget == 0 || path.len() > 64 || !world.has_ref(ty) {
        return;
    }
    *budget -= 1;
    let has_deeper = |p: &[usize]| inputs.keys().any(|k| k.len() > p.len() && k.starts_with(p));
    match ty {
        Ty::Ref(m, inner) => {
            out.push((path.clone(), *m));
            let mut next = path;
            next.push(crate::resolve::DEREF_STEP);
            if world.has_ref(inner) && !has_deeper(&next) && !inputs.contains_key(&next) {
                expand_region_path(world, inner, next, inputs, out, active, budget);
            }
        }
        Ty::Param(_) => out.push((path, false)),
        Ty::Adt(name, args) if name == "Box" => {
            if let Some(inner) = args.first()
                && active.insert(ty.clone())
            {
                let mut next = path;
                next.push(crate::resolve::DEREF_STEP);
                expand_region_path(world, inner, next, inputs, out, active, budget);
                active.remove(ty);
            }
        }
        Ty::Adt(name, args) if name == "Vec" || name == "VecIntoIter" => {
            if let Some(inner) = args.first()
                && active.insert(ty.clone())
            {
                let mut next = path;
                next.push(usize::MAX);
                expand_region_path(world, inner, next, inputs, out, active, budget);
                active.remove(ty);
            }
        }
        Ty::Slice(inner) | Ty::Array(inner, _) => {
            let mut next = path;
            next.push(usize::MAX);
            expand_region_path(world, inner, next, inputs, out, active, budget);
        }
        Ty::Tuple(ts) => {
            for (i, field) in ts.iter().enumerate() {
                let mut next = path.clone();
                next.push(i);
                expand_region_path(world, field, next, inputs, out, active, budget);
            }
        }
        Ty::Closure(env) => {
            for (i, field) in env.fields.iter().enumerate() {
                let mut next = path.clone();
                next.push(i);
                expand_region_path(world, field, next, inputs, out, active, budget);
            }
        }
        Ty::Adt(..) if world.def(ty).is_some_and(|(d, _)| d.is_enum()) => {
            let count = world.def(ty).unwrap().0.variants.len();
            if active.insert(ty.clone()) {
                for v in 0..count {
                    for (i, field) in world.payload(ty, v).into_iter().enumerate() {
                        let mut next = path.clone();
                        next.push(v);
                        next.push(i);
                        expand_region_path(world, &field, next, inputs, out, active, budget);
                    }
                }
                active.remove(ty);
            }
        }
        Ty::Adt(..) if active.insert(ty.clone()) => {
            for (i, field) in world.fields(ty).into_iter().enumerate() {
                let mut next = path.clone();
                next.push(i);
                expand_region_path(world, &field, next, inputs, out, active, budget);
            }
            active.remove(ty);
        }
        _ => {}
    }
}

fn ty_at_region_path(world: &World, root: &Ty, path: &[usize]) -> Option<Ty> {
    let mut ty = root.clone();
    let mut i = 0;
    while i < path.len() {
        let step = path[i];
        i += 1;
        ty = match (&ty, step) {
            (Ty::Ref(_, inner), s) if s == crate::resolve::DEREF_STEP => inner.as_ref().clone(),
            (Ty::Adt(n, args), s) if n == "Box" && s == crate::resolve::DEREF_STEP => {
                args.first()?.clone()
            }
            (Ty::Adt(n, args), usize::MAX) if n == "Vec" || n == "VecIntoIter" => {
                args.first()?.clone()
            }
            (Ty::Slice(inner) | Ty::Array(inner, _), usize::MAX) => inner.as_ref().clone(),
            (Ty::Adt(..), v) if world.def(&ty).is_some_and(|(d, _)| d.is_enum()) => {
                let payloads = world.payload(&ty, v);
                let field = *path.get(i)?;
                i += 1;
                payloads.get(field)?.clone()
            }
            _ => world.fields(&ty).get(step)?.clone(),
        };
    }
    Some(ty)
}

// Place orders by base first, then projection. A local is a valid vector
// index, so base + 1 is representable, even for the final local. Restricting
// searches to this interval preserves the first diagnostic witness.
fn local_places(base: Local) -> std::ops::Range<Place> {
    Place::new(base)..Place::new(base + 1)
}

impl State {
    pub fn new(world: &World, body: &Body, sig: &crate::resolve::Signature) -> Self {
        let mut state = Self {
            missing: body
                .locals
                .iter()
                .enumerate()
                .map(|(id, local)| (id >= body.args).then_some(local.span))
                .collect(),
            fields: BTreeMap::new(),
            origins: Vec::new(),
            reserved: BTreeSet::new(),
        };

        for (id, local) in body.locals.iter().take(body.args).enumerate() {
            if world.has_ref(&local.ty) {
                let inputs = &sig.inputs[id];
                for (path, life) in inputs {
                    // Even a static exclusive argument has its own loan
                    // identity. Reborrows must suspend its parent as usual.
                    let root = Root::Input(id, life.clone());
                    if let Some(sub_ty) = ty_at_region_path(world, &local.ty, path) {
                        let mut leaves = vec![];
                        let mut active = BTreeSet::new();
                        let mut budget = 8192;
                        expand_region_path(
                            world,
                            &sub_ty,
                            path.clone(),
                            inputs,
                            &mut leaves,
                            &mut active,
                            &mut budget,
                        );
                        if !leaves.is_empty() {
                            for (leaf_path, mutable) in leaves {
                                let mut origin = Origin::new(root.clone(), mutable, id, local.span);
                                origin.stored = leaf_path.clone();
                                origin.target.path = leaf_path;
                                state.origins_mut(id).insert(origin);
                            }
                            continue;
                        }
                    }
                    let mutable = matches!(local.ty, Ty::Ref(true, _)) && path.is_empty();
                    let mut origin = Origin::new(root, mutable, id, local.span);
                    origin.stored = path.clone();
                    origin.target.path = path.clone();
                    state.origins_mut(id).insert(origin);
                }
            }
        }
        state
    }
    // Trailing empty slots are implicit. Reference-free paths never allocate
    // or copy an origins table, even at branches and loop joins.
    pub fn origins(&self, id: Local) -> &Origins {
        static EMPTY: Origins = Origins::new();
        self.origins.get(id).unwrap_or(&EMPTY)
    }

    pub fn origins_mut(&mut self, id: Local) -> &mut Origins {
        if id >= self.origins.len() {
            self.origins.resize_with(id + 1, Origins::new);
        }
        &mut self.origins[id]
    }

    pub fn set_origins(&mut self, id: Local, origins: Origins) {
        if !origins.is_empty() || id < self.origins.len() {
            *self.origins_mut(id) = origins;
        }
    }

    /// A future read through &container can observe a reference stored in the
    /// container even when its binding has no remaining direct uses. Follow the
    /// loan graph transitively. The visited set also handles loop back-edges.
    pub fn reachable_loans<'a>(&self, live: &'a Live) -> std::borrow::Cow<'a, Live> {
        // The common case is already closed. A slot must have an origin
        // *before* the instruction, even if that instruction later adds one.
        if live.keys().all(|(id, _)| {
            let origins = self.origins(*id);
            !origins.is_empty() && origins.iter().all(|origin| {
                !matches!(origin.target.root, Root::Owner(owner) if !self.origins(owner).is_empty())
            })
        }) {
            return std::borrow::Cow::Borrowed(live);
        }
        let mut seen = Live::new();
        let mut todo: Vec<_> = live
            .iter()
            .filter(|((id, _), _)| !self.origins(*id).is_empty())
            .map(|(key, &span)| (key.clone(), span))
            .collect();
        while let Some((key, span)) = todo.pop() {
            if seen.contains_key(&key) {
                continue;
            }
            let (id, path) = &key;
            for origin in self.origins(*id) {
                if !related(path, &origin.stored) {
                    continue;
                }
                if let Root::Owner(owner) = origin.target.root
                    && !self.origins(owner).is_empty()
                {
                    todo.push(((owner, vec![]), span));
                }
            }
            seen.insert(key, span);
        }
        std::borrow::Cow::Owned(seen)
    }

    pub fn merge(&mut self, other: &Self) -> bool {
        let mut changed = false;
        for (out, more) in self.missing.iter_mut().zip(&other.missing) {
            if out.is_none() && more.is_some() {
                *out = *more;
                changed = true
            }
        }
        for (p, &span) in &other.fields {
            if !self.fields.contains_key(p) {
                self.fields.insert(p.clone(), span);
                changed = true
            }
        }
        for (id, more) in other.origins.iter().enumerate() {
            if more.is_empty() {
                continue;
            }
            let out = self.origins_mut(id);
            let size = out.len();
            out.extend(more.iter().cloned());
            changed |= size != out.len();
        }
        let size = self.reserved.len();
        self.reserved.extend(other.reserved.iter().cloned());
        changed || size != self.reserved.len()
    }
    pub fn mark_missing(&mut self, p: &Place, span: Span) {
        if p.path.is_empty() {
            self.missing[p.base] = Some(span);
        } else {
            self.fields.insert(p.clone(), span);
        }
    }

    // A missing root precedes every descendant in Place order and matches
    // both whole/partial overlap and prefix tests.
    pub fn first_missing(&self, id: Local, test: impl Fn(&Place) -> bool) -> Option<Span> {
        self.missing[id].or_else(|| {
            if self.fields.is_empty() {
                return None;
            }
            self.fields
                .range(local_places(id))
                .find(|(p, _)| test(p))
                .map(|(_, &span)| span)
        })
    }

    pub fn mark_init(&mut self, world: &World, body: &Body, p: &Place) {
        if p.path.is_empty() {
            self.missing[p.base] = None;
            if !self.fields.is_empty() {
                self.fields
                    .extract_if(local_places(p.base), |_, _| true)
                    .for_each(drop);
            }
            return;
        }
        if !p.path.iter().all(|x| matches!(x, Projection::Field(_))) {
            return;
        }
        // Split missing parents into sibling paths before initializing just one field.
        let mut parent = Place::new(p.base);
        for proj in &p.path {
            let moved = if parent.path.is_empty() {
                self.missing[p.base].take()
            } else {
                self.fields.remove(&parent)
            };
            if let Some(span) = moved {
                let count = world.fields(&world.place_ty(body, &parent)).len();
                for index in 0..count {
                    self.fields
                        .insert(parent.clone().project(Projection::Field(index)), span);
                }
            }
            parent.path.push(proj.clone());
        }
        self.fields
            .extract_if(local_places(p.base), |other, _| prefix(p, other))
            .for_each(drop);
    }
}
pub(super) fn prefix(a: &Place, b: &Place) -> bool {
    a.base == b.base && b.path.starts_with(&a.path)
}
pub(super) fn overlaps(a: &Place, b: &Place) -> bool {
    a.base == b.base
        && a.path
            .iter()
            .zip(&b.path)
            .all(|(x, y)| matches!((x, y), (Projection::Index(_), Projection::Index(_))) || x == y)
}
