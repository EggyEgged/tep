//! Dynamic permissions are minted on execution, including every trip around a
//! loop. Only the locations of future uses are shared with the static analysis.
use super::*;
use memory::Part;
use std::{collections::BTreeSet, ops::Range};

#[derive(Debug)]
pub(super) struct Loan {
    at: Address,
    generation: usize,
    field_generation: usize,
    exclusive: bool,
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
// Walk ownership edges, including buffers inside records and active enum
// payloads. A corrupted graph may repeat an allocation ID or form a cycle.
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
        Value::Owner(id) if seen.insert(*id) => {
            if let Some(contents) = memory.get(id) {
                visit(contents, memory, seen, f)
            }
        }
        Value::Object(a, _) | Value::Slice(a, ..) | Value::Ref(a) => f(a),
        _ => {}
    }
}
impl Machine<'_> {
    pub(super) fn collect_live(&mut self, frame: Frame<'_>, pc: usize, index: usize) {
        let mut seen = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending = Vec::new();
        for (id, path) in self.liveness[&frame.body.name][pc][index].keys() {
            let Some(mut v) = self.memory.get(&(frame.base + id)) else {
                continue;
            };
            let ty = frame.body.ty(*id);
            if matches!(v, Value::Owner(_)) && !self.program.world.has_ref(ty) {
                continue;
            }
            // Skip inactive variants and uninitialized siblings. If the
            // representation is indirect, conservatively visit its owner.
            for &i in path {
                v = match v {
                    Value::Fields(xs) if i < xs.len() => &xs[i],
                    Value::Enum(tag, payload) if *tag == i => payload,
                    _ => break,
                };
            }
            let follow = !matches!(ty, Ty::Ref(_, inner) if !self.program.world.has_ref(inner));
            visit(v, &self.memory, &mut seen, &mut |a| {
                pending.push((a.clone(), follow))
            });
        }
        // A live &&T keeps the inner permission alive even when its slot
        // has no direct uses. Traverse addresses rather than static origins.
        while let Some((addr, follow)) = pending.pop() {
            if let Some(source) = self.snapshots.get(&addr.root)
                && let Some(p) = &source.permission
            {
                self.active.push(p.clone())
            }
            if let Some(p) = &addr.permission {
                self.active.push(p.clone())
            }
            if follow
                && visited.insert((addr.root, addr.path.clone()))
                && let Ok(v) = self.get(&addr, Span::default())
            {
                visit(v, &self.memory, &mut seen, &mut |a| {
                    pending.push((a.clone(), true))
                });
            }
        }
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
        if source.permission.is_none() && !self.snapshots.contains_key(&source.root) {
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
    pub(super) fn validate(&self, at: &Address, span: Span) -> DResult<()> {
        if let Some(source) = self.snapshots.get(&at.root)
            && let Some(p) = &source.permission
            && (!self.memory.contains_key(&source.root)
                || p.field_generation != self.field_generation(&p.at)
                || p.generation != *self.generations.get(&source.root).unwrap_or(&0))
        {
            return Err(failure(span, "stale text view").label(p.span, "borrowed here"));
        }
        if let Some(p) = &at.permission
            && (!self.memory.contains_key(&at.root)
                || p.field_generation != self.field_generation(&p.at)
                || p.generation != *self.generations.get(&at.root).unwrap_or(&0))
        {
            return Err(
                failure(span, "stale view of destroyed or reallocated storage")
                    .label(p.span, "view created here"),
            );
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
        &self,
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
        if write && at.permission.as_ref().is_some_and(|p| !p.exclusive) {
            return Err(failure(span, "write through a shared loan"));
        }
        'loans: for loan in &self.active {
            if !(write || loan.exclusive) || !loan.overlaps(at, range) {
                continue;
            }
            let mut parent = &at.permission;
            while let Some(p) = parent {
                if Rc::ptr_eq(p, loan) {
                    continue 'loans;
                }
                parent = &p.at.permission;
            }
            return Err(failure(span, "access conflicts with an active loan")
                .label(loan.span, "loan created here"));
        }
        Ok(())
    }
    pub(super) fn loan(
        &self,
        mut at: Address,
        exclusive: bool,
        range: Option<Range<usize>>,
        span: Span,
    ) -> DResult<Address> {
        self.access(&at, exclusive, range.as_ref(), span)?;
        if !self.get(&at, span)?.initialized() {
            return Err(failure(span, "borrow of uninitialized storage"));
        }
        at.permission = Some(Rc::new(Loan {
            at: at.clone(),
            field_generation: self.field_generation(&at),
            generation: *self.generations.get(&at.root).unwrap_or(&0),
            exclusive,
            range,
            span,
        }));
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
            .min(isize::MAX as usize)
            .checked_div(stride)
            .unwrap_or(usize::MAX);
        if need > limit {
            return Ok(false);
        }
        let next = if stride == 0 {
            limit
        } else {
            cap.saturating_mul(2).min(limit).max(need)
        };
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
        assert!(
            vm.get(&stale.field(0), span)
                .unwrap_err()
                .message
                .contains("stale")
        );
        let fresh = vm.loan(root, false, None, span).unwrap();
        assert!(vm.get(&fresh, span).is_ok());
        vm.memory.remove(&id);
        assert!(
            vm.validate(&fresh, span)
                .unwrap_err()
                .message
                .contains("stale")
        );
    }
}
