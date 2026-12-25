use super::expr::arity;
use super::place::Storage;
use super::*;

impl Checker<'_> {
    pub(super) fn resolve_method_for_ty(
        &self,
        ty: &Ty,
        method: &str,
        explicit: Option<&str>,
        span: Span,
    ) -> DResult<String> {
        self.world
            .resolve_method_for_ty(ty, method, explicit, span)?
            .ok_or_else(|| {
                Diagnostic::new("E0501", span, format!("'{ty}' has no method '{method}'"))
            })
    }
    pub(super) fn resolve_method(
        &self,
        owner: &str,
        method: &str,
        explicit: Option<&str>,
        span: Span,
    ) -> DResult<String> {
        let ty = if let Some(def) = self.world.defs.get(owner) {
            Ty::adt(owner, def.params.iter().cloned().map(Ty::Param).collect())
        } else if owner.contains("::") || owner.starts_with("__trait_") {
            Ty::Param(owner.into())
        } else if let Some(p) = Ty::primitive(owner) {
            p
        } else {
            Ty::adt(owner, vec![])
        };
        if let Some(key) = self
            .world
            .resolve_method_for_ty(&ty, method, explicit, span)?
        {
            return Ok(key);
        }
        Ok(format!("{owner}.{method}"))
    }
    pub(super) fn call(
        &mut self,
        callee: &Expr,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        let path = callee.path().map(|n| self.world.canonical(&n, span));
        if let Some((module, _)) = path.as_deref().and_then(|p| p.split_once('.'))
            && matches!(
                module,
                "__stream"
                    | "__process"
                    | "__net"
                    | "__tls"
                    | "__libm"
                    | "__thread"
                    | "__sync"
                    | "__chan"
                    | "__task"
                    | "__async_io"
                    | "__par"
                    | "__time"
            )
        {
            super::arguments::positional(args)?;
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__stream.")) {
            return self.host_call("stream", method, args, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__process.")) {
            return self.host_call("std.process", method, args, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__net.")) {
            return self.host_call("std.net", method, args, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__tls.")) {
            return self.host_call("std.tls", method, args, span);
        }
        if let Some(symbol) = path.as_deref().and_then(|p| p.strip_prefix("__libm."))
            && let Some((_, _, count)) = MATH.iter().find(|(_, sym, _)| *sym == symbol)
        {
            arity(args.len(), *count, span)?;
            let ids = args
                .iter()
                .map(|(_, e)| self.expr(e, Some(&Ty::Float(64))))
                .collect::<DResult<_>>()?;
            return Ok(self.value(
                Ty::Float(64),
                Rvalue::Builtin(Builtin::Math(symbol.into()), ids),
                span,
            ));
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__thread.")) {
            return self.thread_host_call(method, args, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__sync.")) {
            return self.sync_host_call(method, args, expected, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__chan.")) {
            return self.channel_host_call(method, args, expected, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__task.")) {
            return self.async_host_call(method, args, expected, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__async_io.")) {
            return self.async_io_host_call(method, args, expected, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__par.")) {
            return self.par_host_call(method, args, span);
        }
        if let Some(method) = path.as_deref().and_then(|p| p.strip_prefix("__time.")) {
            return self.host_call("std.time", method, args, span);
        }
        if let Some((alias, method)) = path.as_deref().and_then(|n| n.split_once('.'))
            && self.lookup(alias).is_none()
            && let Some(module) = self.world.intrinsics.get(&(span.file, alias.into()))
        {
            super::arguments::positional(args)?;
            if matches!(module.as_str(), "core.reflect" | "core.comptime") {
                return self.compile_time_call(module, method, args, span);
            }
            if module == "core.simd" {
                return self.simd_call(method, args, span);
            }
            if matches!(
                module.as_str(),
                "core.arch" | "core.arch.x86_64" | "core.bytes"
            ) || (module == "core.ptr"
                && matches!(
                    method,
                    "write_volatile"
                        | "read_volatile"
                        | "write_unaligned"
                        | "read_unaligned"
                        | "cast"
                        | "address"
                        | "copy"
                        | "move_bytes"
                        | "fill"
                        | "compare"
                        | "allocate"
                        | "deallocate"
                        | "remaining"
                        | "allocate_in"
                        | "set_allocator"
                        | "reset_allocator"
                ))
            {
                return self.system_call(module, method, args, expected, span);
            }
            if module.starts_with("std.") {
                return self.host_call(module, method, args, span);
            }
            if module == "core.ptr" {
                match method {
                    "null" | "null_mut" => {
                        arity(args.len(), 0, span)?;
                        let mutable = method == "null_mut";
                        let inner =
                            if let Some(Ty::Raw(_, t)) = expected.map(|t| self.inf.resolve(t)) {
                                (*t).clone()
                            } else {
                                self.inf.fresh(Class::Any, span)
                            };
                        return Ok(self.value(
                            Ty::Raw(mutable, Box::new(inner)),
                            Rvalue::Builtin(Builtin::PtrNull, vec![]),
                            span,
                        ));
                    }
                    "from_ref" | "from_mut" => {
                        arity(args.len(), 1, span)?;
                        let mutable = method == "from_mut";
                        let r = self.expr(&args[0].1, None)?;
                        let Ty::Ref(orig, inner) = self.ty(r) else {
                            return Err(Diagnostic::new("E0301", span, "expected a reference"));
                        };
                        if mutable && !orig {
                            return Err(Diagnostic::new(
                                "E0402",
                                span,
                                "from_mut requires a mutable reference",
                            ));
                        }
                        self.world.ensure_sized(&inner, span)?;
                        return Ok(self.value(
                            Ty::Raw(mutable, inner),
                            Rvalue::Builtin(Builtin::PtrFromRef, vec![r]),
                            span,
                        ));
                    }
                    "from_addr" | "from_addr_mut" => {
                        arity(args.len(), 1, span)?;
                        let mutable = method == "from_addr_mut";
                        let addr = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                        let inner =
                            if let Some(Ty::Raw(_, t)) = expected.map(|t| self.inf.resolve(t)) {
                                (*t).clone()
                            } else {
                                self.inf.fresh(Class::Any, span)
                            };
                        return Ok(self.value(
                            Ty::Raw(mutable, Box::new(inner)),
                            Rvalue::Builtin(Builtin::PtrFromAddr, vec![addr]),
                            span,
                        ));
                    }
                    "read" => {
                        if self.unsafe_depth == 0 {
                            return Err(Diagnostic::new(
                                "E0601",
                                span,
                                "raw operation requires an unsafe block",
                            ));
                        }
                        arity(args.len(), 1, span)?;
                        let ptr = self.expr(&args[0].1, None)?;
                        let Ty::Raw(_, t) = self.ty(ptr) else {
                            return Err(Diagnostic::new("E0301", span, "expected a raw pointer"));
                        };
                        if !self.world.copy(&t) || self.world.has_ref(&t) {
                            return Err(Diagnostic::unsupported(
                                span,
                                "reading a non-Copy or borrowed value via raw pointer",
                            ));
                        }
                        return Ok(self.value(
                            (*t).clone(),
                            Rvalue::Builtin(Builtin::RawRead, vec![ptr]),
                            span,
                        ));
                    }
                    "add" => {
                        if self.unsafe_depth == 0 {
                            return Err(Diagnostic::new(
                                "E0601",
                                span,
                                "raw operation requires an unsafe block",
                            ));
                        }
                        arity(args.len(), 2, span)?;
                        let ptr = self.expr(&args[0].1, None)?;
                        let raw_ty = self.ty(ptr);
                        let Ty::Raw(_, elem) = &raw_ty else {
                            return Err(Diagnostic::new("E0301", span, "expected a raw pointer"));
                        };
                        self.world.ensure_sized(elem, span)?;
                        let count = self.expr(&args[1].1, Some(&Ty::USIZE))?;
                        return Ok(self.value(
                            raw_ty,
                            Rvalue::Builtin(Builtin::PtrAdd, vec![ptr, count]),
                            span,
                        ));
                    }
                    _ => {}
                }
            }
            if self.unsafe_depth == 0 {
                return Err(Diagnostic::new(
                    "E0601",
                    span,
                    "raw operation requires an unsafe block",
                ));
            }
            arity(args.len(), 2, span)?;
            let ptr = self.expr(&args[0].1, None)?;
            let Ty::Raw(m, t) = self.ty(ptr) else {
                return Err(Diagnostic::new("E0301", span, "expected a raw pointer"));
            };
            if module == "core.ptr"
                && method == "write"
                && m
                && self.world.copy(&t)
                && !self.world.has_ref(&t)
            {
                let v = self.expr(&args[1].1, Some(&t))?;
                return Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::RawWrite, vec![ptr, v]),
                    span,
                ));
            }
            if module == "core.slice"
                && method == "from_raw_parts"
                && self.world.copy(&t)
                && !self.world.has_ref(&t)
            {
                let len = self.expr(&args[1].1, Some(&Ty::USIZE))?;
                return Ok(self.value(
                    Ty::Slice(t).reference(false),
                    Rvalue::Builtin(Builtin::RawSlice, vec![ptr, len]),
                    span,
                ));
            }
            return Err(Diagnostic::unsupported(span, "this raw operation"));
        }
        if let Some(name) = &path
            && self.lookup(name).is_none()
            && let Some(value) = self.constructor(name, Some(args), expected, span)?
        {
            return Ok(value);
        }
        if args.iter().any(|a| a.0.is_some()) {
            if let Some(name) = &path
                && self.lookup(name).is_none()
                && self.world.functions.contains_key(name)
                && !name.ends_with(".__drop")
            {
                return self.invoke(name, None, args, span);
            }
            if let ExprKind::Field(base, field) = &callee.kind
                && !self.is_static_path(callee)
            {
                let obj = self.storage(base, true)?.auto(span)?;
                let ty = self.inf.defaulted(&obj.ty);
                if !matches!(ty, Ty::Dyn(_))
                    && self
                        .world
                        .resolve_method_for_ty(&ty, &field.kind, None, field.span)?
                        .is_some()
                {
                    return self.method(obj, field, args, expected, span);
                }
            }
            super::arguments::positional(args)?;
        }
        if let Some(name) = &path {
            if self.lookup(name).is_some() || self.guard_storage(name).is_some() {
                let obj = self.storage(callee, true)?;
                return self.call_value(obj, args, span);
            }
            if matches!(
                name.as_str(),
                "String.new"
                    | "String.with_capacity"
                    | "String.from"
                    | "String.from_utf8"
                    | "Vec.new"
                    | "Vec.with_capacity"
                    | "Box.new"
                    | "VecIntoIter.new"
            ) {
                return self.alloc_fn(name, args, expected, span);
            }
            if name.ends_with(".__drop") {
                return Err(Diagnostic::new(
                    "E0401",
                    span,
                    "use drop(value) to destroy a value",
                ));
            }
            if self.world.functions.contains_key(name) {
                return self.invoke(name, None, args, span);
            }
            if let Some((owner, method)) = name.rsplit_once('.') {
                let resolved_key = if let Some(ty) = self
                    .sig
                    .params
                    .get(owner)
                    .cloned()
                    .or_else(|| Ty::primitive(owner))
                {
                    self.world.resolve_method_for_ty(&ty, method, None, span)?
                } else if self.world.defs.contains_key(owner) {
                    let mut inherent = vec![];
                    let mut traits = vec![];
                    for imp in &self.world.traits.impls {
                        if let Ty::Adt(n, _) = &imp.target
                            && n == owner
                            && let Some(k) = imp.methods.get(method)
                        {
                            if imp.trait_name.is_none() {
                                inherent.push((imp, k.clone()));
                            } else {
                                traits.push((imp, k.clone()));
                            }
                        }
                    }
                    let hits = if !inherent.is_empty() {
                        inherent
                    } else {
                        traits
                    };
                    if hits.len() > 1 {
                        let mut error = Diagnostic::new(
                            "E0503",
                            span,
                            format!(
                                "more than one implementation supplies '{method}' for '{owner}'"
                            ),
                        );
                        for (imp, k) in hits {
                            let label = imp
                                .trait_name
                                .as_deref()
                                .map(|t| format!("candidate from {t}"))
                                .unwrap_or_else(|| format!("candidate on {}", imp.target));
                            error = error.label(
                                self.world.items.get(&k).map(|i| i.span).unwrap_or(imp.span),
                                label,
                            );
                        }
                        return Err(error);
                    }
                    hits.into_iter().next().map(|(_, k)| k)
                } else {
                    None
                };
                if let Some(key) = resolved_key
                    && matches!(&self.world.items[&key].kind, ItemKind::Function(f) if f.args.first().is_none_or(|a|a.0.kind!="self"))
                {
                    return self.invoke(&key, None, args, span);
                }
            }
        }
        if let Some((name, method)) = path.as_deref().and_then(|p| p.rsplit_once('.'))
            && matches!(
                self.world.items.get(name).map(|i| &i.kind),
                Some(ItemKind::Trait(_))
            )
        {
            let Some((_, first)) = args.first() else {
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    "explicit trait call needs a receiver",
                ));
            };
            let receiver = self.expr(first, None)?;
            let recv_ty = self.inf.defaulted(&self.ty(receiver));
            let inner = if let Ty::Ref(_, t) = &recv_ty {
                t.as_ref()
            } else {
                &recv_ty
            };
            let key = self.resolve_method_for_ty(inner, method, Some(name), span)?;
            let sig = &self.world.functions[&key];
            if sig.args.is_empty()
                || !matches!(&self.world.items[&key].kind,ItemKind::Function(f) if f.args[0].0.kind=="self")
            {
                return Err(Diagnostic::new(
                    "E0501",
                    span,
                    "expected a trait method with self",
                ));
            }
            let mut obj = Storage::temp(receiver, recv_ty.clone());
            if let Ty::Ref(m, _) = sig.args[0] {
                if !matches!(recv_ty,Ty::Ref(orig,_) if orig==m) {
                    return Err(Diagnostic::new(
                        "E0301",
                        first.span,
                        "pass a reference matching the trait receiver",
                    ));
                }
                obj = obj.deref(span, false)?;
            } else if matches!(recv_ty, Ty::Ref(..)) {
                return Err(Diagnostic::new(
                    "E0301",
                    first.span,
                    "expected an owned receiver",
                ));
            }
            return self.invoke(&key, Some(obj), &args[1..], span);
        }
        // Qualified prelude operations cannot be shadowed by a caller's
        // free function of the same name.
        let qualified = matches!(
            path.as_deref(),
            Some(
                "core.mem.take"
                    | "core.mem.swap"
                    | "core.mem.replace"
                    | "core.mem.drop"
                    | "core.mem.assert"
            )
        );
        let path = if qualified {
            path.map(|s| s["core.mem.".len()..].to_owned())
        } else {
            path
        };
        if path.as_deref() == Some("take") {
            arity(args.len(), 1, span)?;
            let a = self.expr(&args[0].1, None)?;
            let Ty::Ref(true, t) = self.ty(a) else {
                return Err(Diagnostic::new(
                    "E0402",
                    span,
                    "take requires an exclusive reference",
                ));
            };
            let empty = if t.is_adt("Option") {
                self.value((*t).clone(), Rvalue::Aggregate(Some(0), vec![]), span)
            } else if t.is_adt("Vec") || t.is_adt("String") {
                self.alloc_fn(
                    if t.is_adt("Vec") {
                        "Vec.new"
                    } else {
                        "String.new"
                    },
                    &[],
                    Some(&t),
                    span,
                )?
            } else {
                return Err(Diagnostic::new(
                    "E0301",
                    span,
                    "take expects an Option, Vec or String",
                ));
            };
            return Ok(self.value(*t, Rvalue::Builtin(Builtin::Replace, vec![a, empty]), span));
        }
        if let Some(op @ ("replace" | "swap")) = path.as_deref() {
            arity(args.len(), 2, span)?;
            let a = self.expr(&args[0].1, None)?;
            let Ty::Ref(true, t) = self.ty(a) else {
                return Err(Diagnostic::new(
                    "E0402",
                    span,
                    "expected an exclusive reference to a mutable place",
                ));
            };
            self.world.ensure_sized(&t, span)?;
            if self.world.has_ref(&t) {
                return Err(Diagnostic::unsupported(
                    span,
                    "exchanging reference-bearing values",
                ));
            }
            let (builtin, want, out) = if op == "swap" {
                (Builtin::Swap, self.ty(a), Ty::Unit)
            } else {
                (Builtin::Replace, (*t).clone(), *t)
            };
            let b = self.expr(&args[1].1, Some(&want))?;
            return Ok(self.value(out, Rvalue::Builtin(builtin, vec![a, b]), span));
        }
        if let Some(op @ ("size_of" | "align_of" | "offset_of")) = path.as_deref() {
            let number = self
                .world
                .layout_query(op, args, span, &self.sig.params, &mut vec![])?;
            return Ok(self.constant(Ty::USIZE, Constant::Int(u128::from(number)), span));
        }
        if path.as_deref() == Some("cfg") {
            let enabled = self.world.config.query_flag(args, span)?;
            return Ok(self.constant(Ty::Bool, Constant::Bool(enabled), span));
        }
        if !qualified && let ExprKind::Field(base, field) = &callee.kind {
            if let Some(name) = base.path()
                && let Some(target) = Ty::primitive(&name)
            {
                return self.primitive_fn(&target, &field.kind, args, span);
            }
            let obj = self.storage(base, true)?;
            let mut field_obj = obj.clone().auto(span)?;
            if let Some((def, _)) = self.world.def(&field_obj.ty)
                && let Some(i) = def.fields.iter().position(|m| m.name == field.kind)
            {
                if !def.fields[i].public && def.fields[i].span.file != span.file {
                    return Err(Diagnostic::new("E0210", field.span, "field is private"));
                }
                field_obj.ty = self.world.fields(&field_obj.ty)[i].clone();
                field_obj.place.path.push(Projection::Field(i));
                return self.call_value(field_obj, args, span);
            }
            return self.method(obj, field, args, expected, span);
        }
        let Some(name) = path else {
            let obj = self.storage(callee, true)?;
            return self.call_value(obj, args, span);
        };
        let (builtin, input, output) = match name.as_str() {
            "print" | "eprint" => {
                self.world.require(Layer::Std, span, &name)?;
                (Builtin::Print(name == "eprint"), None, Ty::Unit)
            }
            "assert" => (Builtin::Assert, Some(Ty::Bool), Ty::Unit),
            "panic" => (Builtin::Panic, Some(Ty::text()), Ty::Never),
            "drop" => (Builtin::Drop, None, Ty::Unit),
            _ => return Err(unknown(&name, callee.span)),
        };
        arity(args.len(), 1, span)?;
        let x = &args[0].1;
        let value = if matches!(builtin, Builtin::Print(_)) {
            self.print_arg(x)?
        } else {
            self.expr(x, input.as_ref())?
        };
        Ok(self.value(output, Rvalue::Builtin(builtin, vec![value]), span))
    }
    pub(super) fn print_arg(&mut self, x: &Expr) -> DResult<Local> {
        let s = self.storage(x, true)?;
        // Only primitives have a native print ABI. Resolve an explicit Display
        // implementation before emitting Print or FormatAppend, including
        // when rechecking a generic body with its concrete substitution.
        if !s.ty.displayable() && self.world.satisfies(&s.ty, "Display") {
            let mut receiver = s.clone();
            while matches!(receiver.ty, Ty::Ref(..)) {
                receiver = receiver.deref(x.span, false)?;
            }
            if !matches!(receiver.ty, Ty::Param(_)) {
                let key =
                    self.resolve_method_for_ty(&receiver.ty, "display", Some("Display"), x.span)?;
                let id = self.invoke(&key, Some(receiver), &[], x.span)?;
                return self.borrow_storage(Storage::temp(id, Ty::string()), false, None, x.span);
            }
        }
        if matches!(s.ty, Ty::Ref(true, _)) {
            let referent = s.deref(x.span, false)?;
            return self.borrow_storage(referent, false, None, x.span);
        }
        if self.world.copy(&s.ty) {
            self.read_storage(s, x.span, None)
        } else {
            self.borrow_storage(s, false, None, x.span)
        }
    }
    pub(super) fn call_substitutions(&mut self, sig: &Signature, span: Span) -> Substitution {
        let mut substitutions = Substitution::new();
        for (key, t) in &sig.params {
            if key != "Self"
                && !key.contains('.')
                && let Ty::Param(id) = t
            {
                substitutions.insert(id.clone(), self.inf.fresh(Class::Any, span));
                if let Some(bounds) = self.world.traits.bounds.get(id) {
                    for bound in bounds {
                        if let Some(fields) = self
                            .world
                            .traits
                            .projection_by_trait
                            .get(&(id.clone(), bound.clone()))
                        {
                            for (name, t) in fields {
                                let field = format!("{id}.{name}");
                                if *t == Ty::Param(field.clone()) {
                                    substitutions
                                        .entry(field)
                                        .or_insert_with(|| self.inf.fresh(Class::Any, span));
                                }
                            }
                        }
                    }
                }
            }
        }
        substitutions
    }
    pub(super) fn invoke(
        &mut self,
        name: &str,
        receiver: Option<Storage>,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        let sig = &self.world.functions[name];
        let skip = usize::from(receiver.is_some());
        if skip > sig.args.len() {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "associated function has no receiver",
            ));
        }
        let variadic = sig.import.is_some() && self.world.items[name].attr("variadic").is_some();
        if sig.import.is_some() || sig.export.is_some() {
            super::arguments::positional(args)?;
            if !variadic || args.len() < sig.args.len() {
                arity(args.len(), sig.args.len() - skip, span)?;
            }
        }
        if sig.unsafe_ && self.unsafe_depth == 0 {
            return Err(Diagnostic::new(
                "E0601",
                span,
                "unsafe call requires an explicit unsafe block",
            ));
        }
        let substitutions = self.call_substitutions(sig, span);
        let mut values = vec![];
        if let Some(obj) = receiver {
            let target = sig.args[0].substitute(&substitutions);
            let expected = &target;
            let value = if let Ty::Ref(m, inner) = expected {
                self.borrow_storage(obj, *m, Some(inner), span)?
            } else {
                self.read_storage(obj, span, Some(expected))?
            };
            self.expect(value, expected, span)?;
            values.push(value);
        }
        let fixed = if variadic {
            &args[..sig.args.len()]
        } else {
            args
        };
        values.extend(self.call_arguments(name, skip, fixed, &substitutions, span)?);
        if variadic {
            for (_, e) in &args[sig.args.len()..] {
                let id = self.expr(e, None)?;
                let t = self.inf.defaulted(&self.ty(id));
                if !matches!(t, Ty::Float(_) | Ty::Raw(..))
                    && !matches!(t,Ty::Int(i) if i.bits != 128)
                {
                    return Err(Diagnostic::new(
                        "E0610",
                        e.span,
                        "C variadic arguments require integers up to 64 bits, floats or raw pointers",
                    ));
                }
                self.expect(id, &t, e.span)?;
                values.push(id);
            }
            return Ok(self.value(
                sig.output.clone(),
                Rvalue::Builtin(Builtin::System(SystemOp::Variadic(name.into())), values),
                span,
            ));
        }
        let ret_ty = sig.output.substitute(&substitutions);
        let result_ty = if sig.async_ {
            Ty::Future(Box::new(FutureInfo {
                symbol: name.into(),
                output: ret_ty,
                send: true,
                // Borrow checking precedes the fixed point in async_lower. The
                // unpolled frame already owns each argument and its loans.
                static_: values.iter().all(|&arg| !self.world.has_ref(&self.ty(arg))),
            }))
        } else {
            ret_ty
        };
        let result = self.value(result_ty, Rvalue::Call(name.into(), values), span);
        if !substitutions.is_empty() {
            self.body.instances.insert(result, substitutions);
        }
        Ok(result)
    }
    pub(super) fn method(
        &mut self,
        obj: Storage,
        field: &Name,
        args: &[(Option<Name>, Expr)],
        _expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        let name = field.kind.as_str();
        if name == "__drop" {
            return Err(Diagnostic::new(
                "E0401",
                span,
                "use drop(value) to destroy a value",
            ));
        }
        let obj = obj.auto(span)?;
        let ty = self.inf.defaulted(&obj.ty);
        if let Ty::Dyn(interface) = &ty {
            let methods = self.world.object_methods(interface, span)?;
            let index = methods
                .iter()
                .position(|m| m.name.kind == name)
                .ok_or_else(|| unknown(name, field.span))?;
            let key =
                self.resolve_method(&format!("__trait_{interface}"), name, Some(interface), span)?;
            let sig = &self.world.functions[&key];
            arity(args.len(), sig.args.len() - 1, span)?;
            let mut values = vec![self.borrow_storage(
                obj,
                matches!(sig.args[0], Ty::Ref(true, _)),
                None,
                span,
            )?];
            for ((_, arg), t) in args.iter().zip(&sig.args[1..]) {
                values.push(self.expr(arg, Some(t))?)
            }
            return Ok(self.value(sig.output.clone(), Rvalue::Virtual(index, values), span));
        }
        if (ty.is_adt("Option") || ty.is_adt("Result"))
            && let Some(result) = self.outcome_method(&obj, name, args, span)?
        {
            return Ok(result);
        }
        if name == "is_null" && matches!(ty, Ty::Raw(..)) {
            arity(args.len(), 0, span)?;
            let id = self.read_storage(obj, span, None)?;
            return Ok(self.value(Ty::Bool, Rvalue::Builtin(Builtin::IsNull, vec![id]), span));
        }
        if name == "split_at_mut"
            && let Some(elem) = ty.sequence_item()
        {
            arity(args.len(), 1, span)?;
            obj.writable(&self.body, span)?;
            let slice = Ty::Slice(Box::new(elem.clone())).reference(true);
            let view = self.value(slice.clone(), Rvalue::Slice(true, obj.place, None), span);
            let pivot = self.expr(&args[0].1, Some(&Ty::USIZE))?;
            return Ok(self.value(
                Ty::Tuple(vec![slice.clone(), slice]),
                Rvalue::Builtin(Builtin::Split, vec![view, pivot]),
                span,
            ));
        }
        if matches!(name, "get" | "get_mut" | "get_range")
            && (ty.sequence_item().is_some()
                || (name == "get_range" && (ty == Ty::Str || ty.is_adt("String"))))
        {
            arity(args.len(), 1, span)?;
            let mutable = name == "get_mut";
            let range = name == "get_range";
            let (view, item) = if let Some(elem) = ty.sequence_item() {
                if mutable {
                    obj.writable(&self.body, span)?;
                }
                let slice = Ty::Slice(Box::new(elem.clone())).reference(mutable);
                let view = self.value(slice.clone(), Rvalue::Slice(mutable, obj.place, None), span);
                (
                    view,
                    if range {
                        slice
                    } else {
                        elem.clone().reference(mutable)
                    },
                )
            } else {
                (
                    self.value(Ty::text(), Rvalue::View(obj.place), span),
                    Ty::text(),
                )
            };
            let index = &args[0].1;
            let call = if range {
                let ExprKind::Binary(op, lo, hi) = &index.kind else {
                    return Err(Diagnostic::new(
                        "E0301",
                        index.span,
                        "expected a half-open range 'start..end'",
                    ));
                };
                if op != ".." {
                    return Err(Diagnostic::new(
                        "E0301",
                        index.span,
                        "expected a half-open range 'start..end'",
                    ));
                }
                let lo = self.expr(lo, Some(&Ty::USIZE))?;
                let hi = self.expr(hi, Some(&Ty::USIZE))?;
                Rvalue::Builtin(Builtin::GetRange, vec![view, lo, hi])
            } else {
                let at = self.expr(index, Some(&Ty::USIZE))?;
                Rvalue::Builtin(Builtin::Get, vec![view, at])
            };
            return Ok(self.value(Ty::option(item), call, span));
        }
        if ty.is_adt("IoError") {
            let (builtin, output) = match name {
                "code" => (Builtin::IoErrorCode, Ty::I32),
                "is_not_found" => (Builtin::IoErrorIs("not_found"), Ty::Bool),
                "is_timed_out" => (Builtin::IoErrorIs("timed_out"), Ty::Bool),
                "is_would_block" => (Builtin::IoErrorIs("would_block"), Ty::Bool),
                "is_permission_denied" => (Builtin::IoErrorIs("permission_denied"), Ty::Bool),
                "is_already_exists" => (Builtin::IoErrorIs("already_exists"), Ty::Bool),
                _ => {
                    return Err(Diagnostic::new(
                        "E0201",
                        field.span,
                        format!("'IoError' has no method '{name}'"),
                    ));
                }
            };
            arity(args.len(), 0, span)?;
            let recv = self.borrow_storage(obj, false, None, span)?;
            return Ok(self.value(output, Rvalue::Builtin(builtin, vec![recv]), span));
        }
        if let Ty::Adt(adt, elems) = &ty
            && adt == "VecIntoIter"
        {
            let elem = elems[0].clone();
            match name {
                "next" | "next_back" => {
                    arity(args.len(), 0, span)?;
                    let recv = self.borrow_storage(obj, true, None, span)?;
                    let op = if name == "next" {
                        Builtin::VecIntoIterNext
                    } else {
                        Builtin::VecIntoIterNextBack
                    };
                    return Ok(self.value(Ty::option(elem), Rvalue::Builtin(op, vec![recv]), span));
                }
                "len" | "is_empty" => {
                    arity(args.len(), 0, span)?;
                    let recv = self.borrow_storage(obj, false, None, span)?;
                    let len = self.value(
                        Ty::USIZE,
                        Rvalue::Builtin(Builtin::VecIntoIterLen, vec![recv]),
                        span,
                    );
                    if name == "len" {
                        return Ok(len);
                    }
                    let zero = self.constant(Ty::USIZE, Constant::Int(0), span);
                    return Ok(self.value(Ty::Bool, Rvalue::Binary("==".into(), len, zero), span));
                }
                _ => {}
            }
        }
        if let Ty::Adt(adt, elems) = &ty
            && adt == "SliceIterMut"
            && matches!(name, "next" | "next_back")
        {
            arity(args.len(), 0, span)?;
            let recv = self.borrow_storage(obj, true, None, span)?;
            let op = if name == "next" {
                Builtin::SliceIterMutNext
            } else {
                Builtin::SliceIterMutNextBack
            };
            let elem = elems[0].clone().reference(true);
            return Ok(self.value(Ty::option(elem), Rvalue::Builtin(op, vec![recv]), span));
        }
        if name == "as_ptr"
            && let Some(elem) = ty.sequence_item()
        {
            arity(args.len(), 0, span)?;
            let slice = self.value(
                Ty::Slice(Box::new(elem.clone())).reference(false),
                Rvalue::Slice(false, obj.place, None),
                span,
            );
            return Ok(self.value(
                Ty::Raw(false, Box::new(elem.clone())),
                Rvalue::Builtin(Builtin::Pointer, vec![slice]),
                span,
            ));
        }
        if name == "as_mut_ptr"
            && let Some(elem) = ty.sequence_item()
        {
            arity(args.len(), 0, span)?;
            obj.writable(&self.body, span)?;
            let slice = self.value(
                Ty::Slice(Box::new(elem.clone())).reference(true),
                Rvalue::Slice(true, obj.place, None),
                span,
            );
            return Ok(self.value(
                Ty::Raw(true, Box::new(elem.clone())),
                Rvalue::Builtin(Builtin::PointerMut, vec![slice]),
                span,
            ));
        }
        if let Some(key) = self
            .world
            .resolve_method_for_ty(&ty, name, None, field.span)?
        {
            if let Some(item) = self.world.items.get(&key)
                && item.span.file != span.file
                && !item.public
            {
                return Err(Diagnostic::new("E0210", span, "method is private")
                    .label(item.name.span, "declared here"));
            }
            if let Some(Item {
                kind: ItemKind::Function(f),
                ..
            }) = self.world.items.get(&key)
            {
                if f.args.first().is_none_or(|a| a.0.kind != "self") {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        "use the type name to call this associated function",
                    ));
                }
                return self.invoke(&key, Some(obj), args, span);
            }
        }
        if matches!(name, "len" | "is_empty")
            && (ty.sequence_item().is_some() || ty == Ty::Str || ty.is_adt("String"))
        {
            arity(args.len(), 0, span)?;
            let len = self.value(Ty::USIZE, Rvalue::Len(obj.place), span);
            if name == "len" {
                return Ok(len);
            }
            let zero = self.constant(Ty::USIZE, Constant::Int(0), span);
            return Ok(self.value(Ty::Bool, Rvalue::Binary("==".into(), len, zero), span));
        }
        if name == "clone" && self.world.copy(&ty) {
            arity(args.len(), 0, span)?;
            return self.read_storage(obj, span, None);
        }
        if ty == Ty::Str || ty.is_adt("String") {
            if name == "parse_f64" {
                self.world.require(Layer::Std, span, name)?;
                arity(args.len(), 0, span)?;
                let view = self.value(Ty::text(), Rvalue::View(obj.place), span);
                return Ok(self.value(
                    Ty::option(Ty::Float(64)),
                    Rvalue::Builtin(Builtin::ParseFloat, vec![view]),
                    span,
                ));
            }
            if matches!(name, "bytes" | "trim") {
                arity(args.len(), 0, span)?;
                let view = self.value(Ty::text(), Rvalue::View(obj.place), span);
                return Ok(if name == "bytes" {
                    self.value(
                        Ty::Slice(Box::new(Ty::U8)).reference(false),
                        Rvalue::Read(Place::new(view)),
                        span,
                    )
                } else {
                    self.value(Ty::text(), Rvalue::Builtin(Builtin::Trim, vec![view]), span)
                });
            }
            let case = matches!(name, "to_ascii_lowercase" | "to_ascii_uppercase");
            let method = match name {
                "replace" => "replace_text",
                _ if case => "ascii_case",
                "ascii_case" | "replace_text" => "",
                _ => name,
            };
            let key = format!("__core.{method}");
            if let Some(sig) = self.world.functions.get(&key) {
                arity(args.len(), sig.args.len() - 1 - usize::from(case), span)?;
                let mut values = vec![self.value(Ty::text(), Rvalue::View(obj.place), span)];
                for ((_, e), ty) in args.iter().zip(&sig.args[1..]) {
                    values.push(self.expr(e, Some(ty))?);
                }
                if case {
                    values.push(self.constant(
                        Ty::Bool,
                        Constant::Bool(name == "to_ascii_uppercase"),
                        span,
                    ));
                }
                return Ok(self.value(sig.output.clone(), Rvalue::Call(key, values), span));
            }
        }
        if name == "discriminant"
            && let Some((def, _)) = self.world.def(&ty)
            && def.is_enum()
            && let Some(tag) = def.repr.as_deref().and_then(Ty::primitive)
        {
            arity(args.len(), 0, span)?;
            return Ok(self.value(tag, Rvalue::Tag(obj.place), span));
        }
        if ty.is_adt("Vec") && name == "contains" {
            arity(args.len(), 1, span)?;
            return self.contains_item(obj, &args[0].1, span);
        }
        if ty.is_buffer()
            && let Some(value) = self.buffer_method(&obj, name, args, span)?
        {
            return Ok(value);
        }
        if name == "to_string" && (ty.numeric() || matches!(ty, Ty::Bool | Ty::Char)) {
            arity(args.len(), 0, span)?;
            let value = self.read_storage(obj, span, None)?;
            let buffer = self.alloc_fn("String.new", &[], None, span)?;
            let recv = self.value(
                Ty::string().reference(true),
                Rvalue::Borrow(true, Place::new(buffer)),
                span,
            );
            self.value(
                Ty::Unit,
                Rvalue::Builtin(
                    Builtin::FormatAppend(FormatSpec::default()),
                    vec![recv, value],
                ),
                span,
            );
            return Ok(buffer);
        }
        if ty.numeric() {
            if let Some(op @ ("add" | "sub" | "mul" | "div" | "rem")) =
                name.strip_prefix("checked_")
                && matches!(ty, Ty::Int(_))
            {
                arity(args.len(), 1, span)?;
                let a = self.read_storage(obj, span, None)?;
                let b = self.expr(&args[0].1, Some(&self.ty(a)))?;
                return Ok(self.value(
                    Ty::option(self.ty(a)),
                    Rvalue::Builtin(Builtin::Checked(op.into()), vec![a, b]),
                    span,
                ));
            }
            let kind = if let Some(op) = name.strip_prefix("wrapping_") {
                Some((false, op))
            } else {
                name.strip_prefix("saturating_").map(|op| (true, op))
            };
            if let Some((saturate, op @ ("add" | "sub" | "mul"))) = kind
                && matches!(ty, Ty::Int(_))
            {
                arity(args.len(), 1, span)?;
                let a = self.read_storage(obj, span, None)?;
                let b = self.expr(&args[0].1, Some(&self.ty(a)))?;
                let op = if saturate {
                    Builtin::Saturating(op.into())
                } else {
                    Builtin::Wrapping(op.into())
                };
                return Ok(self.value(self.ty(a), Rvalue::Builtin(op, vec![a, b]), span));
            }
            if name == "trunc_i32" && matches!(ty, Ty::Float(_)) {
                arity(args.len(), 0, span)?;
                let x = self.read_storage(obj, span, None)?;
                return Ok(self.value(
                    Ty::option(Ty::I32),
                    Rvalue::Builtin(Builtin::TruncI32, vec![x]),
                    span,
                ));
            }
            let output = match (name, &ty) {
                ("to_f64", Ty::Int(_)) => Some(Ty::Float(64)),
                ("to_bits", Ty::Float(w)) => Some(Ty::Int(Int {
                    bits: *w,
                    signed: false,
                })),
                (s, Ty::Int(_)) if s.starts_with("truncate_") => {
                    Ty::primitive(&s[9..]).filter(|t| matches!(t, Ty::Int(_)))
                }
                _ => None,
            };
            if let Some(out) = output {
                arity(args.len(), 0, span)?;
                let arg = self.read_storage(obj, span, None)?;
                return Ok(self.value(
                    out,
                    Rvalue::Builtin(
                        if matches!(name, "from_bits" | "to_bits") {
                            Builtin::Bits
                        } else {
                            Builtin::Convert
                        },
                        vec![arg],
                    ),
                    span,
                ));
            }
        }
        Err(Diagnostic::new(
            "E0201",
            field.span,
            format!("'{ty}' has no method '{name}'"),
        ))
    }
    fn primitive_fn(
        &mut self,
        target: &Ty,
        name: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        arity(args.len(), 1, span)?;
        if name == "from_u32" && *target == Ty::Char {
            let x = self.expr(&args[0].1, Some(&Ty::U32))?;
            return Ok(self.value(
                Ty::option(Ty::Char),
                Rvalue::Builtin(Builtin::ScalarFromU32, vec![x]),
                span,
            ));
        }
        let want = if name == "from_bits"
            && let Ty::Float(w) = target
        {
            Some(Ty::Int(Int {
                bits: *w,
                signed: false,
            }))
        } else {
            None
        };
        let arg = self.expr(&args[0].1, want.as_ref())?;
        let from = self.inf.defaulted(self.body.ty(arg));
        self.expect(arg, &from, args[0].1.span)?;
        let ptr = self.world.config.pointer_width;
        if name == "try_from" && matches!((&from, target), (Ty::Int(_), Ty::Int(_))) {
            let result = Ty::result(target.clone(), Ty::adt("RangeError", vec![]));
            return Ok(self.value(result, Rvalue::Builtin(Builtin::TryFrom, vec![arg]), span));
        }
        let valid = match (name, &from, target) {
            ("from", Ty::Int(a), Ty::Int(b)) => {
                (!a.signed || b.signed) && (*a).max(ptr) <= (*b).max(ptr)
            }
            ("from_bits", Ty::Int(i), Ty::Float(w)) => !i.signed && i.bits == *w,
            ("from", Ty::Float(32), Ty::Float(64)) => true,
            _ => false,
        };
        if !valid {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("cannot use {target}.{name} with {from}"),
            ));
        }
        Ok(self.value(
            target.clone(),
            Rvalue::Builtin(
                if matches!(name, "from_bits" | "to_bits") {
                    Builtin::Bits
                } else {
                    Builtin::Convert
                },
                vec![arg],
            ),
            span,
        ))
    }
}
