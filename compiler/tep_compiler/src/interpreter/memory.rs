//! Abstract addresses contain a never-reused storage ID, not a host pointer.
//! A missing allocation, missing field or inactive discriminant is an oracle error.
use super::*;

#[derive(Clone, Debug)]
pub(super) enum Value {
    Empty,
    Function(String),
    Object(Address, Vec<String>),
    BoxObject(usize, Ty, Vec<String>),
    VecIntoIter(usize, usize, usize, usize),
    Scalar(Constant),
    Raw { base: usize, offset: usize },
    Fields(Vec<Value>),
    Enum(usize, Box<Value>),
    Owner(usize),
    Ref(Address),
    Slice(Address, usize, usize),
}
impl Value {
    pub fn variant(tag: usize, fields: Vec<Self>) -> Self {
        Self::Enum(tag, Box::new(Self::Fields(fields)))
    }
    pub fn tag(&self, span: Span) -> DResult<usize> {
        if let Self::Enum(tag, _) = self {
            Ok(*tag)
        } else {
            Err(failure(span, "expected an initialized enum"))
        }
    }
    pub fn initialized(&self) -> bool {
        match self {
            Self::Empty => false,
            Self::Enum(_, inner) => inner.initialized(),
            Self::Fields(xs) => xs.iter().all(Self::initialized),
            _ => true,
        }
    }
    pub fn number(&self, span: Span) -> DResult<usize> {
        if let Self::Scalar(Constant::Int(n)) = self {
            usize::try_from(*n).map_err(|_| failure(span, "index exceeds usize"))
        } else {
            Err(failure(span, "invalid sequence index"))
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Part {
    Field(usize),
    Variant(usize),
}
#[derive(Clone, Debug)]
pub(super) struct Address {
    pub root: usize,
    pub path: Vec<Part>,
    pub permission: Option<Rc<Loan>>,
    pub outer_shared: Option<Rc<Loan>>,
}
impl Address {
    pub fn new(root: usize) -> Self {
        Self {
            root,
            path: vec![],
            permission: None,
            outer_shared: None,
        }
    }
    pub fn field(mut self, i: usize) -> Self {
        self.path.push(Part::Field(i));
        self
    }
    pub fn variant(mut self, i: usize) -> Self {
        self.path.push(Part::Variant(i));
        self
    }
}

pub(super) fn propagate_shared(outer: &Address, mut inner: Address) -> Address {
    if let Some(shared) = outer
        .outer_shared
        .clone()
        .or_else(|| outer.permission.clone().filter(|p| !p.exclusive))
        && inner.outer_shared.is_none()
    {
        inner.outer_shared = Some(shared);
    }
    inner
}

impl Machine<'_> {
    pub(super) fn free_root(&mut self, id: usize) -> Option<Value> {
        self.loans.remove(&id);
        self.moved_fields.remove(&id);
        self.capacity.remove(&id);
        self.memory.remove(&id)
    }
    pub(super) fn allocate(&mut self, value: Value) -> usize {
        let id = self.next;
        self.next += 1;
        self.memory.insert(id, value);
        id
    }
    pub(super) fn owned(&mut self, value: Value) -> Value {
        self.output.allocations += 1;
        let cap = match &value {
            Value::Fields(v) => v.len(),
            Value::Scalar(Constant::Text(s)) => s.len(),
            _ => 0,
        };
        let id = self.allocate(value);
        self.capacity.insert(id, cap);
        Value::Owner(id)
    }
    pub(super) fn get(&self, at: &Address, span: Span) -> DResult<&Value> {
        self.validate(at, span)?;
        let mut value = self
            .memory
            .get(&at.root)
            .ok_or_else(|| failure(span, "use of expired storage"))?;
        for part in &at.path {
            value = match (value, part) {
                (Value::Fields(values), Part::Field(i)) => values
                    .get(*i)
                    .ok_or_else(|| failure(span, "index out of bounds"))?,
                (Value::Enum(tag, payload), Part::Variant(i)) if tag == i => payload,
                _ => return Err(failure(span, "projection of an inactive or moved value")),
            };
        }
        Ok(value)
    }
    pub(super) fn slot(&mut self, at: &Address, span: Span) -> DResult<&mut Value> {
        self.validate(at, span)?;
        let mut value = self
            .memory
            .get_mut(&at.root)
            .ok_or_else(|| failure(span, "write to expired storage"))?;
        for part in &at.path {
            value = match (value, part) {
                (Value::Fields(values), Part::Field(i)) => values
                    .get_mut(*i)
                    .ok_or_else(|| failure(span, "index out of bounds"))?,
                (Value::Enum(tag, payload), Part::Variant(i)) if tag == i => payload,
                _ => return Err(failure(span, "invalid write projection")),
            };
        }
        Ok(value)
    }
    pub(super) fn read(&mut self, at: &Address, ty: &Ty, span: Span) -> DResult<Value> {
        let copy = self.program.world.copy(ty);
        if !copy && (at.permission.is_some() || at.outer_shared.is_some()) {
            return Err(failure(span, "cannot move through a borrow"));
        }
        self.access(at, !copy, None, span)?;
        self.validate_value(self.get(at, span)?, span)?;
        let value = self.slot(at, span)?;
        if !value.initialized() {
            return Err(failure(span, "read of moved or uninitialized storage"));
        }
        Ok(if copy {
            value.clone()
        } else {
            let moved = std::mem::replace(value, Value::Empty);
            self.retire(at);
            self.revoke_moved_owners(&moved, span)?;
            moved
        })
    }
    pub(super) fn take_element(&mut self, at: &Address, ty: &Ty, span: Span) -> DResult<Value> {
        let copy = self.program.world.copy(ty);
        self.access(at, !copy, None, span)?;
        self.validate_value(self.get(at, span)?, span)?;
        let value = self.slot(at, span)?;
        if !value.initialized() {
            return Err(failure(span, "read of moved or uninitialized storage"));
        }
        Ok(if copy {
            value.clone()
        } else {
            let moved = std::mem::replace(value, Value::Empty);
            self.retire(at);
            self.revoke_moved_owners(&moved, span)?;
            moved
        })
    }
    pub(super) fn follow(&self, mut at: Address, span: Span) -> DResult<Address> {
        for _ in 0..96 {
            match self.get(&at, span)? {
                Value::Ref(addr) => at = propagate_shared(&at, addr.clone()),
                Value::Owner(root) | Value::BoxObject(root, ..) => {
                    at = propagate_shared(&at, Address::new(*root))
                }
                Value::Empty => return Err(failure(span, "uninitialized referent")),
                _ => return Ok(at),
            }
        }
        Err(failure(span, "unbounded oracle indirection"))
    }
    pub(super) fn scalar(&self, at: Address, span: Span) -> DResult<&Constant> {
        let at = self.follow(at, span)?;
        match self.get(&at, span)? {
            Value::Scalar(v) => Ok(v),
            _ => Err(Diagnostic::unsupported(span, "a non-scalar oracle operand")),
        }
    }
    pub(super) fn sequence(&self, at: Address, span: Span) -> DResult<(Address, usize, usize)> {
        let at = self.follow(at, span)?;
        match self.get(&at, span)? {
            Value::Fields(xs) => Ok((at, 0, xs.len())),
            Value::Scalar(Constant::Text(text)) => Ok((at, 0, text.len())),
            Value::Slice(base, start, len) => {
                self.validate(base, span)?;
                Ok((base.clone(), *start, *len))
            }
            _ => Err(failure(span, "expected an initialized sequence")),
        }
    }
    pub(super) fn place_ty_checked(&self, body: &Body, p: &Place, span: Span) -> DResult<Ty> {
        let mut ty = body
            .locals
            .get(p.base)
            .ok_or_else(|| failure(span, "invalid local index"))?
            .ty
            .clone();
        let world = &self.program.world;
        for proj in &p.path {
            ty = match proj {
                Projection::Deref => match &ty {
                    Ty::Ref(_, t) | Ty::Raw(_, t) => (**t).clone(),
                    Ty::Adt(n, args) if n == "Box" && args.len() == 1 => args[0].clone(),
                    _ => return Err(failure(span, "invalid dereference projection")),
                },
                Projection::Field(i) => world
                    .fields(&ty)
                    .get(*i)
                    .ok_or_else(|| failure(span, "field projection out of bounds"))?
                    .clone(),
                Projection::Variant(i) => {
                    let Some((def, _)) = world.def(&ty) else {
                        return Err(failure(span, "variant projection on non-enum"));
                    };
                    if !def.is_enum() || *i >= def.variants.len() {
                        return Err(failure(span, "variant projection out of bounds"));
                    }
                    Ty::tuple(world.payload(&ty, *i))
                }
                Projection::Index(local) => {
                    if *local >= body.locals.len() {
                        return Err(failure(span, "invalid index local"));
                    }
                    ty.sequence_item()
                        .ok_or_else(|| failure(span, "index projection on non-sequence"))?
                        .clone()
                }
            };
        }
        Ok(ty)
    }
    pub(super) fn address(
        &self,
        base: usize,
        body: &Body,
        p: &Place,
        span: Span,
    ) -> DResult<Address> {
        if p.base >= body.locals.len() {
            return Err(failure(span, "invalid local index"));
        }
        let mut at = Address::new(base + p.base);
        let mut path = p.path.as_slice();
        if matches!(path.last(), Some(Projection::Field(_))) {
            self.place_ty_checked(body, p, span)?;
            if self
                .program
                .world
                .record_field(body, p)
                .is_some_and(|(d, _)| d.storage.overlaps())
            {
                path = &path[..path.len() - 1];
            }
        }
        for part in path {
            at = match part {
                Projection::Field(i) => at.field(*i),
                Projection::Variant(i) => at.variant(*i),
                Projection::Index(local) => {
                    if *local >= body.locals.len() {
                        return Err(failure(span, "invalid index local"));
                    }
                    let i = self.get(&Address::new(base + local), span)?.number(span)?;
                    let (start, lo, len) = self.sequence(at, span)?;
                    if i >= len {
                        return Err(failure(span, "index out of bounds"));
                    }
                    start.field(lo + i)
                }
                Projection::Deref => match self.get(&at, span)? {
                    Value::Ref(target) => propagate_shared(&at, target.clone()),
                    Value::Owner(root) => propagate_shared(&at, Address::new(*root)),
                    Value::BoxObject(..)
                    | Value::Object(..)
                    | Value::Slice(..)
                    | Value::Scalar(Constant::Text(_)) => at,
                    _ => return Err(failure(span, "invalid dereference")),
                },
            };
        }
        Ok(at)
    }
    pub(super) fn destroy(
        &mut self,
        at: Address,
        ty: &Ty,
        depth: usize,
        span: Span,
    ) -> DResult<()> {
        let world = &self.program.world;
        if !world.needs_drop(ty) {
            return Ok(());
        }
        self.charge(1, span)?;
        self.access(&at, true, None, span)?;
        if !self.get(&at, span)?.initialized() {
            return Err(failure(span, "drop of moved or uninitialized storage"));
        }
        if let Some((def, _)) = world.def(ty)
            && let Some(dtor) = &def.destructor
        {
            self.output.destructors.push(dtor.clone());
            self.invoke(dtor, vec![Value::Ref(at.clone())], depth + 1, span)?;
        }
        match ty {
            Ty::Adt(name, params)
                if name == "Box" && matches!(params.first(), Some(Ty::Dyn(_))) =>
            {
                let Value::BoxObject(id, concrete_ty, _) = self.get(&at, span)?.clone() else {
                    return Err(failure(span, "missing boxed trait object identity"));
                };
                self.destroy(Address::new(id), &concrete_ty, depth, span)?;
                self.revoke_root_loans(id, span)?;
                if self.free_root(id).is_none() {
                    return Err(failure(span, "allocation already freed"));
                }
                self.output.frees += 1;
            }
            Ty::Adt(name, params) if name == "VecIntoIter" => {
                let Value::VecIntoIter(id, start, end, _) = *self.get(&at, span)? else {
                    return Err(failure(span, "missing vector iterator identity"));
                };
                let root = Address::new(id);
                if world.needs_drop(&params[0]) {
                    for i in start..end {
                        self.destroy(root.clone().field(i), &params[0], depth, span)?;
                    }
                }
                self.revoke_root_loans(id, span)?;
                if self.free_root(id).is_none() {
                    return Err(failure(span, "allocation already freed"));
                }
                self.output.frees += 1;
            }
            Ty::Adt(name, params) if name == "Box" || ty.is_buffer() => {
                let Value::Owner(id) = *self.get(&at, span)? else {
                    return Err(failure(span, "missing allocation identity"));
                };
                let root = Address::new(id);
                let start = self.cursors.remove(&id).unwrap_or(0);
                if name == "Box" {
                    self.destroy(root, &params[0], depth, span)?;
                } else if name == "Vec" && world.needs_drop(&params[0]) {
                    let (_, _, len) = self.sequence(root.clone(), span)?;
                    for i in start..len {
                        self.destroy(root.clone().field(i), &params[0], depth, span)?
                    }
                }
                self.revoke_root_loans(id, span)?;
                if self.free_root(id).is_none() {
                    return Err(failure(span, "allocation already freed"));
                }
                self.output.frees += 1;
            }
            Ty::Array(elem, n) => {
                for i in 0..*n {
                    self.destroy(at.clone().field(i), elem, depth, span)?;
                }
            }
            _ if world.def(ty).is_some_and(|(d, _)| d.is_enum()) => {
                let index = self.get(&at, span)?.tag(span)?;
                self.destroy(
                    at.clone().variant(index),
                    &Ty::tuple(world.payload(ty, index)),
                    depth,
                    span,
                )?;
            }
            _ => {
                for (i, field) in world.fields(ty).iter().enumerate() {
                    self.destroy(at.clone().field(i), field, depth, span)?;
                }
            }
        }
        *self.slot(&at, span)? = Value::Empty;
        Ok(())
    }
}

impl Machine<'_> {
    /// A whole-record move clears its cell. Reinitializing a field restores
    /// only the skeleton needed for the destination, leaving siblings empty.
    pub(super) fn prepare_fields(
        &mut self,
        frame: Frame<'_>,
        p: &Place,
        span: Span,
    ) -> DResult<()> {
        let mut at = frame.at(p.base);
        let mut ty = frame.body.ty(p.base).clone();
        for step in &p.path {
            let Projection::Field(index) = step else {
                return Err(failure(span, "expected field"));
            };
            if matches!(self.get(&at, span)?, Value::Empty) {
                let n = self.program.world.fields(&ty).len();
                *self.slot(&at, span)? = Value::Fields(vec![Value::Empty; n]);
            }
            ty = self
                .program
                .world
                .fields(&ty)
                .get(*index)
                .ok_or_else(|| failure(span, "field projection out of bounds"))?
                .clone();
            at = at.field(*index);
        }
        Ok(())
    }
}
