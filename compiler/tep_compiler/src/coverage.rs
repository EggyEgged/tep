//! Ordered constructor matrix. Specialization replaces the first column with its
//! fields, so inactive payloads play no role in coverage or witness generation.
use crate::{
    World,
    types::{Int, Ty},
};
use tep_frontend::{
    DResult, Diagnostic, Span,
    ast::{Literal, Name},
};

/// Dense order-preserving keys allow interval partitioning even for i128
/// and make the Unicode surrogate gap impossible to use as a witness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Domain {
    Int(Int, u8),
    Char,
}
impl Domain {
    pub fn key(self, value: &Literal, span: Span) -> DResult<u128> {
        match (self, value) {
            (Self::Int(i, ptr), Literal::Int(n)) => Ok(i.literal(n, ptr, span)? ^ i.min_bits(ptr)),
            (Self::Char, Literal::Char(c)) => {
                Ok(*c as u128 - if *c >= '\u{e000}' { 0x800 } else { 0 })
            }
            _ => Err(Diagnostic::new(
                "E0301",
                span,
                "range endpoints must match the subject type",
            )),
        }
    }
    fn max(self) -> u128 {
        match self {
            Self::Int(i, ptr) => i.mask(ptr),
            Self::Char => 0x10ffff - 0x800,
        }
    }
    pub fn literal(self, key: u128) -> Literal {
        match self {
            Self::Int(i, ptr) if i.signed => {
                Literal::Int(i.as_signed(key ^ i.min_bits(ptr), ptr).to_string())
            }
            Self::Int(..) => Literal::Int(key.to_string()),
            Self::Char => Literal::Char(
                char::from_u32(key as u32 + if key >= 0xd800 { 0x800 } else { 0 }).unwrap(),
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Any,
    Bind(Name),
    Lit(Literal),
    Range(Domain, u128, u128),
    Sequence(Vec<Shape>, Option<usize>),
    At(Name, Box<Shape>),
    Product(Vec<Shape>),
    Variant(usize, Vec<Shape>),
}
impl Shape {
    fn bare(&self) -> &Self {
        if let Self::At(_, inner) = self {
            inner.bare()
        } else {
            self
        }
    }
    fn wild(&self) -> bool {
        matches!(self.bare(), Self::Any | Self::Bind(_))
    }
    pub fn describe(&self, world: &World, ty: &Ty) -> String {
        let fields = |shapes: &[Shape], types: Vec<Ty>| {
            shapes
                .iter()
                .zip(types)
                .map(|(q, t)| q.describe(world, &t))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self {
            Self::Any | Self::Bind(_) => "_".into(),
            Self::Lit(v) => match v {
                Literal::Text(s) => format!("{s:?}"),
                Literal::Bool(b) => b.to_string(),
                Literal::Char(c) => format!("{c:?}"),
                Literal::Int(s) | Literal::Float(s) => s.clone(),
            },
            Self::At(_, inner) => inner.describe(world, ty),
            Self::Range(domain, low, _) => Self::Lit(domain.literal(*low)).describe(world, ty),
            Self::Sequence(xs, rest) => {
                let element = ty.sequence_item().unwrap();
                let mut parts = xs
                    .iter()
                    .map(|x| x.describe(world, element))
                    .collect::<Vec<_>>();
                if let Some(i) = rest {
                    parts.insert(*i, "..".into());
                }
                format!("[{}]", parts.join(", "))
            }
            Self::Product(xs) => format!("({})", fields(xs, world.fields(ty))),
            Self::Variant(i, xs) => {
                let (def, _) = world.def(ty).unwrap();
                let arm = &def.variants[*i];
                let mut name = if ty.is_adt("Option") || ty.is_adt("Result") {
                    arm.name.clone()
                } else {
                    let Ty::Adt(n, _) = ty else { unreachable!() };
                    format!("{n}.{}", arm.name)
                };
                if !xs.is_empty() {
                    name.push_str(&format!("({})", fields(xs, world.payload(ty, *i))))
                }
                name
            }
        }
    }
}

#[derive(Clone)]
enum Head {
    Literal(Literal),
    Product,
    Sequence(bool),
    Variant(usize),
    Other,
}

impl Head {
    fn specialize(&self, p: &Shape, arity: usize) -> Option<Vec<Shape>> {
        if p.wild() {
            return Some(vec![Shape::Any; arity]);
        }
        match (self, p.bare()) {
            (Self::Sequence(_), Shape::Sequence(xs, rest)) => {
                if let Some(at) = rest
                    && arity >= xs.len()
                {
                    let mut out = xs[..*at].to_vec();
                    out.resize(*at + arity - xs.len(), Shape::Any);
                    out.extend_from_slice(&xs[*at..]);
                    Some(out)
                } else if arity == xs.len() {
                    Some(xs.clone())
                } else {
                    None
                }
            }
            (Self::Literal(a), Shape::Range(domain, low, high)) => {
                let key = domain.key(a, Span::default()).ok()?;
                (*low..=*high).contains(&key).then(Vec::new)
            }
            (Self::Product, Shape::Product(xs)) => Some(xs.clone()),
            (Self::Variant(i), Shape::Variant(j, xs)) if i == j => Some(xs.clone()),
            (Self::Literal(a), Shape::Lit(b)) if a == b => Some(vec![]),
            _ => None,
        }
    }
    fn rebuild(&self, fields: Vec<Shape>) -> Shape {
        match self {
            Self::Literal(lit) => Shape::Lit(lit.clone()),
            Self::Product => Shape::Product(fields),
            Self::Sequence(compressed) => {
                let rest = compressed.then_some(fields.len() / 2);
                Shape::Sequence(fields, rest)
            }
            Self::Variant(index) => Shape::Variant(*index, fields),
            Self::Other => Shape::Any,
        }
    }
}
struct Matrix<'a> {
    world: &'a World,
    budget: usize,
    span: Span,
}
impl Matrix<'_> {
    fn heads(&self, t: &Ty, query: &Shape, rows: &[Vec<Shape>]) -> Vec<(Head, Vec<Ty>)> {
        let query = query.bare();
        if let Shape::Lit(v) = query {
            return vec![(Head::Literal(v.clone()), vec![])];
        }
        let column = std::iter::once(query).chain(rows.iter().map(|row| row[0].bare()));
        if let Some(domain) = column.clone().find_map(|q| match q {
            Shape::Range(domain, ..) => Some(*domain),
            _ => None,
        }) {
            // Membership is constant between consecutive pattern boundaries.
            let mut points = vec![0];
            for shape in column {
                let (lo, hi) = match shape {
                    Shape::Range(_, lo, hi) => (*lo, *hi),
                    Shape::Lit(v) => {
                        let Ok(k) = domain.key(v, self.span) else {
                            continue;
                        };
                        (k, k)
                    }
                    _ => continue,
                };
                points.push(lo);
                if hi < domain.max() {
                    points.push(hi + 1);
                }
            }
            points.sort_unstable();
            points.dedup();
            return points
                .into_iter()
                .map(|k| (Head::Literal(domain.literal(k)), vec![]))
                .collect();
        }
        if let Some(item) = t.sequence_item()
            && let Some(max) = column
                .filter_map(|q| match q {
                    Shape::Sequence(xs, _) => Some(xs.len()),
                    _ => None,
                })
                .max()
        {
            // Beyond twice the longest explicit pattern no prefix can
            // overlap any suffix. Larger lengths differ only in wildcards.
            let last = max * 2 + 1;
            if let Ty::Array(_, n) = t {
                return vec![(Head::Sequence(*n > last), vec![item.clone(); last.min(*n)])];
            }
            return (0..=last)
                .map(|n| (Head::Sequence(false), vec![item.clone(); n]))
                .collect();
        }
        if let Shape::Variant(i, _) = query {
            return vec![(Head::Variant(*i), self.world.payload(t, *i))];
        }
        if let Some((def, _)) = self.world.def(t)
            && def.is_enum()
        {
            return (0..def.variants.len())
                .map(|i| (Head::Variant(i), self.world.payload(t, i)))
                .collect();
        }
        if *t == Ty::Bool {
            return [false, true]
                .into_iter()
                .map(|b| (Head::Literal(Literal::Bool(b)), vec![]))
                .collect();
        }
        if matches!(t, Ty::Tuple(_) | Ty::Unit) || self.world.def(t).is_some() {
            return vec![(Head::Product, self.world.fields(t))];
        }
        vec![(Head::Other, vec![])]
    }
    fn search(
        &mut self,
        types: &[Ty],
        rows: &[Vec<Shape>],
        query: &[Shape],
        depth: usize,
    ) -> DResult<Option<Vec<Shape>>> {
        if self.budget == 0 || depth > 128 {
            return Err(Diagnostic::unsupported(
                self.span,
                "this large pattern matrix",
            ));
        }
        self.budget -= 1;
        if rows.iter().any(|row| row.iter().all(Shape::wild)) {
            return Ok(None);
        }
        if query.is_empty() {
            return Ok(Some(vec![]));
        }
        if rows.is_empty() && depth > 0 {
            return Ok(Some(query.to_vec()));
        }
        for (head, mut fields) in self.heads(&types[0], &query[0], rows) {
            let n = fields.len();
            let Some(mut q) = head.specialize(&query[0], n) else {
                continue;
            };
            q.extend_from_slice(&query[1..]);
            fields.extend_from_slice(&types[1..]);
            let mut sub = vec![];
            for row in rows {
                if let Some(mut r) = head.specialize(&row[0], n) {
                    r.extend_from_slice(&row[1..]);
                    sub.push(r)
                }
            }
            if let Some(mut result) = self.search(&fields, &sub, &q, depth + 1)? {
                let mut tail = result.split_off(n);
                let mut witness = vec![head.rebuild(result)];
                witness.append(&mut tail);
                return Ok(Some(witness));
            }
        }
        Ok(None)
    }
}
pub fn witness(
    world: &World,
    ty: &Ty,
    covered: &[Shape],
    query: &Shape,
    span: Span,
) -> DResult<Option<Shape>> {
    let mut matrix = Matrix {
        world,
        budget: 100_000,
        span,
    };
    let rows = covered.iter().map(|q| vec![q.clone()]).collect::<Vec<_>>();
    Ok(matrix
        .search(
            std::slice::from_ref(ty),
            &rows,
            std::slice::from_ref(query),
            0,
        )?
        .and_then(|v| v.into_iter().next()))
}
