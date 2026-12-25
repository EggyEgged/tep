//! Dynamic permissions are minted strictly forward during execution, including
//! every trip around a loop. The interpreter has no dependence on static liveness.
use super::*;
use memory::Part;
use std::{collections::BTreeSet, ops::Range};

#[derive(Debug)]
pub(super) struct Loan {
    id: u64,
    at: Address,
    generation: usize,
    field_generation: usize,
    pub(super) exclusive: bool,
    range: Option<Range<usize>>,
    span: Span,
}
impl Loan {
    // Disjointness from other live loans doesn't grant access outside this
    // loan. A child can narrow a slice or project one of its elements.
    fn permits(&self, at: &Address, range: Option<&Range<usize>>) -> bool {
        if self.at.root != at.root {
            return false;
        }
        let Some(tail) = at.path.strip_prefix(self.at.path.as_slice()) else {
            return false;
        };
        let Some(bounds) = &self.range else {
            return true;
        };
        match tail.first() {
            Some(Part::Field(i)) => bounds.contains(i),
            Some(Part::Variant(_)) => false,
            None => range.is_some_and(|r| {
                bounds.start <= r.start && r.start <= r.end && r.end <= bounds.end
            }),
        }
    }

    fn overlaps(&self, at: &Address, range: Option<&Range<usize>>) -> bool {
        if self.at.root != at.root {
            return false;
        }
        let a = &self.at.path;
        let b = &at.path;
        if a == b {
            if let (Some(l), Some(r)) = (&self.range, range) {
                return l.start < r.end && r.start < l.end;
            }
            return true;
        }
        if let Some(tail) = b.strip_prefix(a.as_slice()) {
            return !matches!((&self.range,tail.first()),(Some(bounds),Some(Part::Field(i))) if !bounds.contains(i));
        }
        if let Some(tail) = a.strip_prefix(b.as_slice()) {
            return !matches!((range,tail.first()),(Some(bounds),Some(Part::Field(i))) if !bounds.contains(i));
        }
        false
    }
}

pub(super) fn addresses_overlap(a: &Address, b: &Address, b_range: Option<&Range<usize>>) -> bool {
    if a.root != b.root {
        return false;
    }
    if a.path == b.path {
        return true;
    }
    if b.path.starts_with(a.path.as_slice()) {
        return true;
    }
    if let Some(tail) = a.path.strip_prefix(b.path.as_slice()) {
        return !matches!(
            (b_range, tail.first()),
            (Some(bounds), Some(Part::Field(i))) if !bounds.contains(i)
        );
    }
    false
}

// Walk ownership edges, including buffers inside records, boxed trait objects,
// consuming vector cursors, and active enum payloads.
fn visit<'a>(
    v: &'a Value,
    memory: &'a BTreeMap<usize, Value>,
    seen: &mut BTreeSet<usize>,
    f: &mut impl FnMut(&'a Address),
) {
    match v {
        Value::Fields(xs) => {
            for x in xs {
                visit(x, memory, seen, f)
            }
        }
        Value::Enum(_, v) => visit(v, memory, seen, f),
        Value::Owner(id) | Value::BoxObject(id, ..) if seen.insert(*id) => {
            if let Some(contents) = memory.get(id) {
                visit(contents, memory, seen, f)
            }
        }
        Value::VecIntoIter(id, start, end, _) if seen.insert(*id) => {
            if let Some(Value::Fields(xs)) = memory.get(id) {
                let lo = (*start).min(xs.len());
                let hi = (*end).min(xs.len());
                for x in &xs[lo..hi] {
                    visit(x, memory, seen, f);
                }
            }
        }
        Value::Object(a, _) | Value::Slice(a, ..) | Value::Ref(a) => f(a),
        _ => {}
    }
}

fn collect_owners(v: &Value, out: &mut Vec<usize>) {
    match v {
        Value::Fields(xs) => {
            for x in xs {
                collect_owners(x, out);
            }
        }
        Value::Enum(_, inner) => collect_owners(inner, out),
        Value::Owner(id) | Value::BoxObject(id, ..) | Value::VecIntoIter(id, ..) => out.push(*id),
        _ => {}
    }
}

fn in_ancestor_chain(mut parent: Option<&Rc<Loan>>, target: &Rc<Loan>) -> bool {
    let mut depth = 0;
    while let Some(p) = parent {
        depth += 1;
        if depth > 256 {
            return false;
        }
        if Rc::ptr_eq(p, target) {
            return true;
        }
        parent = p.at.permission.as_ref();
    }
    false
}

impl Machine<'_> {
    pub(super) fn protect(&mut self, args: &[Value]) {
        let mut ids = Vec::new();
        let mut seen = BTreeSet::new();
        let mut visited_addrs = BTreeSet::new();
        let mut pending = Vec::new();
        for arg in args {
            visit(arg, &self.memory, &mut seen, &mut |a| {
                pending.push(a.clone())
            });
        }
        while let Some(addr) = pending.pop() {
            let mut cur = addr.permission.as_ref();
            let mut depth = 0;
            while let Some(p) = cur {
                depth += 1;
                if depth > 256 {
                    break;
                }
                ids.push(p.id);
                if let Some(shared) = &p.at.outer_shared {
                    ids.push(shared.id);
                }
                cur = p.at.permission.as_ref();
            }
            if let Some(shared) = &addr.outer_shared {
                ids.push(shared.id);
            }
            let mut snap_root = addr.root;
            let mut snap_depth = 0;
            while let Some(source) = self.snapshots.get(&snap_root) {
                snap_depth += 1;
                if snap_depth > 96 {
                    break;
                }
                let mut scur = source.permission.as_ref();
                let mut d = 0;
                while let Some(p) = scur {
                    d += 1;
                    if d > 256 {
                        break;
                    }
                    ids.push(p.id);
                    scur = p.at.permission.as_ref();
                }
                if let Some(shared) = &source.outer_shared {
                    ids.push(shared.id);
                }
                snap_root = source.root;
            }
            if visited_addrs.insert((addr.root, addr.path.clone()))
                && let Ok(v) = self.get(&addr, Span::default())
            {
                visit(v, &self.memory, &mut seen, &mut |a| pending.push(a.clone()));
            }
        }
        self.protected.push(ids);
    }

    pub(super) fn is_protected(&self, id: u64) -> bool {
        self.protected.iter().any(|frame| frame.contains(&id))
    }

    pub(super) fn revoke_root_loans(&mut self, root: usize, span: Span) -> DResult<()> {
        let Some(existing) = self.loans.remove(&root) else {
            return Ok(());
        };
        for loan in &existing {
            if self.is_protected(loan.id) {
                let id = loan.id;
                let loan_span = loan.span;
                self.loans.insert(root, existing);
                let _ = id;
                return Err(failure(span, "access conflicts with an active loan")
                    .label(loan_span, "loan created here"));
            }
        }
        for loan in existing {
            self.revoked.insert(loan.id, span);
        }
        Ok(())
    }

    pub(super) fn revoke_moved_owners(&mut self, v: &Value, span: Span) -> DResult<()> {
        let mut owners = Vec::new();
        collect_owners(v, &mut owners);
        for id in owners {
            self.revoke_root_loans(id, span)?;
        }
        Ok(())
    }

    // Scratch images of literal text have no dynamic owner. For owned
    // strings carry the original permission across repeated slicing and trim.
    pub(super) fn remember(&mut self, id: usize, source: Address) {
        let owner = self.snapshots.get(&source.root).cloned().unwrap_or(source);
        self.snapshots.insert(id, owner);
    }
    pub(super) fn text_view(&mut self, at: Address, text: String, span: Span) -> DResult<Value> {
        let source = self.follow(at, span)?;
        let value = Value::Scalar(Constant::Text(text));
        if source.permission.is_none()
            && source.outer_shared.is_none()
            && !self.snapshots.contains_key(&source.root)
        {
            return Ok(value);
        }
        let id = self.allocate(value);
        self.remember(id, source);
        Ok(Value::Ref(Address::new(id)))
    }
    // A field move ends this storage incarnation even if exactly the
    // same slot is reinitialized. A sibling's incarnation is independent.
    pub(super) fn retire(&mut self, at: &Address) {
        if at.path.is_empty() {
            self.invalidate(at.root);
        } else if !self.cursors.contains_key(&at.root) {
            *self
                .moved_fields
                .entry(at.root)
                .or_default()
                .entry(at.path.clone())
                .or_default() += 1;
        }
    }
    fn field_generation(&self, at: &Address) -> usize {
        let Some(fields) = self.moved_fields.get(&at.root) else {
            return 0;
        };
        fields
            .iter()
            .filter(|(path, _)| path.starts_with(&at.path) || at.path.starts_with(path))
            .map(|(_, n)| n)
            .sum()
    }
    pub(super) fn invalidate(&mut self, id: usize) {
        self.moved_fields.remove(&id);
        *self.generations.entry(id).or_default() += 1;
    }

    fn validate_chain(&self, start: &Rc<Loan>, span: Span, text: bool) -> DResult<()> {
        let mut stack = vec![Rc::clone(start)];
        let mut seen = BTreeSet::new();
        let mut steps = 0;
        while let Some(p) = stack.pop() {
            if !seen.insert(p.id) {
                continue;
            }
            steps += 1;
            if steps > 256 {
                return Err(failure(span, "stale view: permission chain too deep")
                    .label(p.span, "view created here"));
            }
            if let Some(&rev_span) = self.revoked.get(&p.id) {
                let msg = if text {
                    "stale text view invalidated by active loan conflict"
                } else {
                    "active loan was invalidated by a conflicting access"
                };
                return Err(failure(span, msg)
                    .label(p.span, "loan created here")
                    .label(rev_span, "invalidated here"));
            }
            if !self.memory.contains_key(&p.at.root)
                || p.field_generation != self.field_generation(&p.at)
                || p.generation != *self.generations.get(&p.at.root).unwrap_or(&0)
            {
                let msg = if text {
                    "stale text view"
                } else {
                    "stale view of destroyed or reallocated storage"
                };
                let label = if text {
                    "borrowed here"
                } else {
                    "view created here"
                };
                return Err(failure(span, msg).label(p.span, label));
            }
            if let Some(parent) = &p.at.permission {
                stack.push(Rc::clone(parent));
            }
            if let Some(shared) = &p.at.outer_shared {
                stack.push(Rc::clone(shared));
            }
        }
        Ok(())
    }

    pub(super) fn validate(&self, at: &Address, span: Span) -> DResult<()> {
        let mut cur_root = at.root;
        let mut depth = 0;
        while let Some(source) = self.snapshots.get(&cur_root) {
            depth += 1;
            if depth > 96 {
                return Err(failure(span, "stale text view: snapshot cycle"));
            }
            if let Some(shared) = &source.outer_shared {
                self.validate_chain(shared, span, true)?;
            }
            if let Some(p) = &source.permission {
                self.validate_chain(p, span, true)?;
            }
            if !self.memory.contains_key(&source.root) {
                return Err(failure(span, "stale text view"));
            }
            cur_root = source.root;
        }
        if let Some(shared) = &at.outer_shared {
            self.validate_chain(shared, span, false)?;
        }
        if let Some(p) = &at.permission {
            self.validate_chain(p, span, false)?;
        }
        Ok(())
    }
    pub(super) fn validate_value(&self, v: &Value, span: Span) -> DResult<()> {
        let mut check = Ok(());
        visit(v, &self.memory, &mut BTreeSet::new(), &mut |a| {
            if check.is_ok() {
                check = self.validate(a, span)
            }
        });
        check
    }
    pub(super) fn access(
        &mut self,
        at: &Address,
        write: bool,
        range: Option<&Range<usize>>,
        span: Span,
    ) -> DResult<()> {
        self.validate(at, span)?;
        if let Some(parent) = &at.permission
            && !parent.permits(at, range)
        {
            return Err(failure(span, "access outside the borrowed region")
                .label(parent.span, "parent borrow created here"));
        }
        if write {
            if let Some(outer) = &at.outer_shared {
                return Err(failure(span, "write through a shared loan")
                    .label(outer.span, "shared borrow created here"));
            }
            if let Some(p) = &at.permission
                && !p.exclusive
            {
                return Err(failure(span, "write through a shared loan")
                    .label(p.span, "shared borrow created here"));
            }
            for frame in &self.reserved {
                for (_, _, res_addr, res_span) in frame {
                    if addresses_overlap(res_addr, at, range) {
                        return Err(failure(
                            span,
                            "write to reserved destination conflicts with an active loan",
                        )
                        .label(*res_span, "destination reserved here"));
                    }
                }
            }
        }
        let mut to_revoke = Vec::new();
        if let Some(loans) = self.loans.get(&at.root) {
            for loan in loans {
                if !(write || loan.exclusive) || !loan.overlaps(at, range) {
                    continue;
                }
                if in_ancestor_chain(at.permission.as_ref(), loan) {
                    continue;
                }
                if self.is_protected(loan.id) {
                    return Err(failure(span, "access conflicts with an active loan")
                        .label(loan.span, "loan created here"));
                }
                to_revoke.push(loan.id);
            }
        }
        if !to_revoke.is_empty() {
            if let Some(loans) = self.loans.get_mut(&at.root) {
                loans.retain(|l| !to_revoke.contains(&l.id));
            }
            for id in to_revoke {
                self.revoked.insert(id, span);
            }
        }
        Ok(())
    }
    pub(super) fn loan(
        &mut self,
        mut at: Address,
        exclusive: bool,
        range: Option<Range<usize>>,
        span: Span,
    ) -> DResult<Address> {
        self.access(&at, exclusive, range.as_ref(), span)?;
        if !self.get(&at, span)?.initialized() {
            return Err(failure(span, "borrow of uninitialized storage"));
        }
        let id = self.next_loan;
        self.next_loan += 1;
        let root = at.root;
        let rc = Rc::new(Loan {
            id,
            at: at.clone(),
            field_generation: self.field_generation(&at),
            generation: *self.generations.get(&at.root).unwrap_or(&0),
            exclusive,
            range,
            span,
        });
        self.loans.entry(root).or_default().push(Rc::clone(&rc));
        at.permission = Some(rc);
        Ok(at)
    }
    pub(super) fn grow(
        &mut self,
        at: &Address,
        extra: usize,
        stride: usize,
        span: Span,
    ) -> DResult<bool> {
        let (_, _, len) = self.sequence(at.clone(), span)?;
        let cap = self.capacity[&at.root];
        let Some(need) = len.checked_add(extra) else {
            return Ok(false);
        };
        if need <= cap {
            return Ok(true);
        }
        let limit = self
            .buffer_limit
            .min(self.program.world.config.target.max_object_size() as usize)
            .checked_div(stride)
            .unwrap_or((self.program.world.config.target.max_object_size() * 2 + 1) as usize);
        if need > limit {
            return Ok(false);
        }
        let next = if stride == 0 {
            limit
        } else {
            cap.saturating_mul(2).min(limit).max(need)
        };
        self.revoke_root_loans(at.root, span)?;
        self.capacity.insert(at.root, next);
        self.invalidate(at.root);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tep_frontend::{Source, parser::frontend};
    fn test_program() -> Program {
        let (module, errors) = frontend(&Source::new(0, "test.tep", "fn main():\n    pass"));
        assert!(errors.is_empty());
        crate::check(module, crate::Config::default()).unwrap()
    }
    #[test]
    fn child_access_cannot_widen_its_parent_even_without_a_live_sibling() {
        let program = test_program();
        let mut vm = Machine::new(&program, 1000, usize::MAX);
        let span = Span::default();
        let id = vm.allocate(Value::Fields(vec![Value::Scalar(Constant::Int(1)); 4]));
        let middle = vm.loan(Address::new(id), true, Some(1..3), span).unwrap();
        vm.loan(middle.clone(), true, Some(3..3), span).unwrap();
        vm.access(&middle.clone().field(1), true, None, span)
            .unwrap();
        for range in [None, Some(0..2), Some(2..4), Some(4..4)] {
            let err = vm.loan(middle.clone(), false, range, span).unwrap_err();
            assert!(err.message.contains("outside the borrowed region"));
        }
        for index in [0, 3] {
            let err = vm
                .access(&middle.clone().field(index), true, None, span)
                .unwrap_err();
            assert!(err.message.contains("outside the borrowed region"));
        }
        let child = vm.loan(middle.field(2), false, None, span).unwrap();
        let mut forged = child.clone();
        forged.path = vec![Part::Field(1)];
        assert!(vm.access(&forged, false, None, span).is_err());
        assert!(vm.access(&child, true, None, span).is_err());
    }
    #[test]
    fn moving_and_restoring_one_field_retires_only_overlapping_views() {
        let program = test_program();
        let mut vm = Machine::new(&program, 1000, usize::MAX);
        let span = Span::default();
        let a = vm.owned(Value::Scalar(Constant::Text("a".into())));
        let b = vm.owned(Value::Scalar(Constant::Text("b".into())));
        let root = Address::new(vm.allocate(Value::Fields(vec![a, b])));
        let first = root.clone().field(0);
        let view = vm.loan(first.clone(), false, None, span).unwrap();
        let sibling = vm.loan(root.clone().field(1), false, None, span).unwrap();
        let whole = vm.loan(root.clone(), false, None, span).unwrap();
        let saved = vm.read(&first, &Ty::string(), span).unwrap();
        *vm.slot(&first, span).unwrap() = saved;
        assert!(vm.validate(&view, span).is_err());
        assert!(vm.validate(&whole, span).is_err());
        vm.validate(&sibling, span).unwrap();
        let fresh = vm.loan(first, false, None, span).unwrap();
        vm.invalidate(root.root);
        assert!(vm.validate(&fresh, span).is_err());
    }

    #[test]
    fn stale_permission_even_if_logical_address_is_reused() {
        let program = test_program();
        let mut vm = Machine::new(&program, 1000, usize::MAX);
        let span = Span::default();
        let Value::Owner(id) = vm.owned(Value::Fields(vec![Value::Scalar(Constant::Int(1))]))
        else {
            panic!()
        };
        let root = Address::new(id);
        let stale = vm.loan(root.clone(), false, Some(0..1), span).unwrap();
        assert!(vm.grow(&root, 1, 4, span).unwrap());
        assert!(vm.get(&stale.field(0), span).is_err());
        let fresh = vm.loan(root, false, None, span).unwrap();
        assert!(vm.get(&fresh, span).is_ok());
        vm.memory.remove(&id);
        vm.loans.remove(&id);
        assert!(
            vm.validate(&fresh, span)
                .unwrap_err()
                .message
                .contains("stale")
        );
    }
}
