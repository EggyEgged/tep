//! Ordered constructor matrix. Specialization replaces the first column with its
//! fields, so inactive payloads play no role in coverage or witness generation.
use crate::{World, types::Ty};
use tep_frontend::{
    DResult, Diagnostic, Span,
    ast::{Literal, Name},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Any,
    Bind(Name),
    Lit(Literal),
    Product(Vec<Shape>),
    Variant(usize, Vec<Shape>),
}
impl Shape {
    fn wild(&self) -> bool {
        matches!(self, Self::Any | Self::Bind(_))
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
    Variant(usize),
    Other,
}

impl Head {
    fn specialize(&self, p: &Shape, arity: usize) -> Option<Vec<Shape>> {
        if p.wild() {
            return Some(vec![Shape::Any; arity]);
        }
        match (self, p) {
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
    fn heads(&self, t: &Ty, query: &Shape) -> Vec<(Head, Vec<Ty>)> {
        if let Shape::Lit(v) = query {
            return vec![(Head::Literal(v.clone()), vec![])];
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
        for (head, mut fields) in self.heads(&types[0], &query[0]) {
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
