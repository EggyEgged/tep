use super::*;

#[derive(Clone, Debug)]
pub(super) struct Storage {
    pub place: Place,
    pub ty: Ty,
    pub writable: bool,
}
impl Storage {
    pub fn temp(id: Local, ty: Ty) -> Self {
        Self {
            place: Place::new(id),
            ty,
            writable: true,
        }
    }
    pub fn deref_in(&self, world: &World, span: Span, unsafe_ok: bool) -> DResult<Self> {
        let mut out = self.clone();
        let (m, inner) = match &out.ty {
            Ty::Ref(m, t) => (*m, (**t).clone()),
            Ty::Adt(n, args) if n == "Box" => (out.writable, args[0].clone()),
            Ty::Adt(n, args)
                if args.len() == 1
                    && matches!(
                        crate::concurrency::builtin_concurrency_adt(world, n),
                        Some("MutexGuard" | "RwLockWriteGuard" | "AsyncMutexGuard")
                    ) =>
            {
                (out.writable, args[0].clone())
            }
            Ty::Adt(n, args)
                if args.len() == 1
                    && matches!(
                        crate::concurrency::builtin_concurrency_adt(world, n),
                        Some("RwLockReadGuard" | "Arc" | "Rc")
                    ) =>
            {
                (false, args[0].clone())
            }
            Ty::Raw(m, t) => {
                if !unsafe_ok {
                    return Err(Diagnostic::new(
                        "E0601",
                        span,
                        "dereferencing a raw pointer requires an unsafe block",
                    ));
                }
                world.ensure_sized(t, span)?;
                (*m, (**t).clone())
            }
            _ => {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    format!("cannot dereference '{}'", out.ty),
                ));
            }
        };
        out.place.path.push(Projection::Deref);
        out.ty = inner;
        out.writable = m;
        Ok(out)
    }
    pub fn deref(self, span: Span, unsafe_ok: bool) -> DResult<Self> {
        let mut out = self;
        let (m, inner) = match &out.ty {
            Ty::Ref(m, t) => (*m, (**t).clone()),
            Ty::Adt(n, args) if n == "Box" => (out.writable, args[0].clone()),
            Ty::Raw(m, t) => {
                if !unsafe_ok {
                    return Err(Diagnostic::new(
                        "E0601",
                        span,
                        "dereferencing a raw pointer requires an unsafe block",
                    ));
                }
                if !t.sized() {
                    return Err(Diagnostic::unsupported(span, "raw unsized pointers"));
                }
                (*m, (**t).clone())
            }
            _ => {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    format!("cannot dereference '{}'", out.ty),
                ));
            }
        };
        out.place.path.push(Projection::Deref);
        out.ty = inner;
        out.writable = m;
        Ok(out)
    }
    pub fn auto(mut self, span: Span) -> DResult<Self> {
        while matches!(self.ty, Ty::Ref(..)) || self.ty.is_adt("Box") {
            self = self.deref(span, false)?;
        }
        Ok(self)
    }
    pub fn writable(&self, body: &Body, span: Span) -> DResult<()> {
        if self.writable {
            return Ok(());
        }
        let local = &body.locals[self.place.base];
        let name = local.name.as_deref().unwrap_or("value");
        let hint = if self.place.path.contains(&Projection::Deref) {
            "borrow the value exclusively with '&mut'".to_owned()
        } else {
            format!("declare it with 'var {name}' to allow changes")
        };
        Err(
            Diagnostic::new("E0402", span, format!("cannot change immutable '{name}'"))
                .label(local.span, "declared here")
                .help(hint),
        )
    }
}
impl Checker<'_> {
    pub(super) fn guard_storage(&self, name: &str) -> Option<Storage> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.guards.get(name).cloned())
    }
    pub(super) fn storage(&mut self, e: &Expr, allow_temp: bool) -> DResult<Storage> {
        self.storage_mode(e, allow_temp, !allow_temp)
    }
    fn storage_mode(&mut self, e: &Expr, allow_temp: bool, write: bool) -> DResult<Storage> {
        let span = e.span;
        match &e.kind {
            ExprKind::Name(name) if self.guard_storage(name).is_some() => {
                Ok(self.guard_storage(name).unwrap())
            }
            ExprKind::Name(name) if self.lookup(name).is_some() => {
                let id = self.lookup(name).unwrap();
                if self.adapters.contains_key(&id) {
                    return Err(Diagnostic::new(
                        "E0501",
                        span,
                        "consume this iterator in a loop or an iterator chain",
                    ));
                }
                Ok(Storage {
                    place: Place::new(id),
                    ty: self.ty(id),
                    writable: self.body.locals[id].mutable,
                })
            }
            ExprKind::Unary(op, inner) if op == "*" => {
                self.storage(inner, true)?
                    .deref_in(self.world, span, self.unsafe_depth != 0)
            }
            ExprKind::Field(base, field) if !self.is_static_path(e) => {
                let mut obj = self.storage_mode(base, allow_temp, write)?.auto(span)?;
                let index = if let Ty::Tuple(ts) = &obj.ty {
                    field.kind.parse().ok().filter(|i: &usize| *i < ts.len())
                } else {
                    self.world
                        .def(&obj.ty)
                        .and_then(|(d, _)| d.fields.iter().position(|m| m.name == field.kind))
                };
                let i = index.ok_or_else(|| {
                    Diagnostic::new(
                        "E0201",
                        field.span,
                        format!("'{}' has no field '{}'", obj.ty, field.kind),
                    )
                })?;
                if let Some((def, _)) = self.world.def(&obj.ty)
                    && !def.fields[i].public
                    && def.fields[i].span.file != span.file
                {
                    return Err(Diagnostic::new("E0210", field.span, "field is private")
                        .label(def.fields[i].span, "declared here"));
                }
                if self.unsafe_depth == 0
                    && self
                        .world
                        .def(&obj.ty)
                        .is_some_and(|(d, _)| d.storage.union)
                {
                    return Err(Diagnostic::new(
                        "E0601",
                        field.span,
                        "union field access requires an unsafe block",
                    )
                    .help("ensure the selected field's bytes are initialized before reading"));
                }
                obj.ty = self.world.fields(&obj.ty)[i].clone();
                obj.place.path.push(Projection::Field(i));
                Ok(obj)
            }
            ExprKind::Index(base, index) => {
                let mut seq = self.storage_mode(base, allow_temp, write)?.auto(span)?;
                if seq.ty.sequence_item().is_none()
                    && matches!(seq.ty, Ty::Adt(..) | Ty::Param(_))
                    && !seq.ty.is_adt("String")
                {
                    let (interface, method) = if write {
                        ("IndexMut", "index_mut")
                    } else {
                        ("Index", "index")
                    };
                    let key = self.resolve_method_for_ty(&seq.ty, method, Some(interface), span)?;
                    let value = self.invoke(&key, Some(seq), &[(None, (**index).clone())], span)?;
                    return Storage::temp(value, self.ty(value)).deref(span, false);
                }
                let Some(item) = seq.ty.sequence_item().cloned() else {
                    let mut err =
                        Diagnostic::new("E0301", span, format!("cannot index '{}'", seq.ty));
                    if seq.ty == Ty::Str || seq.ty.is_adt("String") {
                        err = err.help("use bytes() for raw bytes or chars() for Unicode scalars")
                    }
                    return Err(err);
                };
                let i = self.expr(index, Some(&Ty::USIZE))?;
                self.emit(Op::Bounds(seq.place.clone(), i), index.span);
                seq.place.path.push(Projection::Index(i));
                seq.ty = item;
                Ok(seq)
            }
            _ if allow_temp => {
                let id = self.expr(e, None)?;
                Ok(Storage::temp(id, self.ty(id)))
            }
            _ => Err(Diagnostic::new(
                "E0402",
                span,
                "expected an assignable place",
            )),
        }
    }
    pub(super) fn is_static_path(&self, e: &Expr) -> bool {
        if let Some(path) = e.path()
            && let Some((base, _)) = path.rsplit_once('.')
        {
            return self.lookup(base).is_none()
                && (Ty::primitive(base).is_some()
                    || self
                        .world
                        .defs
                        .contains_key(&self.world.canonical(base, e.span))
                    || base == "Self");
        }
        false
    }
    pub(super) fn read_storage(
        &mut self,
        s: Storage,
        span: Span,
        expected: Option<&Ty>,
    ) -> DResult<Local> {
        self.world.ensure_sized(&s.ty, span)?;
        if self.guarding == Some(s.place.base) && !self.world.copy(&s.ty) {
            return Err(Diagnostic::new(
                "E0401",
                span,
                "cannot consume a tentative match binding in a guard",
            ));
        }
        if let Some(Ty::Ref(m, inner)) = expected.map(|t| self.inf.resolve(t))
            && let Ty::Ref(orig, t) = &s.ty
            && (!m || *orig)
            && (*orig || t != &inner)
        {
            let referent = s.deref(span, false)?;
            return self.borrow_storage(referent, m, Some(&inner), span);
        }
        Ok(self.value(s.ty, Rvalue::Read(s.place), span))
    }
    pub(super) fn borrow_expr(
        &mut self,
        x: &Expr,
        m: bool,
        want: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        let expected = want.map(|t| self.inf.resolve(t));
        let inner = match &expected {
            Some(Ty::Ref(_, inner)) => Some(inner.as_ref()),
            _ => None,
        };
        if let ExprKind::Index(base, range) = &x.kind
            && let ExprKind::Binary(op, a, b) = &range.kind
            && op == ".."
        {
            let seq = self.storage(base, true)?.auto(base.span)?;
            if m {
                seq.writable(&self.body, span)?
            }
            let t = seq
                .ty
                .sequence_item()
                .ok_or_else(|| Diagnostic::new("E0301", base.span, "expected a sequence to slice"))?
                .clone();
            let lo = self.expr(a, Some(&Ty::USIZE))?;
            let hi = self.expr(b, Some(&Ty::USIZE))?;
            return Ok(self.value(
                Ty::Slice(Box::new(t)).reference(m),
                Rvalue::Slice(m, seq.place, Some((lo, hi))),
                span,
            ));
        }
        let s = self.storage_mode(x, true, m)?;
        self.borrow_storage(s, m, inner, span)
    }
    pub(super) fn trait_vtable(
        &self,
        concrete: &Ty,
        trait_name: &str,
        require_static: bool,
        span: Span,
    ) -> DResult<Vec<String>> {
        if require_static && self.world.has_ref(concrete) {
            return Err(Diagnostic::new(
                "E0411",
                span,
                format!("Box[dyn {trait_name}] requires an owned value without borrows"),
            )
            .help("use a borrowed '&dyn Trait' or store owned data instead"));
        }
        if !self.world.satisfies(concrete, trait_name) {
            return Err(Diagnostic::new(
                "E0501",
                span,
                format!("'{concrete}' does not implement '{trait_name}'"),
            ));
        }
        let mut table = vec![];
        for method in self.world.object_methods(trait_name, span)? {
            let key =
                self.resolve_method_for_ty(concrete, &method.name.kind, Some(trait_name), span)?;
            let sig = &self.world.functions[&key];
            if sig.params.values().any(|t| matches!(t, Ty::Param(_))) {
                return Err(Diagnostic::unsupported(
                    span,
                    "trait objects over generic receivers",
                ));
            }
            if self.world.has_ref(&sig.output) {
                return Err(Diagnostic::unsupported(
                    span,
                    "borrowed return values in virtual signatures",
                ));
            }
            table.push(key);
        }
        Ok(table)
    }
    pub(super) fn borrow_storage(
        &mut self,
        mut s: Storage,
        m: bool,
        want: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        if m {
            s.writable(&self.body, span)?
        }
        if let Some(Ty::Dyn(name)) = want
            && !matches!(s.ty, Ty::Dyn(_))
        {
            if s.ty.is_adt("Box") {
                s = s.deref(span, false)?;
                if matches!(&s.ty, Ty::Dyn(inner) if inner == name) {
                    return Ok(self.value(
                        Ty::Dyn(name.clone()).reference(m),
                        Rvalue::Borrow(m, s.place),
                        span,
                    ));
                }
            }
            let table = self.trait_vtable(&s.ty, name, false, span)?;
            return Ok(self.value(
                Ty::Dyn(name.clone()).reference(m),
                Rvalue::Object(m, s.place, table),
                span,
            ));
        }
        let (inner, rhs) = if matches!(want, Some(Ty::Slice(_))) && s.ty.sequence_item().is_some() {
            (
                Ty::Slice(Box::new(s.ty.sequence_item().unwrap().clone())),
                Rvalue::Slice(m, s.place, None),
            )
        } else if want == Some(&Ty::Str) && s.ty.is_adt("String") && !m {
            (Ty::Str, Rvalue::View(s.place))
        } else {
            (s.ty, Rvalue::Borrow(m, s.place))
        };
        Ok(self.value(inner.reference(m), rhs, span))
    }
}
