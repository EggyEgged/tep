//! Nominal type metadata and projection rules shared by checking, dataflow and layout.
use crate::{
    mir::*,
    resolve::{World, duplicate},
    types::*,
};
use std::collections::{BTreeMap, BTreeSet};
use tep_frontend::{DResult, Diagnostic, Span, ast::*};

#[derive(Clone, Debug)]
pub struct Member {
    pub name: String,
    pub ty: Ty,
    pub span: Span,
    pub public: bool,
}
#[derive(Clone, Debug)]
pub struct Arm {
    pub name: String,
    pub fields: Vec<Ty>,
    pub span: Span,
}
#[derive(Clone, Debug)]
pub struct Definition {
    pub params: Vec<String>,
    pub fields: Vec<Member>,
    pub variants: Vec<Arm>,
    pub copy: bool,
    pub destructor: Option<String>,
    pub repr: Option<String>,
    pub span: Span,
}
impl Definition {
    pub fn is_enum(&self) -> bool {
        !self.variants.is_empty()
    }
    pub fn subst(&self, args: &[Ty]) -> Substitution {
        self.params
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect()
    }
    pub fn variant(&self, name: &str) -> Option<usize> {
        self.variants.iter().position(|v| v.name == name)
    }
}

pub fn type_params(item: &Item) -> DResult<Vec<String>> {
    let mut params = vec![];
    let mut seen = BTreeMap::new();
    for g in &item.params {
        let n = &g.name;
        if let Some(prev) = seen.insert(n.kind.clone(), n.span) {
            return Err(duplicate(n, prev));
        }
        if n.kind == "'static" || Ty::primitive(&n.kind).is_some() {
            return Err(Diagnostic::new("E0202", n.span, "reserved parameter name"));
        }
        if !n.kind.starts_with('\'') {
            params.push(n.kind.clone())
        }
    }
    Ok(params)
}

impl World {
    pub(crate) fn collect_data(&mut self) -> DResult<()> {
        for (name, item) in &self.items {
            if !matches!(item.kind, ItemKind::Struct(_) | ItemKind::Enum(_)) {
                continue;
            }
            let params = type_params(item)?;
            if item.params.iter().any(|g| !g.bounds.is_empty()) {
                return Err(Diagnostic::unsupported(
                    item.span,
                    "constraints on type definitions",
                ));
            }
            self.defs.insert(
                name.clone(),
                Definition {
                    params,
                    fields: vec![],
                    variants: vec![],
                    copy: false,
                    destructor: None,
                    repr: item.attr("repr").map(str::to_string),
                    span: item.name.span,
                },
            );
        }
        for name in self.defs.keys().cloned().collect::<Vec<_>>() {
            let item = &self.items[&name];
            let mut def = self.defs[&name].clone();
            let params = def
                .params
                .iter()
                .map(|p| (p.clone(), Ty::Param(p.clone())))
                .collect();
            let mut seen = BTreeMap::new();
            match &item.kind {
                ItemKind::Struct(fields) => {
                    for field in fields {
                        let n = &field.name;
                        if let Some(prev) = seen.insert(n.kind.clone(), n.span) {
                            return Err(duplicate(n, prev));
                        }
                        let ty = self.resolve_ty(&field.ty, &params)?;
                        self.ensure_sized(&ty, field.ty.span)?;
                        if contains_elided_ref(&field.ty) {
                            return Err(Diagnostic::new(
                                "E0411",
                                field.ty.span,
                                "borrowed fields require an explicit lifetime",
                            ));
                        }
                        def.fields.push(Member {
                            name: n.kind.clone(),
                            ty,
                            span: n.span,
                            public: field.public,
                        });
                    }
                }
                ItemKind::Enum(arms) => {
                    for arm in arms {
                        let n = &arm.name;
                        if let Some(prev) = seen.insert(n.kind.clone(), n.span) {
                            return Err(duplicate(n, prev));
                        }
                        let mut fields = vec![];
                        for field in &arm.fields {
                            let ty = self.resolve_ty(field, &params)?;
                            self.ensure_sized(&ty, field.span)?;
                            if contains_elided_ref(field) {
                                return Err(Diagnostic::new(
                                    "E0411",
                                    field.span,
                                    "borrowed payloads require an explicit lifetime",
                                ));
                            }
                            fields.push(ty);
                        }
                        def.variants.push(Arm {
                            name: n.kind.clone(),
                            fields,
                            span: n.span,
                        });
                    }
                    if let Some(repr) = &def.repr {
                        let Some(Ty::Int(n)) = Ty::primitive(repr) else {
                            return Err(Diagnostic::new(
                                "E0610",
                                item.span,
                                "invalid enum representation",
                            ));
                        };
                        if def.variants.iter().any(|v| !v.fields.is_empty())
                            || def.variants.len() as u128 > n.max(self.config.pointer_width) + 1
                        {
                            return Err(Diagnostic::new(
                                "E0610",
                                item.span,
                                "enum requires fieldless variants that fit its representation",
                            ));
                        }
                    }
                }
                _ => unreachable!(),
            }
            self.defs.insert(name, def);
        }
        for (name, def) in &self.defs {
            let t = Ty::adt(name, def.params.iter().cloned().map(Ty::Param).collect());
            let mut budget = 8192;
            self.finite(&t, &mut BTreeSet::new(), &mut budget, def.span)?;
        }
        Ok(())
    }
    fn finite(
        &self,
        t: &Ty,
        active: &mut BTreeSet<Ty>,
        budget: &mut usize,
        span: Span,
    ) -> DResult<()> {
        t.check_complexity(span)?;
        if *budget == 0 || active.len() > 48 || !active.insert(t.clone()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "recursive or excessively large type layout",
            )
            .help("introduce indirection to break a cycle"));
        }
        *budget -= 1;
        match t {
            Ty::Array(inner, _) => self.finite(inner, active, budget, span)?,
            Ty::Tuple(ts) => {
                for inner in ts {
                    self.finite(inner, active, budget, span)?;
                }
            }
            Ty::Adt(n, args) if n == "Box" || n == "Vec" => {
                for inner in args {
                    self.finite(inner, active, budget, span)?;
                }
            }
            Ty::Adt(n, args) if self.defs.contains_key(n) => {
                let d = &self.defs[n];
                let subst = d.subst(args);
                for field in d
                    .fields
                    .iter()
                    .map(|m| &m.ty)
                    .chain(d.variants.iter().flat_map(|v| &v.fields))
                {
                    self.finite(&field.substitute(&subst), active, budget, span)?;
                }
            }
            _ => {}
        }
        active.remove(t);
        Ok(())
    }
    pub fn def(&self, t: &Ty) -> Option<(&Definition, Substitution)> {
        if let Ty::Adt(n, args) = t {
            let d = self.defs.get(n)?;
            Some((d, d.subst(args)))
        } else {
            None
        }
    }
    pub fn fields(&self, t: &Ty) -> Vec<Ty> {
        if let Ty::Closure(env) = t {
            return env.fields.clone();
        }
        if let Ty::Tuple(ts) = t {
            return ts.clone();
        }
        if let Some((def, params)) = self.def(t) {
            return def
                .fields
                .iter()
                .map(|m| m.ty.substitute(&params))
                .collect();
        }
        vec![]
    }
    pub fn payload(&self, t: &Ty, index: usize) -> Vec<Ty> {
        let (def, params) = self.def(t).expect("checked variant type");
        def.variants[index]
            .fields
            .iter()
            .map(|t| t.substitute(&params))
            .collect()
    }
    pub fn projection_ty(&self, base: &Ty, projection: &Projection) -> Ty {
        match projection {
            Projection::Deref => match base {
                Ty::Ref(_, t) | Ty::Raw(_, t) => (**t).clone(),
                Ty::Adt(n, args) if n == "Box" && !args.is_empty() => args[0].clone(),
                Ty::Adt(n, args)
                    if !args.is_empty()
                        && matches!(
                            crate::concurrency::builtin_concurrency_adt(self, n),
                            Some(
                                "Arc"
                                    | "Rc"
                                    | "MutexGuard"
                                    | "RwLockReadGuard"
                                    | "RwLockWriteGuard"
                                    | "AsyncMutexGuard"
                            )
                        ) =>
                {
                    args[0].clone()
                }
                _ => unreachable!("invalid dereference {base}"),
            },
            Projection::Field(i) => self.fields(base)[*i].clone(),
            Projection::Index(_) => base.sequence_item().expect("checked index").clone(),
            Projection::Variant(i) => Ty::tuple(self.payload(base, *i)),
        }
    }
    pub fn place_ty(&self, body: &Body, p: &Place) -> Ty {
        p.path
            .iter()
            .fold(body.ty(p.base).clone(), |ty, projection| {
                self.projection_ty(&ty, projection)
            })
    }
    pub fn copy(&self, t: &Ty) -> bool {
        match t {
            Ty::Ref(m, _) => !*m,
            Ty::Tuple(ts) => ts.iter().all(|x| self.copy(x)),
            Ty::Array(t, _) => self.copy(t),
            Ty::Adt(n, _) => self.defs.get(n).is_some_and(|d| d.copy),
            Ty::Param(_) => self.satisfies(t, "Copy"),
            Ty::Slice(_) | Ty::Str | Ty::Closure(_) | Ty::Future(_) | Ty::Dyn(_) => false,
            _ => true,
        }
    }
    pub fn has_ref(&self, t: &Ty) -> bool {
        match t {
            Ty::Ref(..) => true,
            Ty::Raw(..) | Ty::Fn(..) => false,
            Ty::Future(info) => !info.static_ || self.has_ref(&info.output),
            Ty::Adt(n, _)
                if crate::concurrency::builtin_concurrency_adt(self, n)
                    == Some("ScopedJoinHandle") =>
            {
                true
            }
            Ty::Adt(n, _) if n == "SliceIterMut" => true,
            Ty::Adt(_, _) => {
                if let Some((def, params)) = self.def(t) {
                    def.fields
                        .iter()
                        .map(|m| &m.ty)
                        .chain(def.variants.iter().flat_map(|v| &v.fields))
                        .any(|t| self.has_ref(&t.substitute(&params)))
                } else {
                    t.children().iter().any(|t| self.has_ref(t))
                }
            }
            _ => t.children().iter().any(|t| self.has_ref(t)),
        }
    }
}
fn contains_elided_ref(ty: &Type) -> bool {
    match &ty.kind {
        TypeKind::Ref(life, _, t) => life.is_none() || contains_elided_ref(t),
        TypeKind::Path(_, ts) | TypeKind::Tuple(ts) => ts.iter().any(contains_elided_ref),
        TypeKind::Array(t, _) => contains_elided_ref(t),
        _ => false,
    }
}

impl World {
    pub fn observes_borrows(&self, t: &Ty) -> bool {
        if !self.has_ref(t) {
            return false;
        }
        match t {
            Ty::Adt(n, _)
                if crate::concurrency::builtin_concurrency_adt(self, n)
                    == Some("ScopedJoinHandle") =>
            {
                true
            }
            Ty::Adt(name, args) if name == "Box" || name == "Vec" || name == "VecIntoIter" => {
                args.iter().any(|t| self.observes_borrows(t))
            }
            Ty::Adt(_, _) => self.def(t).is_some_and(|(d, params)| {
                d.destructor.is_some()
                    || d.fields
                        .iter()
                        .map(|m| &m.ty)
                        .chain(d.variants.iter().flat_map(|v| &v.fields))
                        .any(|field| self.observes_borrows(&field.substitute(&params)))
            }),
            Ty::Closure(env) => env.fields.iter().any(|t| self.observes_borrows(t)),
            Ty::Future(info) => !info.static_ || self.observes_borrows(&info.output),
            Ty::Tuple(ts) => ts.iter().any(|t| self.observes_borrows(t)),
            Ty::Array(t, _) => self.observes_borrows(t),
            _ => false,
        }
    }
}
