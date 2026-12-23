//! Abstract addresses contain a never-reused storage ID, not a host pointer.
//! A missing allocation, missing field or inactive discriminant is an oracle error.
use super::*;

#[derive(Clone, Debug)]
pub(super) enum Value {
    Empty,
    Function(String),
    Object(Address, Vec<String>),
    Scalar(Constant),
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
}
impl Address {
    pub fn new(root: usize) -> Self {
        Self {
            root,
            path: vec![],
            permission: None,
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

impl Machine<'_> {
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
            moved
        })
    }
    pub(super) fn follow(&self, mut at: Address, span: Span) -> DResult<Address> {
        for _ in 0..96 {
            match self.get(&at, span)? {
                Value::Ref(addr) => at = addr.clone(),
                Value::Owner(root) => at = Address::new(*root),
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
    pub(super) fn address(&self, base: usize, p: &Place, span: Span) -> DResult<Address> {
        let mut at = Address::new(base + p.base);
        for part in &p.path {
            at = match part {
                Projection::Field(i) => at.field(*i),
                Projection::Variant(i) => at.variant(*i),
                Projection::Index(local) => {
                    let i = self.get(&Address::new(base + local), span)?.number(span)?;
                    let (start, lo, len) = self.sequence(at, span)?;
                    if i >= len {
                        return Err(failure(span, "index out of bounds"));
                    }
                    start.field(lo + i)
                }
                Projection::Deref => match self.get(&at, span)? {
                    Value::Ref(target) => target.clone(),
                    Value::Owner(root) => Address::new(*root),
                    Value::Object(..) | Value::Slice(..) | Value::Scalar(Constant::Text(_)) => at,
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
                if self.memory.remove(&id).is_none() {
                    return Err(failure(span, "allocation already freed"));
                }
                self.moved_fields.remove(&id);
                self.capacity.remove(&id);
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
            ty = self.program.world.projection_ty(&ty, step);
            at = at.field(*index);
        }
        Ok(())
    }
}
