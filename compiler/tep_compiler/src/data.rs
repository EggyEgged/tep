//! Nominal type metadata and projection rules shared by checking, dataflow and layout.
use crate::{
    mir::*,
    resolve::{World, duplicate},
    types::*,
};
use std::collections::{BTreeMap, BTreeSet};
use tep_frontend::{DResult, Diagnostic, Span, ast::*};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Member {
    pub name: String,
    pub ty: Ty,
    pub span: Span,
    pub public: bool,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Arm {
    pub discriminant: u128,
    pub name: String,
    pub fields: Vec<Ty>,
    pub span: Span,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Definition {
    pub storage: RecordStorage,
    pub params: Vec<String>,
    pub fields: Vec<Member>,
    pub variants: Vec<Arm>,
    pub copy: bool,
    pub destructor: Option<String>,
    pub repr: Option<String>,
    pub span: Span,
}
/// Non-default record storage. Bitfields occupy a single unsigned word and
/// store (low bit, width) for each member in source order.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct RecordStorage {
    pub union: bool,
    pub packed: bool,
    pub align: Option<u64>,
    pub bits: Vec<(u8, u8)>,
}

impl RecordStorage {
    pub fn overlaps(&self) -> bool {
        self.union || !self.bits.is_empty()
    }

    fn checked(item: &Item, syntax: &[Field], members: &[Member]) -> DResult<Self> {
        let mut storage = Self {
            union: item.attr("union").is_some(),
            packed: item.attr("packed").is_some(),
            ..Default::default()
        };
        if let Some(raw) = item.attr("align") {
            let Some(n @ (1 | 2 | 4 | 8 | 16)) = parse_uint(raw) else {
                return Err(Diagnostic::new(
                    "E0610",
                    item.span,
                    "record alignment must be 1, 2, 4, 8 or 16 bytes",
                ));
            };
            storage.align = Some(n as u64);
        }
        let bitfields = syntax.iter().any(|f| f.bits.is_some());
        if [
            storage.union,
            storage.packed,
            bitfields,
            storage.align.is_some(),
        ]
        .into_iter()
        .filter(|b| *b)
        .count()
            > 1
        {
            return Err(Diagnostic::new(
                "E0610",
                item.span,
                "choose only one of union, packed, bitfields or explicit alignment",
            ));
        }
        if storage.union || storage.packed || bitfields {
            if !item.params.is_empty() || members.is_empty() {
                return Err(Diagnostic::new(
                    "E0610",
                    item.span,
                    "special storage requires a non-empty, non-generic record",
                ));
            }
            for m in members {
                if !m.ty.numeric() || matches!(m.ty, Ty::Int(Int { bits: 128, .. })) {
                    return Err(Diagnostic::new(
                        "E0610",
                        m.span,
                        "packed and overlapping records require numeric fields of at most 64 bits",
                    ));
                }
            }
        }
        if bitfields {
            let Ty::Int(Int {
                signed: false,
                bits: word @ (8 | 16 | 32 | 64),
            }) = members[0].ty
            else {
                return Err(Diagnostic::new(
                    "E0610",
                    item.span,
                    "bitfields require u8, u16, u32 or u64",
                ));
            };
            let mut shift = 0;
            for (field, member) in syntax.iter().zip(members) {
                let width = field.bits.as_ref().and_then(|n| parse_uint(&n.kind));
                let Some(width) = width.filter(|w| {
                    *w > 0 && *w <= u128::from(word - shift) && member.ty == members[0].ty
                }) else {
                    return Err(Diagnostic::new(
                        "E0610",
                        member.span,
                        "all bitfields require the same unsigned type and positive widths fitting one word",
                    ));
                };
                storage.bits.push((shift, width as u8));
                shift += width as u8;
            }
        }
        Ok(storage)
    }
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

/// Length and type parameters occupy disjoint substitution slots. Keep this
/// key consistent across resolution, trait matching and specialization.
pub(crate) fn parameter_key(g: &Generic) -> String {
    if g.constant {
        format!("#{}", g.name.kind)
    } else {
        g.name.kind.clone()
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
            params.push(parameter_key(g))
        }
    }
    Ok(params)
}

impl World {
    pub(crate) fn collect_data(&mut self) -> DResult<()> {
        let mut pending = Vec::new();
        for (name, item) in &self.items {
            if self.defs.contains_key(name)
                || !matches!(item.kind, ItemKind::Struct(_) | ItemKind::Enum(_))
            {
                continue;
            }
            pending.push(name.clone());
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
                    storage: RecordStorage::default(),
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
        // An array length can query the layout of a later declaration.
        // Never use an empty descriptor as that declaration's actual layout.
        if pending.is_empty() {
            return Ok(());
        }
        for round in 0..48 {
            let mut deferred = Vec::new();
            let mut reason = None;
            for name in &pending {
                match self.resolve_definition(name) {
                    Ok(def) => {
                        self.defs.insert(name.clone(), def);
                    }
                    Err(err) if err.code == "E0309" => {
                        reason = Some(err);
                        deferred.push(name.clone());
                    }
                    Err(err) => return Err(err),
                }
            }
            let Some(reason) = reason else { break };
            if deferred.len() == pending.len() || round == 47 {
                return Err(reason);
            }
            pending = deferred;
        }
        for (name, def) in &self.defs {
            let t = Ty::adt(name, def.params.iter().cloned().map(Ty::Param).collect());
            if self.opaque(&t) {
                continue;
            }
            let mut budget = 8192;
            self.finite(&t, &mut Vec::new(), &mut budget, def.span)?;
        }
        Ok(())
    }
    fn resolve_definition(&self, name: &str) -> DResult<Definition> {
        let item = &self.items[name];
        let mut def = self.defs[name].clone();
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
                def.storage = RecordStorage::checked(item, fields, &def.fields)?;
                if def.storage.align == Some(16) && self.config.target.arch == "arm" {
                    return Err(Diagnostic::new(
                        "E0610",
                        item.span,
                        "explicit record alignment exceeds the 8-byte limit on 32-bit ARM",
                    ));
                }
            }
            ItemKind::Enum(arms) => {
                let mut next = 0;
                let mut tags = BTreeSet::new();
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
                    let discriminant = if let Some(value) = &arm.discriminant {
                        if def.repr.is_none() {
                            return Err(Diagnostic::new(
                                "E0610",
                                value.span,
                                "explicit discriminants require an integer @repr",
                            ));
                        }
                        parse_uint(&value.kind)
                            .filter(|v| *v <= u128::from(u64::MAX))
                            .ok_or_else(|| {
                                Diagnostic::new("E0610", value.span, "discriminant exceeds u64")
                            })?
                    } else {
                        next
                    };
                    if !tags.insert(discriminant) {
                        return Err(Diagnostic::new(
                            "E0610",
                            n.span,
                            "duplicate enum discriminant",
                        ));
                    }
                    next = discriminant + 1;
                    def.variants.push(Arm {
                        discriminant,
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
                        || def
                            .variants
                            .iter()
                            .any(|v| v.discriminant > n.max(self.config.pointer_width))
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
        Ok(def)
    }
    pub(crate) fn complete_layout(&self, ty: &Ty, span: Span) -> DResult<()> {
        self.finite(ty, &mut Vec::new(), &mut 8192, span)
    }
    fn finite(&self, t: &Ty, active: &mut Vec<Ty>, budget: &mut usize, span: Span) -> DResult<()> {
        t.check_complexity(span)?;
        // Only indirections *on this cycle* break an infinite layout. A Box
        // around a by-value cycle elsewhere in the graph cannot rescue it.
        if let Some(i) = active.iter().position(|a| a == t) {
            let cycle = &active[i..];
            if cycle.iter().any(|a| a.is_adt("Box") || a.is_adt("Vec")) {
                fn open(t: &Ty) -> bool {
                    matches!(t, Ty::Param(_)) || t.children().into_iter().any(open)
                }
                if open(t) || self.has_ref(t) {
                    return Err(Diagnostic::unsupported(
                        span,
                        "recursive owners with borrows or generic parameters",
                    ));
                }
                return Ok(());
            }
            return Err(Diagnostic::new("E0301", span, "recursive type layout")
                .help("use Box or Vec on the recursive path"));
        }
        if *budget == 0 || active.len() > 48 {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "recursive or excessively large type layout",
            )
            .help("introduce indirection to break a cycle"));
        }
        *budget -= 1;
        active.push(t.clone());
        match t {
            Ty::Array(inner, _) | Ty::BoundArray(inner, _) => {
                self.finite(inner, active, budget, span)?
            }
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
                if d.fields.is_empty() && d.variants.is_empty() {
                    return Err(Diagnostic::new(
                        "E0309",
                        span,
                        format!("cyclic or too deeply nested layout dependency on '{n}'"),
                    ));
                }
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
        active.pop();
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
    pub fn destructor(&self, t: &Ty) -> Option<&String> {
        let (def, _) = self.def(t)?;
        if def.params.is_empty() {
            def.destructor.as_ref()
        } else {
            self.traits.drop_instances.get(t)
        }
    }
    pub fn copy(&self, t: &Ty) -> bool {
        match t {
            Ty::Ref(m, _) => !*m,
            Ty::Tuple(ts) => ts.iter().all(|x| self.copy(x)),
            Ty::Array(t, _) | Ty::BoundArray(t, _) => self.copy(t),
            Ty::Adt(n, args) => {
                self.defs.get(n).is_some_and(|d| d.copy) && args.iter().all(|t| self.copy(t))
            }
            Ty::Param(_) => self.satisfies(t, "Copy"),
            Ty::Slice(_) | Ty::Str | Ty::Closure(_) | Ty::Future(_) | Ty::Dyn(_) => false,
            _ => true,
        }
    }
    pub fn has_ref(&self, t: &Ty) -> bool {
        // A type can reach itself through owned storage. This is an
        // existential query, so each concrete owner need only be visited once.
        let mut seen = BTreeSet::new();
        let mut pending = vec![t.clone()];
        while let Some(t) = pending.pop() {
            match &t {
                Ty::Ref(..) => return true,
                Ty::Raw(..) | Ty::Fn(..) => continue,
                Ty::Future(info) if !info.static_ => return true,
                Ty::Adt(n, _)
                    if n == "SliceIterMut"
                        || crate::concurrency::builtin_concurrency_adt(self, n)
                            == Some("ScopedJoinHandle") =>
                {
                    return true;
                }
                Ty::Adt(_, _) => {
                    if !seen.insert(t.clone()) {
                        continue;
                    }
                    // Fail closed even if queried while layout is being validated.
                    if seen.len() > 8192 || t.check_complexity(Span::default()).is_err() {
                        return true;
                    }
                    if let Some((def, params)) = self.def(&t) {
                        pending.extend(
                            def.fields
                                .iter()
                                .map(|m| &m.ty)
                                .chain(def.variants.iter().flat_map(|v| &v.fields))
                                .map(|f| f.substitute(&params)),
                        );
                        continue;
                    }
                }
                _ => {}
            }
            pending.extend(t.children().into_iter().cloned());
        }
        false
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
