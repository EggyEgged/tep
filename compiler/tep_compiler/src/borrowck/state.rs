use super::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Root {
    Owner(Local),
    Input(Local, String),
    Static,
    Raw,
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
    pub missing: BTreeMap<Place, Span>,
    pub origins: Vec<Origins>,
    pub reserved: BTreeSet<Place>,
}
impl State {
    pub fn new(world: &World, body: &Body, sig: &crate::resolve::Signature) -> Self {
        let mut state = Self {
            missing: BTreeMap::new(),
            origins: vec![Origins::new(); body.locals.len()],
            reserved: BTreeSet::new(),
        };

        for (id, local) in body.locals.iter().enumerate() {
            if id >= body.args {
                state.missing.insert(Place::new(id), local.span);
            } else if world.has_ref(&local.ty) {
                for (path, life) in &sig.inputs[id] {
                    let root = if life == "'static" {
                        Root::Static
                    } else {
                        Root::Input(id, life.clone())
                    };
                    let mutable = if life.starts_with('#') {
                        false
                    } else if let Some(&i) = path.first() {
                        matches!(world.fields(&local.ty).get(i), Some(Ty::Ref(true, _)))
                    } else {
                        matches!(local.ty, Ty::Ref(true, _))
                    };
                    let mut origin = Origin::new(root, mutable, id, local.span);
                    origin.stored = path.clone();
                    origin.target.path = path.clone();
                    state.origins[id].insert(origin);
                }
            }
        }
        state
    }
    /// A future read through &container can observe a reference stored in the
    /// container even when its binding has no remaining direct uses. Follow the
    /// loan graph transitively. The visited set also handles loop back-edges.
    pub fn reachable_loans(&self, live: &Live) -> Live {
        let mut seen = Live::new();
        let mut todo: Vec<_> = live
            .iter()
            .filter(|((id, _), _)| !self.origins[*id].is_empty())
            .map(|(key, &span)| (key.clone(), span))
            .collect();
        while let Some((key, span)) = todo.pop() {
            if seen.contains_key(&key) {
                continue;
            }
            let (id, path) = &key;
            for origin in &self.origins[*id] {
                if !related(path, &origin.stored) {
                    continue;
                }
                if let Root::Owner(owner) = origin.target.root
                    && !self.origins[owner].is_empty()
                {
                    todo.push(((owner, vec![]), span));
                }
            }
            seen.insert(key, span);
        }
        seen
    }

    pub fn merge(&mut self, other: &Self) -> bool {
        let mut changed = false;
        for (p, &span) in &other.missing {
            if !self.missing.contains_key(p) {
                self.missing.insert(p.clone(), span);
                changed = true
            }
        }
        for (out, more) in self.origins.iter_mut().zip(&other.origins) {
            let size = out.len();
            out.extend(more.iter().cloned());
            changed |= size != out.len();
        }
        let size = self.reserved.len();
        self.reserved.extend(other.reserved.iter().cloned());
        changed || size != self.reserved.len()
    }
    pub fn mark_init(&mut self, world: &World, body: &Body, p: &Place) {
        if p.path.is_empty() {
            self.missing.retain(|other, _| other.base != p.base);
            return;
        }
        if !p.path.iter().all(|x| matches!(x, Projection::Field(_))) {
            return;
        }
        // Split missing parents into sibling paths before initializing just one field.
        let mut parent = Place::new(p.base);
        for proj in &p.path {
            if let Some(span) = self.missing.remove(&parent) {
                let count = world.fields(&world.place_ty(body, &parent)).len();
                for index in 0..count {
                    self.missing
                        .insert(parent.clone().project(Projection::Field(index)), span);
                }
            }
            parent.path.push(proj.clone());
        }
        self.missing.retain(|other, _| !prefix(p, other));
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
