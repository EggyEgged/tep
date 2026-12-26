//! LLVM IR lowering for `SyncOp` primitives, atomics, cell types, and drop glue.
use super::*;

fn atomic_c_suffix(kind: &str, word: &'static str) -> Result<(&'static str, &'static str)> {
    Ok(match kind {
        "AtomicBool" => ("bool", "i8"),
        "AtomicI32" => ("i32", "i32"),
        "AtomicI64" => ("i64", "i64"),
        "AtomicU32" => ("u32", "i32"),
        "AtomicU64" => ("u64", "i64"),
        "AtomicIsize" => ("isize", word),
        "AtomicUsize" => ("usize", word),
        "AtomicPtr" => ("ptr", "ptr"),
        _ => bail!("expected atomic type, found {kind}"),
    })
}

fn atomic_lock_free_symbol(code: u128) -> Result<&'static str> {
    Ok(match code {
        0 => "tep_rt_atomic_bool_is_lock_free",
        1 => "tep_rt_atomic_i32_is_lock_free",
        2 => "tep_rt_atomic_i64_is_lock_free",
        3 => "tep_rt_atomic_u32_is_lock_free",
        4 => "tep_rt_atomic_u64_is_lock_free",
        5 => "tep_rt_atomic_isize_is_lock_free",
        6 => "tep_rt_atomic_usize_is_lock_free",
        7 => "tep_rt_atomic_ptr_is_lock_free",
        _ => bail!("invalid atomic lock-free tag {code}"),
    })
}

fn const_int_local(body: &Body, id: Local) -> Result<u128> {
    for block in &body.blocks {
        for inst in &block.stmts {
            if let Op::Set(dst, Rvalue::Constant(Constant::Int(n))) = &inst.kind
                && dst.base == id
                && dst.path.is_empty()
            {
                return Ok(*n);
            }
        }
    }
    bail!("expected constant integer local %l{id}")
}

fn sanitize_label(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl Emitter<'_> {
    fn sync_align_expr(&self, ty: &str) -> String {
        let word = self.word();
        format!("ptrtoint (ptr getelementptr ({{ i1, {ty} }}, ptr null, i32 0, i32 1) to {word})")
    }

    // The runtime aligns the payload immediately after TepArc. Let LLVM
    // fold that layout expression into the address instead of re-reading
    // the header on every access to a contended cache line.
    pub(super) fn arc_data(&mut self, handle: &str, elem: &Ty) -> String {
        self.declare("ptr @tep_rt_arc_data(ptr)");
        if !self.optimize || self.ptr_width() != 64 {
            return self.reg(format!("call ptr @tep_rt_arc_data(ptr {handle})"));
        }
        let id = self.id();
        let bad = self.reg(format!("icmp eq ptr {handle}, null"));
        self.line(format!(
            "  br i1 {bad}, label %arc_null{id}, label %arc_ok{id}"
        ));
        self.line(format!("arc_null{id}:"));
        self.line("  call ptr @tep_rt_arc_data(ptr null)");
        self.line("  unreachable");
        self.line(format!("arc_ok{id}:"));
        let ty = self.ty(elem);
        self.reg(format!(
            "getelementptr inbounds {{ i64, i64, i64, i64, ptr, {ty} }}, ptr {handle}, i32 0, i32 5"
        ))
    }

    fn sync_drop_fn(&mut self, inner: &Ty) -> String {
        if self.program.world.needs_drop(inner) {
            self.drop_name(inner)
        } else {
            "null".to_owned()
        }
    }

    fn sync_ordering_i32(&mut self, body: &Body, id: Local) -> String {
        let t = body.ty(id);
        let val = self.load(body, id);
        if let Some((def, _)) = self.program.world.def(t)
            && let Some(repr) = &def.repr
        {
            return match repr.as_str() {
                "i32" | "u32" => val,
                "isize" | "usize" if self.ptr_width() == 32 => val,
                "i64" | "u64" | "isize" | "usize" => {
                    self.reg(format!("trunc {} {val} to i32", self.ty(t)))
                }
                _ => self.reg(format!("zext {} {val} to i32", self.ty(t))),
            };
        }
        let ty = self.ty(t);
        let tag = self.reg(format!("extractvalue {ty} {val}, 0"));
        self.reg(format!("zext i8 {tag} to i32"))
    }

    fn sync_guard_pair(&mut self, lock: &str, data: &str) -> String {
        let first = self.reg(format!(
            "insertvalue {{ ptr, ptr }} zeroinitializer, ptr {lock}, 0"
        ));
        self.reg(format!("insertvalue {{ ptr, ptr }} {first}, ptr {data}, 1"))
    }

    fn sync_atomic_kind(&self, body: &Body, recv: Local) -> Result<&'static str> {
        let Ty::Ref(_, inner) = body.ty(recv) else {
            bail!("expected atomic reference")
        };
        let Ty::Adt(name, _) = inner.as_ref() else {
            bail!("expected atomic ADT")
        };
        tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, name)
            .ok_or_else(|| anyhow::anyhow!("unknown atomic ADT {name}"))
    }

    fn sync_drop_moved_nonconsumed_fields(&mut self, f_ty: &Ty, f_ptr: &str) {
        let Ty::Closure(env) = f_ty else {
            return;
        };
        if !env.moved {
            return;
        }
        let env_ty = self.ty(f_ty);
        for (i, (field, mode)) in env.fields.iter().zip(&env.modes).enumerate() {
            if *mode != AccessMode::Consume && self.program.world.needs_drop(field) {
                let fp = self.reg(format!(
                    "getelementptr {env_ty}, ptr {f_ptr}, i32 0, i32 {i}"
                ));
                let dtor = self.drop_name(field);
                self.line(format!("  call void {dtor}(ptr {fp})"));
            }
        }
    }

    fn sync_closure_call_ir(
        &mut self,
        env: &Environment,
        env_ptr: &str,
        extra_args: &[(&str, &str)],
        out_ty: &str,
        counter: &mut usize,
        buf: &mut String,
    ) -> String {
        let mut next = || {
            let i = *counter;
            *counter += 1;
            format!("%t{i}")
        };
        let env_ty = self.ty(&Ty::Closure(Box::new(env.clone())));
        let mut params = Vec::with_capacity(env.fields.len() + extra_args.len());
        for (i, (field, mode)) in env.fields.iter().zip(&env.modes).enumerate() {
            let fp = next();
            let _ = writeln!(
                buf,
                "  {fp} = getelementptr {env_ty}, ptr {env_ptr}, i32 0, i32 {i}"
            );
            if *mode != AccessMode::Consume && env.moved {
                params.push(format!("ptr {fp}"));
            } else {
                let fty = self.ty(field);
                let fv = next();
                let _ = writeln!(buf, "  {fv} = load {fty}, ptr {fp}");
                params.push(format!("{fty} {fv}"));
            }
        }
        for (ty, val) in extra_args {
            params.push(format!("{ty} {val}"));
        }
        let res = next();
        let _ = writeln!(
            buf,
            "  {res} = call {out_ty} @tep.{}({})",
            env.symbol,
            params.join(", ")
        );
        res
    }

    fn sync_emit_once_trampoline(&mut self, body_name: &str, f_ty: &Ty) -> Result<String> {
        let sym = format!("@tep.sync_once.{}_{}", sanitize_label(body_name), self.id());
        let mut ir = String::new();
        let mut counter = 0usize;
        let _ = writeln!(ir, "define internal void {sym}(ptr %ctx) {{");
        let _ = writeln!(ir, "entry:");
        let _ = writeln!(
            ir,
            "  %fp = getelementptr {{ ptr, i1 }}, ptr %ctx, i32 0, i32 0"
        );
        let _ = writeln!(
            ir,
            "  %rp = getelementptr {{ ptr, i1 }}, ptr %ctx, i32 0, i32 1"
        );
        let _ = writeln!(ir, "  store i1 true, ptr %rp");
        let _ = writeln!(ir, "  %f = load ptr, ptr %fp");
        match f_ty {
            Ty::Fn(..) => {
                let _ = writeln!(ir, "  call void %f()");
            }
            Ty::Closure(env) => {
                let _ = self.sync_closure_call_ir(env, "%f", &[], "{}", &mut counter, &mut ir);
            }
            _ => bail!("Once.call_once requires callable, found {f_ty}"),
        }
        let _ = writeln!(ir, "  ret void");
        let _ = writeln!(ir, "}}");
        self.decls.insert(ir);
        Ok(sym)
    }

    fn sync_emit_oncelock_trampoline(
        &mut self,
        body_name: &str,
        f_ty: &Ty,
        elem: &Ty,
    ) -> Result<String> {
        let sym = format!(
            "@tep.sync_oncelock.{}_{}",
            sanitize_label(body_name),
            self.id()
        );
        let elem_ty = self.ty(elem);
        let mut ir = String::new();
        let mut counter = 0usize;
        let _ = writeln!(ir, "define internal void {sym}(ptr %out, ptr %ctx) {{");
        let _ = writeln!(ir, "entry:");
        let res = match f_ty {
            Ty::Fn(..) => {
                if *elem == Ty::Unit {
                    let _ = writeln!(ir, "  call void %ctx()");
                    "zeroinitializer".to_owned()
                } else {
                    let _ = writeln!(ir, "  %t0 = call {}{elem_ty} %ctx()", self.extension(elem));
                    "%t0".to_owned()
                }
            }
            Ty::Closure(env) => {
                self.sync_closure_call_ir(env, "%ctx", &[], &elem_ty, &mut counter, &mut ir)
            }
            _ => bail!("OnceLock.get_or_init requires callable, found {f_ty}"),
        };
        let _ = writeln!(ir, "  store {elem_ty} {res}, ptr %out");
        let _ = writeln!(ir, "  ret void");
        let _ = writeln!(ir, "}}");
        self.decls.insert(ir);
        Ok(sym)
    }

    fn sync_invoke_callable_inline(
        &mut self,
        body: &Body,
        f_local: Local,
        extra_args: &[(&str, &str)],
        out: &Ty,
    ) -> Result<String> {
        let out_ty = self.ty(out);
        match body.ty(f_local).clone() {
            Ty::Fn(..) => {
                let target = self.load(body, f_local);
                let params = extra_args
                    .iter()
                    .map(|(t, v)| format!("{t} {v}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                Ok(self.pointer_call(&target, &params, out))
            }
            Ty::Closure(env) => {
                let env_ptr = format!("%l{f_local}");
                let env_ty = self.ty(body.ty(f_local));
                let mut params = Vec::with_capacity(env.fields.len() + extra_args.len());
                for (i, (field, mode)) in env.fields.iter().zip(&env.modes).enumerate() {
                    let fp = self.reg(format!(
                        "getelementptr {env_ty}, ptr {env_ptr}, i32 0, i32 {i}"
                    ));
                    if *mode != AccessMode::Consume && env.moved {
                        params.push(format!("ptr {fp}"));
                    } else {
                        let fty = self.ty(field);
                        let fv = self.reg(format!("load {fty}, ptr {fp}"));
                        params.push(format!("{fty} {fv}"));
                    }
                }
                for (t, v) in extra_args {
                    params.push(format!("{t} {v}"));
                }
                Ok(self.reg(format!(
                    "call {out_ty} @tep.{}({})",
                    env.symbol,
                    params.join(", ")
                )))
            }
            other => bail!("expected callable, found {other}"),
        }
    }

    pub(super) fn drop_sync_contents(&mut self, t: &Ty) -> bool {
        let Ty::Adt(name, args) = t else {
            return false;
        };
        let Some(kind) =
            tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, name)
        else {
            return false;
        };
        match kind {
            "Arc" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_arc_drop(ptr)");
                self.line(format!("  call void @tep_rt_arc_drop(ptr {p})"));
                true
            }
            "Weak" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_weak_drop(ptr)");
                self.line(format!("  call void @tep_rt_weak_drop(ptr {p})"));
                true
            }
            "Rc" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_rc_drop(ptr)");
                self.line(format!("  call void @tep_rt_rc_drop(ptr {p})"));
                true
            }
            "Mutex" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_mutex_drop(ptr)");
                self.line(format!("  call void @tep_rt_mutex_drop(ptr {p})"));
                true
            }
            "MutexGuard" => {
                let g = self.reg("load { ptr, ptr }, ptr %self");
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {g}, 0"));
                self.declare("void @tep_rt_mutex_unlock(ptr)");
                self.line(format!("  call void @tep_rt_mutex_unlock(ptr {lock})"));
                true
            }
            "RwLock" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_rwlock_drop(ptr)");
                self.line(format!("  call void @tep_rt_rwlock_drop(ptr {p})"));
                true
            }
            "RwLockReadGuard" | "RwLockWriteGuard" => {
                let g = self.reg("load { ptr, ptr }, ptr %self");
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {g}, 0"));
                self.declare("void @tep_rt_rwlock_unlock(ptr)");
                self.line(format!("  call void @tep_rt_rwlock_unlock(ptr {lock})"));
                true
            }
            "Condvar" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_condvar_drop(ptr)");
                self.line(format!("  call void @tep_rt_condvar_drop(ptr {p})"));
                true
            }
            "Barrier" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_barrier_drop(ptr)");
                self.line(format!("  call void @tep_rt_barrier_drop(ptr {p})"));
                true
            }
            "Semaphore" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_semaphore_drop(ptr)");
                self.line(format!("  call void @tep_rt_semaphore_drop(ptr {p})"));
                true
            }
            "SemaphorePermit" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_semaphore_permit_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_semaphore_permit_drop(ptr {p})"
                ));
                true
            }
            "Once" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_once_drop(ptr)");
                self.line(format!("  call void @tep_rt_once_drop(ptr {p})"));
                true
            }
            "OnceLock" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_oncelock_drop(ptr)");
                self.line(format!("  call void @tep_rt_oncelock_drop(ptr {p})"));
                true
            }
            "Cell" => {
                if let Some(inner) = args.first()
                    && self.program.world.needs_drop(inner)
                {
                    let dtor = self.drop_name(inner);
                    self.line(format!("  call void {dtor}(ptr %self)"));
                }
                true
            }
            "RefCell" => {
                if let Some(inner) = args.first()
                    && self.program.world.needs_drop(inner)
                {
                    let ty = self.ty(t);
                    let ptr = self.reg(format!("getelementptr {ty}, ptr %self, i32 0, i32 1"));
                    let dtor = self.drop_name(inner);
                    self.line(format!("  call void {dtor}(ptr {ptr})"));
                }
                true
            }
            "AtomicBool" | "AtomicI32" | "AtomicI64" | "AtomicU32" | "AtomicU64"
            | "AtomicIsize" | "AtomicUsize" | "AtomicPtr" | "BarrierWaitResult" => true,
            _ => false,
        }
    }

    pub(super) fn sync_op(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &SyncOp,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        let int_arg = self.runtime_arg("i32");
        let int_result = self.runtime_result("i32");
        let word = self.word();
        let out_ty = self.ty(out);
        match op {
            // ---------------------------------------------------------------
            // Arc / Weak
            // ---------------------------------------------------------------
            SyncOp::ArcNew => {
                let elem = body.ty(args[0]);
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.sync_align_expr(&elem_ty);
                let drop_fn = self.sync_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_arc_new(ptr, {word}, {word}, ptr)"));
                Ok(self.reg(format!(
                    "call ptr @tep_rt_arc_new(ptr %l{}, {word} {size}, {word} {align}, ptr {drop_fn})",
                    args[0]
                )))
            }
            SyncOp::ArcClone => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_arc_clone(ptr)");
                Ok(self.reg(format!("call ptr @tep_rt_arc_clone(ptr {p})")))
            }
            SyncOp::ArcDowngrade => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_arc_downgrade(ptr)");
                Ok(self.reg(format!("call ptr @tep_rt_arc_downgrade(ptr {p})")))
            }
            SyncOp::ArcStrongCount => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{word} @tep_rt_arc_strong_count(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_arc_strong_count(ptr {p})")))
            }
            SyncOp::ArcWeakCount => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{word} @tep_rt_arc_weak_count(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_arc_weak_count(ptr {p})")))
            }
            SyncOp::ArcPtrEq => {
                let r1 = self.load(body, args[0]);
                let r2 = self.load(body, args[1]);
                let p1 = self.reg(format!("load ptr, ptr {r1}"));
                let p2 = self.reg(format!("load ptr, ptr {r2}"));
                Ok(self.reg(format!("icmp eq ptr {p1}, {p2}")))
            }
            SyncOp::ArcGetMut => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_arc_get_mut(ptr)");
                let ptr = self.reg(format!("call ptr @tep_rt_arc_get_mut(ptr {p})"));
                let ok = self.reg(format!("icmp ne ptr {ptr}, null"));
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for ArcGetMut")
                };
                Ok(self.optional(&targs[0], &ok, &ptr))
            }
            SyncOp::ArcTryUnwrap => {
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Result output for ArcTryUnwrap")
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let p = self.load(body, args[0]);
                let slot = self.scratch(&elem_ty);
                self.declare(format!("{int_result} @tep_rt_arc_try_unwrap(ptr, ptr)"));
                let ok = self.reg(format!(
                    "call {int_result} @tep_rt_arc_try_unwrap(ptr {p}, ptr {slot})"
                ));
                let is_ok = self.reg(format!("icmp ne i32 {ok}, 0"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {is_ok}, label %tu_ok{id}, label %tu_err{id}"
                ));
                self.line(format!("tu_ok{id}:"));
                let val = self.reg(format!("load {elem_ty}, ptr {slot}"));
                let ok_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
                let ok_res = self.reg(format!(
                    "insertvalue {out_ty} {ok_tag}, {elem_ty} {val}, 1, 0"
                ));
                self.line(format!("  br label %tu_done{id}"));
                self.line(format!("tu_err{id}:"));
                let err_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let err_res = self.reg(format!("insertvalue {out_ty} {err_tag}, ptr {p}, 2, 0"));
                self.line(format!("  br label %tu_done{id}"));
                self.line(format!("tu_done{id}:"));
                Ok(self.reg(format!(
                    "phi {out_ty} [ {ok_res}, %tu_ok{id} ], [ {err_res}, %tu_err{id} ]"
                )))
            }
            SyncOp::ArcDeref => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                let Ty::Ref(_, elem) = out else {
                    bail!("expected reference output for ArcDeref")
                };
                Ok(self.arc_data(&p, elem))
            }
            SyncOp::WeakNew => {
                self.declare("ptr @tep_rt_weak_new()");
                Ok(self.reg("call ptr @tep_rt_weak_new()"))
            }
            SyncOp::WeakClone => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_weak_clone(ptr)");
                Ok(self.reg(format!("call ptr @tep_rt_weak_clone(ptr {p})")))
            }
            SyncOp::WeakUpgrade => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_weak_upgrade(ptr)");
                let arc = self.reg(format!("call ptr @tep_rt_weak_upgrade(ptr {p})"));
                let ok = self.reg(format!("icmp ne ptr {arc}, null"));
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for WeakUpgrade")
                };
                Ok(self.optional(&targs[0], &ok, &arc))
            }
            SyncOp::WeakStrongCount => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{word} @tep_rt_weak_strong_count(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_weak_strong_count(ptr {p})")))
            }
            SyncOp::WeakWeakCount => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{word} @tep_rt_weak_weak_count(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_weak_weak_count(ptr {p})")))
            }

            // ---------------------------------------------------------------
            // Rc
            // ---------------------------------------------------------------
            SyncOp::RcNew => {
                let elem = body.ty(args[0]);
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.sync_align_expr(&elem_ty);
                let drop_fn = self.sync_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_rc_new(ptr, {word}, {word}, ptr)"));
                Ok(self.reg(format!(
                    "call ptr @tep_rt_rc_new(ptr %l{}, {word} {size}, {word} {align}, ptr {drop_fn})",
                    args[0]
                )))
            }
            SyncOp::RcClone => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_rc_clone(ptr)");
                Ok(self.reg(format!("call ptr @tep_rt_rc_clone(ptr {p})")))
            }
            SyncOp::RcStrongCount => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{word} @tep_rt_rc_strong_count(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_rc_strong_count(ptr {p})")))
            }
            SyncOp::RcDeref => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_rc_data(ptr)");
                Ok(self.reg(format!("call ptr @tep_rt_rc_data(ptr {p})")))
            }

            // ---------------------------------------------------------------
            // Mutex / MutexGuard
            // ---------------------------------------------------------------
            SyncOp::MutexNew => {
                let elem = body.ty(args[0]);
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.sync_align_expr(&elem_ty);
                let drop_fn = self.sync_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_mutex_new(ptr, {word}, {word}, ptr)"));
                Ok(self.reg(format!(
                    "call ptr @tep_rt_mutex_new(ptr %l{}, {word} {size}, {word} {align}, ptr {drop_fn})",
                    args[0]
                )))
            }
            SyncOp::MutexLock => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_mutex_lock(ptr)");
                let data = self.reg(format!("call ptr @tep_rt_mutex_lock(ptr {p})"));
                Ok(self.sync_guard_pair(&p, &data))
            }
            SyncOp::MutexTryLock => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_mutex_try_lock(ptr)");
                let data = self.reg(format!("call ptr @tep_rt_mutex_try_lock(ptr {p})"));
                let ok = self.reg(format!("icmp ne ptr {data}, null"));
                let guard = self.sync_guard_pair(&p, &data);
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for MutexTryLock")
                };
                Ok(self.optional(&targs[0], &ok, &guard))
            }
            SyncOp::MutexUnlock => {
                let g = self.load(body, args[0]);
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {g}, 0"));
                self.declare("void @tep_rt_mutex_unlock(ptr)");
                self.line(format!("  call void @tep_rt_mutex_unlock(ptr {lock})"));
                Ok("zeroinitializer".into())
            }
            SyncOp::MutexIntoInner => {
                let p = self.load(body, args[0]);
                let slot = self.scratch(&out_ty);
                self.declare("void @tep_rt_mutex_into_inner(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_mutex_into_inner(ptr {p}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {out_ty}, ptr {slot}")))
            }
            SyncOp::MutexGuardDeref => {
                let r = self.load(body, args[0]);
                let field = self.reg(format!(
                    "getelementptr {{ ptr, ptr }}, ptr {r}, i32 0, i32 1"
                ));
                Ok(self.reg(format!("load ptr, ptr {field}")))
            }

            // ---------------------------------------------------------------
            // RwLock / Guards
            // ---------------------------------------------------------------
            SyncOp::RwLockNew => {
                let elem = body.ty(args[0]);
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.sync_align_expr(&elem_ty);
                let drop_fn = self.sync_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_rwlock_new(ptr, {word}, {word}, ptr)"));
                Ok(self.reg(format!(
                    "call ptr @tep_rt_rwlock_new(ptr %l{}, {word} {size}, {word} {align}, ptr {drop_fn})",
                    args[0]
                )))
            }
            SyncOp::RwLockRead | SyncOp::RwLockWrite => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                let sym = if matches!(op, SyncOp::RwLockRead) {
                    "tep_rt_rwlock_read"
                } else {
                    "tep_rt_rwlock_write"
                };
                self.declare(format!("ptr @{sym}(ptr)"));
                let data = self.reg(format!("call ptr @{sym}(ptr {p})"));
                Ok(self.sync_guard_pair(&p, &data))
            }
            SyncOp::RwLockTryRead | SyncOp::RwLockTryWrite => {
                let r = self.load(body, args[0]);
                let p = self.reg(format!("load ptr, ptr {r}"));
                let sym = if matches!(op, SyncOp::RwLockTryRead) {
                    "tep_rt_rwlock_try_read"
                } else {
                    "tep_rt_rwlock_try_write"
                };
                self.declare(format!("ptr @{sym}(ptr)"));
                let data = self.reg(format!("call ptr @{sym}(ptr {p})"));
                let ok = self.reg(format!("icmp ne ptr {data}, null"));
                let guard = self.sync_guard_pair(&p, &data);
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for RwLock try lock")
                };
                Ok(self.optional(&targs[0], &ok, &guard))
            }
            SyncOp::RwLockUnlock => {
                let g = self.load(body, args[0]);
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {g}, 0"));
                self.declare("void @tep_rt_rwlock_unlock(ptr)");
                self.line(format!("  call void @tep_rt_rwlock_unlock(ptr {lock})"));
                Ok("zeroinitializer".into())
            }
            SyncOp::RwLockIntoInner => {
                let p = self.load(body, args[0]);
                let slot = self.scratch(&out_ty);
                self.declare("void @tep_rt_rwlock_into_inner(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_rwlock_into_inner(ptr {p}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {out_ty}, ptr {slot}")))
            }
            SyncOp::RwLockGuardDeref => {
                let r = self.load(body, args[0]);
                let field = self.reg(format!(
                    "getelementptr {{ ptr, ptr }}, ptr {r}, i32 0, i32 1"
                ));
                Ok(self.reg(format!("load ptr, ptr {field}")))
            }

            // ---------------------------------------------------------------
            // Condvar
            // ---------------------------------------------------------------
            SyncOp::CondvarNew => {
                self.declare("ptr @tep_rt_condvar_new()");
                Ok(self.reg("call ptr @tep_rt_condvar_new()"))
            }
            SyncOp::CondvarWait => {
                let cv_ref = self.load(body, args[0]);
                let cv = self.reg(format!("load ptr, ptr {cv_ref}"));
                let guard = self.load(body, args[1]);
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {guard}, 0"));
                self.declare("void @tep_rt_condvar_wait(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_condvar_wait(ptr {cv}, ptr {lock})"
                ));
                Ok(guard)
            }
            SyncOp::CondvarWaitTimeoutMs => {
                let cv_ref = self.load(body, args[0]);
                let cv = self.reg(format!("load ptr, ptr {cv_ref}"));
                let guard = self.load(body, args[1]);
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {guard}, 0"));
                let ms = self.load(body, args[2]);
                self.declare(format!(
                    "{int_result} @tep_rt_condvar_wait_timeout_ms(ptr, ptr, i64)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_condvar_wait_timeout_ms(ptr {cv}, ptr {lock}, i64 {ms})"
                ));
                let timed_out = self.reg(format!("icmp ne i32 {rc}, 0"));
                let first = self.reg(format!(
                    "insertvalue {out_ty} zeroinitializer, {{ ptr, ptr }} {guard}, 0"
                ));
                Ok(self.reg(format!("insertvalue {out_ty} {first}, i1 {timed_out}, 1")))
            }
            SyncOp::CondvarNotifyOne | SyncOp::CondvarNotifyAll => {
                let cv_ref = self.load(body, args[0]);
                let cv = self.reg(format!("load ptr, ptr {cv_ref}"));
                let sym = if matches!(op, SyncOp::CondvarNotifyOne) {
                    "tep_rt_condvar_notify_one"
                } else {
                    "tep_rt_condvar_notify_all"
                };
                self.declare(format!("void @{sym}(ptr)"));
                self.line(format!("  call void @{sym}(ptr {cv})"));
                Ok("zeroinitializer".into())
            }

            // ---------------------------------------------------------------
            // Barrier
            // ---------------------------------------------------------------
            SyncOp::BarrierNew => {
                let count = self.load(body, args[0]);
                self.declare(format!("ptr @tep_rt_barrier_new({word})"));
                Ok(self.reg(format!("call ptr @tep_rt_barrier_new({word} {count})")))
            }
            SyncOp::BarrierWait => {
                let r = self.load(body, args[0]);
                let b = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{int_result} @tep_rt_barrier_wait(ptr)"));
                let rc = self.reg(format!("call {int_result} @tep_rt_barrier_wait(ptr {b})"));
                let is_leader = self.reg(format!("icmp ne i32 {rc}, 0"));
                Ok(self.reg(format!(
                    "insertvalue {out_ty} zeroinitializer, i1 {is_leader}, 0"
                )))
            }

            // ---------------------------------------------------------------
            // Semaphore
            // ---------------------------------------------------------------
            SyncOp::SemaphoreNew => {
                let initial = self.load(body, args[0]);
                self.declare(format!("ptr @tep_rt_semaphore_new({word})"));
                Ok(self.reg(format!("call ptr @tep_rt_semaphore_new({word} {initial})")))
            }
            SyncOp::SemaphoreAcquire => {
                let r = self.load(body, args[0]);
                let s = self.reg(format!("load ptr, ptr {r}"));
                self.declare("void @tep_rt_semaphore_acquire(ptr)");
                self.line(format!("  call void @tep_rt_semaphore_acquire(ptr {s})"));
                Ok(s)
            }
            SyncOp::SemaphoreTryAcquire => {
                let r = self.load(body, args[0]);
                let s = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{int_result} @tep_rt_semaphore_try_acquire(ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_semaphore_try_acquire(ptr {s})"
                ));
                let ok = self.reg(format!("icmp ne i32 {rc}, 0"));
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for SemaphoreTryAcquire")
                };
                Ok(self.optional(&targs[0], &ok, &s))
            }
            SyncOp::SemaphoreAcquireTimeoutMs => {
                let r = self.load(body, args[0]);
                let s = self.reg(format!("load ptr, ptr {r}"));
                let ms = self.load(body, args[1]);
                self.declare(format!(
                    "{int_result} @tep_rt_semaphore_acquire_timeout_ms(ptr, i64)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_semaphore_acquire_timeout_ms(ptr {s}, i64 {ms})"
                ));
                let ok = self.reg(format!("icmp ne i32 {rc}, 0"));
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for SemaphoreAcquireTimeoutMs")
                };
                Ok(self.optional(&targs[0], &ok, &s))
            }
            SyncOp::SemaphoreRelease => {
                let r = self.load(body, args[0]);
                let s = self.reg(format!("load ptr, ptr {r}"));
                let permits = self.load(body, args[1]);
                self.declare(format!("void @tep_rt_semaphore_release(ptr, {word})"));
                self.line(format!(
                    "  call void @tep_rt_semaphore_release(ptr {s}, {word} {permits})"
                ));
                Ok("zeroinitializer".into())
            }
            SyncOp::SemaphoreAvailable => {
                let r = self.load(body, args[0]);
                let s = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{word} @tep_rt_semaphore_available(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_semaphore_available(ptr {s})")))
            }

            // ---------------------------------------------------------------
            // Once / OnceLock
            // ---------------------------------------------------------------
            SyncOp::OnceNew => {
                self.declare("ptr @tep_rt_once_new()");
                Ok(self.reg("call ptr @tep_rt_once_new()"))
            }
            SyncOp::OnceCallOnce => {
                let r = self.load(body, args[0]);
                let o = self.reg(format!("load ptr, ptr {r}"));
                let f_local = args[1];
                let f_ty = body.ty(f_local).clone();
                let tramp = self.sync_emit_once_trampoline(&body.name, &f_ty)?;
                let ctx = self.scratch("{ ptr, i1 }");
                let f_ptr = match &f_ty {
                    Ty::Fn(..) => self.load(body, f_local),
                    Ty::Closure(_) => format!("%l{f_local}"),
                    _ => bail!("Once.call_once requires callable"),
                };
                let fp = self.reg(format!(
                    "getelementptr {{ ptr, i1 }}, ptr {ctx}, i32 0, i32 0"
                ));
                let rp = self.reg(format!(
                    "getelementptr {{ ptr, i1 }}, ptr {ctx}, i32 0, i32 1"
                ));
                self.line(format!("  store ptr {f_ptr}, ptr {fp}"));
                self.line(format!("  store i1 false, ptr {rp}"));
                self.declare("void @tep_rt_once_call(ptr, ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_once_call(ptr {o}, ptr {tramp}, ptr {ctx})"
                ));
                if self.program.world.needs_drop(&f_ty) {
                    let ran = self.reg(format!("load i1, ptr {rp}"));
                    let id = self.id();
                    self.line(format!(
                        "  br i1 {ran}, label %oc_yes{id}, label %oc_no{id}"
                    ));
                    self.line(format!("oc_yes{id}:"));
                    self.sync_drop_moved_nonconsumed_fields(&f_ty, &format!("%l{f_local}"));
                    self.line(format!("  br label %oc_done{id}"));
                    self.line(format!("oc_no{id}:"));
                    let dtor = self.drop_name(&f_ty);
                    self.line(format!("  call void {dtor}(ptr %l{f_local})"));
                    self.line(format!("  br label %oc_done{id}"));
                    self.line(format!("oc_done{id}:"));
                }
                Ok("zeroinitializer".into())
            }
            SyncOp::OnceIsCompleted => {
                let r = self.load(body, args[0]);
                let o = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{int_result} @tep_rt_once_is_completed(ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_once_is_completed(ptr {o})"
                ));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }
            SyncOp::OnceLockNew => {
                let Ty::Adt(_, targs) = out else {
                    bail!("expected OnceLock output")
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.sync_align_expr(&elem_ty);
                let drop_fn = self.sync_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_oncelock_new({word}, {word}, ptr)"));
                Ok(self.reg(format!(
                    "call ptr @tep_rt_oncelock_new({word} {size}, {word} {align}, ptr {drop_fn})"
                )))
            }
            SyncOp::OnceLockGet => {
                let r = self.load(body, args[0]);
                let o = self.reg(format!("load ptr, ptr {r}"));
                self.declare("ptr @tep_rt_oncelock_get(ptr)");
                let ptr = self.reg(format!("call ptr @tep_rt_oncelock_get(ptr {o})"));
                let ok = self.reg(format!("icmp ne ptr {ptr}, null"));
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for OnceLockGet")
                };
                Ok(self.optional(&targs[0], &ok, &ptr))
            }
            SyncOp::OnceLockSet => {
                let r = self.load(body, args[0]);
                let o = self.reg(format!("load ptr, ptr {r}"));
                let elem = body.ty(args[1]);
                let elem_ty = self.ty(elem);
                self.declare(format!("{int_result} @tep_rt_oncelock_set(ptr, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oncelock_set(ptr {o}, ptr %l{})",
                    args[1]
                ));
                let is_ok = self.reg(format!("icmp ne i32 {rc}, 0"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {is_ok}, label %ols_ok{id}, label %ols_err{id}"
                ));
                self.line(format!("ols_ok{id}:"));
                let ok_res = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
                self.line(format!("  br label %ols_done{id}"));
                self.line(format!("ols_err{id}:"));
                let val = self.load(body, args[1]);
                let err_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let err_res = self.reg(format!(
                    "insertvalue {out_ty} {err_tag}, {elem_ty} {val}, 2, 0"
                ));
                self.line(format!("  br label %ols_done{id}"));
                self.line(format!("ols_done{id}:"));
                Ok(self.reg(format!(
                    "phi {out_ty} [ {ok_res}, %ols_ok{id} ], [ {err_res}, %ols_err{id} ]"
                )))
            }
            SyncOp::OnceLockGetOrInit => {
                let r = self.load(body, args[0]);
                let o = self.reg(format!("load ptr, ptr {r}"));
                let f_local = args[1];
                let f_ty = body.ty(f_local).clone();
                let Ty::Ref(_, elem) = out else {
                    bail!("expected &T output for OnceLockGetOrInit")
                };
                let tramp = self.sync_emit_oncelock_trampoline(&body.name, &f_ty, elem)?;
                let ctx = match &f_ty {
                    Ty::Fn(..) => self.load(body, f_local),
                    Ty::Closure(_) => format!("%l{f_local}"),
                    _ => bail!("OnceLock.get_or_init requires callable"),
                };
                let out_ptr_slot = self.scratch("ptr");
                self.line(format!("  store ptr null, ptr {out_ptr_slot}"));
                self.declare(format!(
                    "{int_result} @tep_rt_oncelock_get_or_init(ptr, ptr, ptr, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oncelock_get_or_init(ptr {o}, ptr {tramp}, ptr {ctx}, ptr {out_ptr_slot})"
                ));
                if self.program.world.needs_drop(&f_ty) {
                    let ran = self.reg(format!("icmp ne i32 {rc}, 0"));
                    let id = self.id();
                    self.line(format!(
                        "  br i1 {ran}, label %ol_yes{id}, label %ol_no{id}"
                    ));
                    self.line(format!("ol_yes{id}:"));
                    self.sync_drop_moved_nonconsumed_fields(&f_ty, &format!("%l{f_local}"));
                    self.line(format!("  br label %ol_done{id}"));
                    self.line(format!("ol_no{id}:"));
                    let dtor = self.drop_name(&f_ty);
                    self.line(format!("  call void {dtor}(ptr %l{f_local})"));
                    self.line(format!("  br label %ol_done{id}"));
                    self.line(format!("ol_done{id}:"));
                }
                Ok(self.reg(format!("load ptr, ptr {out_ptr_slot}")))
            }
            SyncOp::OnceLockIntoInner => {
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Option output for OnceLockIntoInner")
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let o = self.load(body, args[0]);
                let slot = self.scratch(&elem_ty);
                self.declare(format!(
                    "{int_result} @tep_rt_oncelock_into_inner(ptr, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oncelock_into_inner(ptr {o}, ptr {slot})"
                ));
                let has = self.reg(format!("icmp ne i32 {rc}, 0"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {has}, label %oli_some{id}, label %oli_none{id}"
                ));
                self.line(format!("oli_some{id}:"));
                let val = self.reg(format!("load {elem_ty}, ptr {slot}"));
                let tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let some_res =
                    self.reg(format!("insertvalue {out_ty} {tag}, {elem_ty} {val}, 2, 0"));
                self.line(format!("  br label %oli_done{id}"));
                self.line(format!("oli_none{id}:"));
                self.line(format!("  br label %oli_done{id}"));
                self.line(format!("oli_done{id}:"));
                Ok(self.reg(format!(
                    "phi {out_ty} [ {some_res}, %oli_some{id} ], [ zeroinitializer, %oli_none{id} ]"
                )))
            }
            SyncOp::OnceLockIsInitialized => {
                let r = self.load(body, args[0]);
                let o = self.reg(format!("load ptr, ptr {r}"));
                self.declare(format!("{int_result} @tep_rt_oncelock_is_initialized(ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oncelock_is_initialized(ptr {o})"
                ));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }

            // ---------------------------------------------------------------
            // Cell / RefCell
            // ---------------------------------------------------------------
            SyncOp::CellNew => Ok(self.load(body, args[0])),
            SyncOp::CellGet => {
                let ptr = self.load(body, args[0]);
                Ok(self.reg(format!("load {out_ty}, ptr {ptr}")))
            }
            SyncOp::CellSet => {
                let ptr = self.load(body, args[0]);
                let elem = body.ty(args[1]);
                let elem_ty = self.ty(elem);
                if self.program.world.needs_drop(elem) {
                    let dtor = self.drop_name(elem);
                    self.line(format!("  call void {dtor}(ptr {ptr})"));
                }
                let val = self.load(body, args[1]);
                self.line(format!("  store {elem_ty} {val}, ptr {ptr}"));
                Ok("zeroinitializer".into())
            }
            SyncOp::RefCellNew => {
                let elem_ty = self.ty(body.ty(args[0]));
                let val = self.load(body, args[0]);
                Ok(self.reg(format!(
                    "insertvalue {out_ty} zeroinitializer, {elem_ty} {val}, 1"
                )))
            }
            SyncOp::RefCellBorrow | SyncOp::RefCellBorrowMut => {
                let is_mut = matches!(op, SyncOp::RefCellBorrowMut);
                let rc_ptr = self.load(body, args[0]);
                let Ty::Ref(_, rc_ty) = body.ty(args[0]) else {
                    bail!("expected &RefCell reference")
                };
                let cell_ir_ty = self.ty(rc_ty);
                let state_ptr = self.reg(format!(
                    "getelementptr {cell_ir_ty}, ptr {rc_ptr}, i32 0, i32 0"
                ));
                let data_ptr = self.reg(format!(
                    "getelementptr {cell_ir_ty}, ptr {rc_ptr}, i32 0, i32 1"
                ));
                let state = self.reg(format!("load {word}, ptr {state_ptr}"));
                if is_mut {
                    let bad = self.reg(format!("icmp ne {word} {state}, 0"));
                    self.guard(&bad, span, "RefCell already borrowed");
                    self.line(format!("  store {word} -1, ptr {state_ptr}"));
                } else {
                    let neg = self.reg(format!("icmp slt {word} {state}, 0"));
                    let ovf = self.reg(format!("icmp eq {word} {state}, {}", self.max_offset()));
                    let bad = self.reg(format!("or i1 {neg}, {ovf}"));
                    self.guard(&bad, span, "RefCell already mutably borrowed");
                    let next = self.reg(format!("add {word} {state}, 1"));
                    self.line(format!("  store {word} {next}, ptr {state_ptr}"));
                }
                let f_local = args[1];
                let res =
                    self.sync_invoke_callable_inline(body, f_local, &[("ptr", &data_ptr)], out)?;
                if is_mut {
                    self.line(format!("  store {word} 0, ptr {state_ptr}"));
                } else {
                    let after = self.reg(format!("load {word}, ptr {state_ptr}"));
                    let restored = self.reg(format!("sub {word} {after}, 1"));
                    self.line(format!("  store {word} {restored}, ptr {state_ptr}"));
                }
                let f_ty = body.ty(f_local).clone();
                if self.program.world.needs_drop(&f_ty) {
                    self.sync_drop_moved_nonconsumed_fields(&f_ty, &format!("%l{f_local}"));
                }
                Ok(res)
            }

            // ---------------------------------------------------------------
            // Atomics & fences
            // ---------------------------------------------------------------
            SyncOp::AtomicNew => {
                let value = self.load(body, args[0]);
                if out_ty == "<1 x i64>" {
                    Ok(self.reg(format!("insertelement {out_ty} poison, i64 {value}, i32 0")))
                } else {
                    Ok(value)
                }
            }
            SyncOp::AtomicIsLockFree => {
                let code = const_int_local(body, args[0])?;
                let sym = atomic_lock_free_symbol(code)?;
                self.declare(format!("{int_result} @{sym}()"));
                let rc = self.reg(format!("call {int_result} @{sym}()"));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }
            SyncOp::AtomicFence | SyncOp::AtomicCompilerFence => {
                let order = self.sync_ordering_i32(body, args[0]);
                let sym = if matches!(op, SyncOp::AtomicFence) {
                    "tep_rt_atomic_fence"
                } else {
                    "tep_rt_atomic_compiler_fence"
                };
                self.declare(format!("void @{sym}({int_arg})"));
                self.line(format!("  call void @{sym}({int_arg} {order})"));
                Ok("zeroinitializer".into())
            }
            SyncOp::AtomicLoad => {
                let kind = self.sync_atomic_kind(body, args[0])?;
                let (suffix, c_ty) = atomic_c_suffix(kind, word)?;
                let atomic_result = self.runtime_result(c_ty);
                let slot = self.load(body, args[0]);
                let order = self.sync_ordering_i32(body, args[1]);
                let sym = format!("tep_rt_atomic_{suffix}_load");
                self.declare(format!("{atomic_result} @{sym}(ptr, {int_arg})"));
                let raw = self.reg(format!(
                    "call {atomic_result} @{sym}(ptr {slot}, {int_arg} {order})"
                ));
                if kind == "AtomicBool" {
                    Ok(self.reg(format!("icmp ne i8 {raw}, 0")))
                } else {
                    Ok(raw)
                }
            }
            SyncOp::AtomicStore => {
                let kind = self.sync_atomic_kind(body, args[0])?;
                let (suffix, c_ty) = atomic_c_suffix(kind, word)?;
                let atomic_arg = self.runtime_arg(c_ty);
                let slot = self.load(body, args[0]);
                let mut val = self.load(body, args[1]);
                if kind == "AtomicBool" {
                    val = self.reg(format!("zext i1 {val} to i8"));
                }
                let order = self.sync_ordering_i32(body, args[2]);
                let sym = format!("tep_rt_atomic_{suffix}_store");
                self.declare(format!("void @{sym}(ptr, {atomic_arg}, {int_arg})"));
                self.line(format!(
                    "  call void @{sym}(ptr {slot}, {atomic_arg} {val}, {int_arg} {order})"
                ));
                Ok("zeroinitializer".into())
            }
            SyncOp::AtomicSwap => {
                let kind = self.sync_atomic_kind(body, args[0])?;
                let (suffix, c_ty) = atomic_c_suffix(kind, word)?;
                let atomic_arg = self.runtime_arg(c_ty);
                let atomic_result = self.runtime_result(c_ty);
                let slot = self.load(body, args[0]);
                let mut val = self.load(body, args[1]);
                if kind == "AtomicBool" {
                    val = self.reg(format!("zext i1 {val} to i8"));
                }
                let order = self.sync_ordering_i32(body, args[2]);
                let sym = format!("tep_rt_atomic_{suffix}_swap");
                self.declare(format!(
                    "{atomic_result} @{sym}(ptr, {atomic_arg}, {int_arg})"
                ));
                let raw = self.reg(format!(
                    "call {atomic_result} @{sym}(ptr {slot}, {atomic_arg} {val}, {int_arg} {order})"
                ));
                if kind == "AtomicBool" {
                    Ok(self.reg(format!("icmp ne i8 {raw}, 0")))
                } else {
                    Ok(raw)
                }
            }
            SyncOp::AtomicCompareExchange | SyncOp::AtomicCompareExchangeWeak => {
                let kind = self.sync_atomic_kind(body, args[0])?;
                let (suffix, c_ty) = atomic_c_suffix(kind, word)?;
                let atomic_arg = self.runtime_arg(c_ty);
                let slot = self.load(body, args[0]);
                let mut cur = self.load(body, args[1]);
                let mut desired = self.load(body, args[2]);
                if kind == "AtomicBool" {
                    cur = self.reg(format!("zext i1 {cur} to i8"));
                    desired = self.reg(format!("zext i1 {desired} to i8"));
                }
                let succ = self.sync_ordering_i32(body, args[3]);
                let fail = self.sync_ordering_i32(body, args[4]);
                let prev_slot = self.scratch(c_ty);
                self.line(format!("  store {c_ty} zeroinitializer, ptr {prev_slot}"));
                let cas_name = if matches!(op, SyncOp::AtomicCompareExchange) {
                    "cas"
                } else {
                    "cas_weak"
                };
                let sym = format!("tep_rt_atomic_{suffix}_{cas_name}");
                self.declare(format!("{int_result} @{sym}(ptr, {atomic_arg}, {atomic_arg}, {int_arg}, {int_arg}, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @{sym}(ptr {slot}, {atomic_arg} {cur}, {atomic_arg} {desired}, {int_arg} {succ}, {int_arg} {fail}, ptr {prev_slot})"
                ));
                let ok = self.reg(format!("icmp ne i32 {rc}, 0"));
                let raw_prev = self.reg(format!("load {c_ty}, ptr {prev_slot}"));
                let prev = if kind == "AtomicBool" {
                    self.reg(format!("icmp ne i8 {raw_prev}, 0"))
                } else {
                    raw_prev
                };
                let val_ty = if kind == "AtomicBool" { "i1" } else { c_ty };
                let ok_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
                let ok_val = self.reg(format!(
                    "insertvalue {out_ty} {ok_tag}, {val_ty} {prev}, 1, 0"
                ));
                let err_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let err_val = self.reg(format!(
                    "insertvalue {out_ty} {err_tag}, {val_ty} {prev}, 2, 0"
                ));
                Ok(self.reg(format!(
                    "select i1 {ok}, {out_ty} {ok_val}, {out_ty} {err_val}"
                )))
            }
            SyncOp::AtomicFetchAdd
            | SyncOp::AtomicFetchSub
            | SyncOp::AtomicFetchAnd
            | SyncOp::AtomicFetchOr
            | SyncOp::AtomicFetchXor
            | SyncOp::AtomicFetchMin
            | SyncOp::AtomicFetchMax => {
                let kind = self.sync_atomic_kind(body, args[0])?;
                let (suffix, c_ty) = atomic_c_suffix(kind, word)?;
                let atomic_arg = self.runtime_arg(c_ty);
                let atomic_result = self.runtime_result(c_ty);
                let op_name = match op {
                    SyncOp::AtomicFetchAdd => "add",
                    SyncOp::AtomicFetchSub => "sub",
                    SyncOp::AtomicFetchAnd => "and",
                    SyncOp::AtomicFetchOr => "or",
                    SyncOp::AtomicFetchXor => "xor",
                    SyncOp::AtomicFetchMin => "min",
                    _ => "max",
                };
                let slot = self.load(body, args[0]);
                let val = self.load(body, args[1]);
                let order = self.sync_ordering_i32(body, args[2]);
                let sym = format!("tep_rt_atomic_{suffix}_fetch_{op_name}");
                self.declare(format!(
                    "{atomic_result} @{sym}(ptr, {atomic_arg}, {int_arg})"
                ));
                let fallback = format!(
                    "call {atomic_result} @{sym}(ptr {slot}, {atomic_arg} {val}, {int_arg} {order})"
                );
                if !self.optimize || self.ptr_width() != 64 {
                    return Ok(self.reg(fallback));
                }

                // The public wrapper usually inlines with a constant order.
                // Preserve runtime diagnostics for an invalid order or slot.
                // LLVM can discard the old value when the caller ignores it.
                let opcode = match (op_name, suffix.starts_with('u')) {
                    ("min", true) => "umin",
                    ("max", true) => "umax",
                    _ => op_name,
                };
                let orders = ["monotonic", "acquire", "release", "acq_rel", "seq_cst"];
                let id = self.id();
                let bad = self.reg(format!("icmp eq ptr {slot}, null"));
                let tag = self.reg(format!("select i1 {bad}, i32 -1, i32 {order}"));
                // The debug emitter attaches a location per instruction line.
                let mut cases = String::new();
                for (i, name) in orders.iter().enumerate() {
                    write!(cases, " i32 {i}, label %rmw_{name}{id}").unwrap();
                }
                self.line(format!("  switch i32 {tag}, label %rmw_bad{id} [{cases} ]"));
                self.line(format!("rmw_bad{id}:"));
                let prev = self.reg(fallback);
                self.line(format!("  br label %rmw_done{id}"));
                let mut incoming = format!("[ {prev}, %rmw_bad{id} ]");
                for name in orders {
                    self.line(format!("rmw_{name}{id}:"));
                    let prev = self.reg(format!(
                        "atomicrmw {opcode} ptr {slot}, {c_ty} {val} {name}"
                    ));
                    self.line(format!("  br label %rmw_done{id}"));
                    write!(incoming, ", [ {prev}, %rmw_{name}{id} ]").unwrap();
                }
                self.line(format!("rmw_done{id}:"));
                Ok(self.reg(format!("phi {c_ty} {incoming}")))
            }
        }
    }
}
