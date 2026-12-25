//! LLVM IR lowering for `std.thread` (`Builtin::Thread(ThreadOp::...)`).
use super::*;

struct CallableMeta {
    trampoline: String,
    env_src: String,
    env_size: String,
    env_align: String,
    env_drop: String,
    env_needs_drop: bool,
    ret_size: String,
    ret_align: String,
    ret_drop: String,
}

impl Emitter<'_> {
    fn thread_align_of(&self, t: &Ty) -> String {
        let word = self.word();
        let ty = self.ty(t);
        format!("ptrtoint (ptr getelementptr ({{ i8, {ty} }}, ptr null, i32 0, i32 1) to {word})")
    }

    fn thread_panic(&mut self, span: Span, msg: &str) {
        let word = self.word();
        let src = &self.sources[span.file];
        let (line, col) = src.location(span.start);
        let site = self.string(&format!("{}:{line}:{col}", src.path.display()));
        let ptr = self.string(msg);
        self.declare(format!("void @tep_rt_panic(ptr, ptr, {word}) noreturn"));
        self.line(format!(
            "  call void @tep_rt_panic(ptr {site}, ptr {ptr}, {word} {})",
            msg.len()
        ));
    }

    fn thread_return_ty(&self, f_ty: &Ty) -> Result<Ty> {
        match f_ty {
            Ty::Fn(_, out) => Ok((**out).clone()),
            Ty::Closure(env) => match &env.signature {
                Ty::Fn(_, out) => Ok((**out).clone()),
                other => bail!("invalid closure signature in thread op: {other}"),
            },
            other => bail!("expected callable in thread op, found {other}"),
        }
    }

    fn emit_thread_trampoline(
        &mut self,
        f_ty: &Ty,
        ret_ty: &Ty,
        consume_env: bool,
    ) -> Result<String> {
        let idx = self
            .decls
            .iter()
            .filter(|d| d.starts_with("define internal void @tep.__thread_trampoline."))
            .count();
        let sym = format!("@tep.__thread_trampoline.{idx}");

        let saved_code = std::mem::take(&mut self.code);
        let saved_scratch = std::mem::take(&mut self.scratch);
        let saved_next = self.next;
        self.next = 0;

        self.line(format!(
            "define internal void {sym}(ptr %env, ptr %ret_out) {{"
        ));
        self.line("entry:");

        let ret_ll = self.ty(ret_ty);
        let mut drop_after = Vec::new();
        let call_val = match f_ty {
            Ty::Fn(..) => {
                let fn_ptr = self.reg("load ptr, ptr %env");
                self.pointer_call(&fn_ptr, "", ret_ty)
            }
            Ty::Closure(env) => {
                let mut call_args = Vec::with_capacity(env.fields.len());
                if !env.fields.is_empty() {
                    let env_ll = self.ty(&Ty::Tuple(env.fields.clone()));
                    for (i, (field_ty, mode)) in env.fields.iter().zip(&env.modes).enumerate() {
                        let field_ptr =
                            self.reg(format!("getelementptr {env_ll}, ptr %env, i32 0, i32 {i}"));
                        if *mode == AccessMode::Consume {
                            let field_ll = self.ty(field_ty);
                            let loaded = self.reg(format!("load {field_ll}, ptr {field_ptr}"));
                            call_args.push(format!("{field_ll} {loaded}"));
                        } else if env.moved {
                            call_args.push(format!("ptr {field_ptr}"));
                            if consume_env && self.program.world.needs_drop(field_ty) {
                                drop_after.push((i, field_ty.clone()));
                            }
                        } else {
                            let field_ll = self.ty(field_ty);
                            let loaded = self.reg(format!("load {field_ll}, ptr {field_ptr}"));
                            call_args.push(format!("{field_ll} {loaded}"));
                        }
                    }
                }
                self.reg(format!(
                    "call {ret_ll} @tep.{}({})",
                    env.symbol,
                    call_args.join(", ")
                ))
            }
            other => {
                self.code = saved_code;
                self.scratch = saved_scratch;
                self.next = saved_next;
                bail!("expected callable in thread trampoline, found {other}");
            }
        };

        if *ret_ty != Ty::Unit && *ret_ty != Ty::Never {
            let has_out = self.reg("icmp ne ptr %ret_out, null");
            self.line(format!(
                "  br i1 {has_out}, label %store_ret, label %after_ret"
            ));
            self.line("store_ret:");
            self.line(format!("  store {ret_ll} {call_val}, ptr %ret_out"));
            self.line("  br label %after_ret");
            self.line("after_ret:");
        }

        if !drop_after.is_empty()
            && let Ty::Closure(env) = f_ty
        {
            let env_ll = self.ty(&Ty::Tuple(env.fields.clone()));
            for (i, field_ty) in drop_after.into_iter().rev() {
                let drop_fn = self.drop_name(&field_ty);
                let field_ptr =
                    self.reg(format!("getelementptr {env_ll}, ptr %env, i32 0, i32 {i}"));
                self.line(format!("  call void {drop_fn}(ptr {field_ptr})"));
            }
        }

        self.line("  ret void");
        self.line("}");

        let def = std::mem::replace(&mut self.code, saved_code);
        self.scratch = saved_scratch;
        self.next = saved_next;
        self.decls.insert(def);
        Ok(sym)
    }

    fn prepare_callable(
        &mut self,
        f_local: Local,
        f_ty: &Ty,
        consume_env: bool,
    ) -> Result<CallableMeta> {
        let ret_ty = self.thread_return_ty(f_ty)?;
        let trampoline = self.emit_thread_trampoline(f_ty, &ret_ty, consume_env)?;
        let (env_src, env_size, env_align, env_drop, env_needs_drop) = match f_ty {
            Ty::Fn(..) => (
                format!("%l{f_local}"),
                self.stride(f_ty),
                self.thread_align_of(f_ty),
                "null".to_owned(),
                false,
            ),
            Ty::Closure(env) if env.fields.is_empty() => (
                "null".to_owned(),
                "0".to_owned(),
                "1".to_owned(),
                "null".to_owned(),
                false,
            ),
            Ty::Closure(env) => {
                let env_ty = Ty::Tuple(env.fields.clone());
                let needs_drop = self.program.world.needs_drop(&env_ty);
                let drop_fn = if needs_drop {
                    self.drop_name(&env_ty)
                } else {
                    "null".to_owned()
                };
                (
                    format!("%l{f_local}"),
                    self.stride(&env_ty),
                    self.thread_align_of(&env_ty),
                    drop_fn,
                    needs_drop,
                )
            }
            other => bail!("expected callable in thread op, found {other}"),
        };
        let (ret_size, ret_align, ret_drop) = if ret_ty == Ty::Unit || ret_ty == Ty::Never {
            ("0".to_owned(), "1".to_owned(), "null".to_owned())
        } else {
            let drop_fn = if self.program.world.needs_drop(&ret_ty) {
                self.drop_name(&ret_ty)
            } else {
                "null".to_owned()
            };
            (self.stride(&ret_ty), self.thread_align_of(&ret_ty), drop_fn)
        };
        Ok(CallableMeta {
            trampoline,
            env_src,
            env_size,
            env_align,
            env_drop,
            env_needs_drop,
            ret_size,
            ret_align,
            ret_drop,
        })
    }

    fn thread_option_string(
        &mut self,
        buf_ptr: &str,
        len: &str,
        opt_ty: &Ty,
        span: Span,
    ) -> String {
        let word = self.word();
        let opt_ll = self.ty(opt_ty);
        let str_ty = Ty::string();
        let str_ll = self.ty(&str_ty);
        let id = self.id();
        let has_name = self.reg(format!("icmp ne {word} {len}, 0"));
        let result_slot = self.scratch(&opt_ll);
        self.line(format!(
            "  br i1 {has_name}, label %th_name_some{id}, label %th_name_none{id}"
        ));
        self.line(format!("th_name_some{id}:"));
        let str_slot = self.buffer(&str_ty, len, span);
        self.append(&str_slot, buf_ptr, len, "1", span);
        let s_val = self.reg(format!("load {str_ll}, ptr {str_slot}"));
        let tagged = self.reg(format!("insertvalue {opt_ll} zeroinitializer, i8 1, 0"));
        let some_val = self.reg(format!(
            "insertvalue {opt_ll} {tagged}, {str_ll} {s_val}, 2, 0"
        ));
        self.line(format!("  store {opt_ll} {some_val}, ptr {result_slot}"));
        self.line(format!("  br label %th_name_done{id}"));
        self.line(format!("th_name_none{id}:"));
        self.line(format!(
            "  store {opt_ll} zeroinitializer, ptr {result_slot}"
        ));
        self.line(format!("  br label %th_name_done{id}"));
        self.line(format!("th_name_done{id}:"));
        self.reg(format!("load {opt_ll}, ptr {result_slot}"))
    }

    fn thread_result_handle(
        &mut self,
        out: &Ty,
        rc: &str,
        raw_slot: &str,
        box_kind: Option<u64>,
        drop_env_on_err: Option<(&str, &str)>,
        span: Span,
    ) -> String {
        let word = self.word();
        let res_ll = self.ty(out);
        let id = self.id();
        let ok = self.reg(format!("icmp eq i32 {rc}, 0"));
        self.line(format!("  br i1 {ok}, label %th_ok{id}, label %th_err{id}"));
        self.line(format!("th_ok{id}:"));
        let raw = self.reg(format!("load ptr, ptr {raw_slot}"));
        let (ok_val, ok_label) = if let Some(kind) = box_kind {
            let box_slot = self.scratch(&format!("{{ {word}, ptr }}"));
            let pair0 = self.reg(format!(
                "insertvalue {{ {word}, ptr }} zeroinitializer, {word} {kind}, 0"
            ));
            let pair1 = self.reg(format!(
                "insertvalue {{ {word}, ptr }} {pair0}, ptr {raw}, 1"
            ));
            self.line(format!("  store {{ {word}, ptr }} {pair1}, ptr {box_slot}"));
            self.declare(format!("ptr @tep_rt_box(ptr, {word})"));
            let boxed = self.reg(format!(
                "call ptr @tep_rt_box(ptr {box_slot}, {word} {})",
                2 * (self.ptr_width() / 8)
            ));
            let oom = self.reg(format!("icmp eq ptr {boxed}, null"));
            self.line(format!(
                "  br i1 {oom}, label %th_oom{id}, label %th_pack{id}"
            ));
            self.line(format!("th_oom{id}:"));
            if kind == 0 {
                self.declare("void @tep_rt_thread_detach_or_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_thread_detach_or_drop(ptr {raw})"
                ));
            } else {
                self.declare("void @tep_rt_pool_task_drop(ptr)");
                self.line(format!("  call void @tep_rt_pool_task_drop(ptr {raw})"));
            }
            self.thread_panic(span, "allocation failed");
            self.line("  unreachable");
            self.line(format!("th_pack{id}:"));
            let ok0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 0, 0"));
            let ok1 = self.reg(format!("insertvalue {res_ll} {ok0}, ptr {boxed}, 1, 0"));
            self.line(format!("  br label %th_done{id}"));
            (ok1, format!("th_pack{id}"))
        } else {
            let ok0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 0, 0"));
            let ok1 = self.reg(format!("insertvalue {res_ll} {ok0}, ptr {raw}, 1, 0"));
            self.line(format!("  br label %th_done{id}"));
            (ok1, format!("th_ok{id}"))
        };
        self.line(format!("th_err{id}:"));
        if let Some((drop_fn, env_src)) = drop_env_on_err {
            self.line(format!("  call void {drop_fn}(ptr {env_src})"));
        }
        let err0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 1, 0"));
        let err1 = self.reg(format!("insertvalue {res_ll} {err0}, i32 {rc}, 2, 0, 0"));
        self.line(format!("  br label %th_done{id}"));
        self.line(format!("th_done{id}:"));
        self.reg(format!(
            "phi {res_ll} [ {ok_val}, %{ok_label} ], [ {err1}, %th_err{id} ]"
        ))
    }

    pub(super) fn thread_builtin(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &ThreadOp,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let word = self.word();
        match op {
            ThreadOp::Spawn | ThreadOp::SpawnNamed => {
                let f_local = args[0];
                let f_ty = body.ty(f_local).clone();
                let meta = self.prepare_callable(f_local, &f_ty, true)?;
                let (stack_size, name_ptr, name_len) = if *op == ThreadOp::SpawnNamed {
                    let sz = self.load(body, args[1]);
                    let view = self.load(body, args[2]);
                    let (np, nl) = self.view(&view);
                    (sz, np, nl)
                } else {
                    ("0".to_owned(), "null".to_owned(), "0".to_owned())
                };
                let raw_slot = self.scratch("ptr");
                self.line(format!("  store ptr null, ptr {raw_slot}"));
                self.declare(
                    format!("{int_result} @tep_rt_thread_spawn(ptr, ptr, {word}, {word}, ptr, {word}, {word}, ptr, {word}, ptr, {word}, ptr)"),
                );
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_thread_spawn(ptr {}, ptr {}, {word} {}, {word} {}, ptr {}, {word} {}, {word} {}, ptr {}, {word} {stack_size}, ptr {name_ptr}, {word} {name_len}, ptr {raw_slot})",
                    meta.trampoline,
                    meta.env_src,
                    meta.env_size,
                    meta.env_align,
                    meta.env_drop,
                    meta.ret_size,
                    meta.ret_align,
                    meta.ret_drop,
                ));
                let drop_on_err = meta
                    .env_needs_drop
                    .then_some((meta.env_drop.as_str(), meta.env_src.as_str()));
                Ok(self.thread_result_handle(out, &rc, &raw_slot, Some(0), drop_on_err, span))
            }
            ThreadOp::Join => {
                let box_ptr = self.load(body, args[0]);
                let kind_ptr = self.reg(format!(
                    "getelementptr {{ {word}, ptr }}, ptr {box_ptr}, i32 0, i32 0"
                ));
                let kind = self.reg(format!("load {word}, ptr {kind_ptr}"));
                let raw_ptr = self.reg(format!(
                    "getelementptr {{ {word}, ptr }}, ptr {box_ptr}, i32 0, i32 1"
                ));
                let raw = self.reg(format!("load ptr, ptr {raw_ptr}"));
                self.declare("void @tep_rt_free(ptr)");
                self.line(format!("  call void @tep_rt_free(ptr {box_ptr})"));
                let is_unit = *out == Ty::Unit || *out == Ty::Never;
                let (out_ll, out_ptr) = if is_unit {
                    ("{}".to_owned(), "null".to_owned())
                } else {
                    let ll = self.ty(out);
                    let slot = self.scratch(&ll);
                    self.line(format!("  store {ll} zeroinitializer, ptr {slot}"));
                    (ll, slot)
                };
                let id = self.id();
                let is_os = self.reg(format!("icmp eq {word} {kind}, 0"));
                self.line(format!(
                    "  br i1 {is_os}, label %th_join_os{id}, label %th_join_pool{id}"
                ));
                self.line(format!("th_join_os{id}:"));
                self.declare("void @tep_rt_thread_join(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_thread_join(ptr {raw}, ptr {out_ptr})"
                ));
                self.line(format!("  br label %th_join_done{id}"));
                self.line(format!("th_join_pool{id}:"));
                self.declare("void @tep_rt_pool_task_join(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_pool_task_join(ptr {raw}, ptr {out_ptr})"
                ));
                self.line(format!("  br label %th_join_done{id}"));
                self.line(format!("th_join_done{id}:"));
                if is_unit {
                    Ok("zeroinitializer".into())
                } else {
                    Ok(self.reg(format!("load {out_ll}, ptr {out_ptr}")))
                }
            }
            ThreadOp::JoinThread => {
                let recv_ptr = self.load(body, args[0]);
                let box_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                let buf_slot = self.scratch("[1024 x i8]");
                let tid_slot = self.scratch("i64");
                let len_slot = self.scratch(word);
                self.line(format!("  store i64 0, ptr {tid_slot}"));
                self.line(format!("  store {word} 0, ptr {len_slot}"));
                let id = self.id();
                let non_null = self.reg(format!("icmp ne ptr {box_ptr}, null"));
                self.line(format!(
                    "  br i1 {non_null}, label %th_meta_chk{id}, label %th_meta_done{id}"
                ));
                self.line(format!("th_meta_chk{id}:"));
                let kind_ptr = self.reg(format!(
                    "getelementptr {{ {word}, ptr }}, ptr {box_ptr}, i32 0, i32 0"
                ));
                let kind = self.reg(format!("load {word}, ptr {kind_ptr}"));
                let is_os = self.reg(format!("icmp eq {word} {kind}, 0"));
                self.line(format!(
                    "  br i1 {is_os}, label %th_meta_os{id}, label %th_meta_done{id}"
                ));
                self.line(format!("th_meta_os{id}:"));
                let raw_ptr = self.reg(format!(
                    "getelementptr {{ {word}, ptr }}, ptr {box_ptr}, i32 0, i32 1"
                ));
                let raw = self.reg(format!("load ptr, ptr {raw_ptr}"));
                self.declare("i64 @tep_rt_thread_handle_id(ptr)");
                let tid_val = self.reg(format!("call i64 @tep_rt_thread_handle_id(ptr {raw})"));
                self.line(format!("  store i64 {tid_val}, ptr {tid_slot}"));
                self.declare(format!(
                    "{word} @tep_rt_thread_handle_name(ptr, ptr, {word})"
                ));
                let len_val = self.reg(format!(
                    "call {word} @tep_rt_thread_handle_name(ptr {raw}, ptr {buf_slot}, {word} 1024)"
                ));
                self.line(format!("  store {word} {len_val}, ptr {len_slot}"));
                self.line(format!("  br label %th_meta_done{id}"));
                self.line(format!("th_meta_done{id}:"));
                let tid = self.reg(format!("load i64, ptr {tid_slot}"));
                let len = self.reg(format!("load {word}, ptr {len_slot}"));
                let opt_ty = Ty::option(Ty::string());
                let opt_ll = self.ty(&opt_ty);
                let opt_name = self.thread_option_string(&buf_slot, &len, &opt_ty, span);
                let thread_ll = self.ty(out);
                let id_struct = self.reg(format!(
                    "insertvalue {{ i64 }} zeroinitializer, i64 {tid}, 0"
                ));
                let t0 = self.reg(format!(
                    "insertvalue {thread_ll} zeroinitializer, {{ i64 }} {id_struct}, 0"
                ));
                Ok(self.reg(format!(
                    "insertvalue {thread_ll} {t0}, {opt_ll} {opt_name}, 1"
                )))
            }
            ThreadOp::ScopeNew => {
                self.declare("ptr @tep_rt_scope_new()");
                let ptr = self.reg("call ptr @tep_rt_scope_new()");
                let bad = self.reg(format!("icmp eq ptr {ptr}, null"));
                self.guard(&bad, span, "failed to create thread scope");
                Ok(ptr)
            }
            ThreadOp::ScopeSpawn => {
                let recv_ptr = self.load(body, args[0]);
                let scope_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                let f_local = args[1];
                let f_ty = body.ty(f_local).clone();
                let meta = self.prepare_callable(f_local, &f_ty, true)?;
                let raw_slot = self.scratch("ptr");
                self.line(format!("  store ptr null, ptr {raw_slot}"));
                self.declare(
                    format!("{int_result} @tep_rt_scope_spawn(ptr, ptr, ptr, {word}, {word}, ptr, {word}, {word}, ptr, {word}, ptr, {word}, ptr)"),
                );
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_scope_spawn(ptr {scope_ptr}, ptr {}, ptr {}, {word} {}, {word} {}, ptr {}, {word} {}, {word} {}, ptr {}, {word} 0, ptr null, {word} 0, ptr {raw_slot})",
                    meta.trampoline,
                    meta.env_src,
                    meta.env_size,
                    meta.env_align,
                    meta.env_drop,
                    meta.ret_size,
                    meta.ret_align,
                    meta.ret_drop,
                ));
                let drop_on_err = meta
                    .env_needs_drop
                    .then_some((meta.env_drop.as_str(), meta.env_src.as_str()));
                Ok(self.thread_result_handle(out, &rc, &raw_slot, None, drop_on_err, span))
            }
            ThreadOp::ScopeJoin => {
                let raw = self.load(body, args[0]);
                let is_unit = *out == Ty::Unit || *out == Ty::Never;
                self.declare("void @tep_rt_scope_join(ptr, ptr)");
                if is_unit {
                    self.line(format!(
                        "  call void @tep_rt_scope_join(ptr {raw}, ptr null)"
                    ));
                    Ok("zeroinitializer".into())
                } else {
                    let out_ll = self.ty(out);
                    let slot = self.scratch(&out_ll);
                    self.line(format!("  store {out_ll} zeroinitializer, ptr {slot}"));
                    self.line(format!(
                        "  call void @tep_rt_scope_join(ptr {raw}, ptr {slot})"
                    ));
                    Ok(self.reg(format!("load {out_ll}, ptr {slot}")))
                }
            }
            ThreadOp::ScopeFinish => {
                let scope_ptr = self.load(body, args[0]);
                self.declare("void @tep_rt_scope_finish(ptr)");
                self.line(format!("  call void @tep_rt_scope_finish(ptr {scope_ptr})"));
                Ok("zeroinitializer".into())
            }
            ThreadOp::CurrentId => {
                self.declare("i64 @tep_rt_thread_current_id()");
                Ok(self.reg("call i64 @tep_rt_thread_current_id()"))
            }
            ThreadOp::CurrentName => {
                let buf_slot = self.scratch("[1024 x i8]");
                self.declare(format!("{word} @tep_rt_thread_current_name(ptr, {word})"));
                let len = self.reg(format!(
                    "call {word} @tep_rt_thread_current_name(ptr {buf_slot}, {word} 1024)"
                ));
                Ok(self.thread_option_string(&buf_slot, &len, out, span))
            }
            ThreadOp::SleepMs => {
                let ms = self.load(body, args[0]);
                self.declare("void @tep_rt_thread_sleep_ms(i64)");
                self.line(format!("  call void @tep_rt_thread_sleep_ms(i64 {ms})"));
                Ok("zeroinitializer".into())
            }
            ThreadOp::SleepNs => {
                let ns = self.load(body, args[0]);
                self.declare("void @tep_rt_thread_sleep_ns(i64)");
                self.line(format!("  call void @tep_rt_thread_sleep_ns(i64 {ns})"));
                Ok("zeroinitializer".into())
            }
            ThreadOp::YieldNow => {
                self.declare("void @tep_rt_thread_yield()");
                self.line("  call void @tep_rt_thread_yield()");
                Ok("zeroinitializer".into())
            }
            ThreadOp::AvailableParallelism => {
                self.declare(format!("{word} @tep_rt_thread_available_parallelism()"));
                Ok(self.reg(format!(
                    "call {word} @tep_rt_thread_available_parallelism()"
                )))
            }
            ThreadOp::Park => {
                self.declare("void @tep_rt_thread_park()");
                self.line("  call void @tep_rt_thread_park()");
                Ok("zeroinitializer".into())
            }
            ThreadOp::ParkTimeoutMs => {
                let ms = self.load(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_thread_park_timeout_ms(i64)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_thread_park_timeout_ms(i64 {ms})"
                ));
                Ok(self.reg(format!("icmp eq i32 {rc}, 0")))
            }
            ThreadOp::Unpark => {
                let tid = self.load(body, args[0]);
                self.declare("void @tep_rt_thread_unpark_id(i64)");
                self.line(format!("  call void @tep_rt_thread_unpark_id(i64 {tid})"));
                Ok("zeroinitializer".into())
            }
            ThreadOp::TlsCreate => {
                let f_local = args[0];
                let f_ty = body.ty(f_local).clone();
                let meta = self.prepare_callable(f_local, &f_ty, false)?;
                self.declare(format!(
                    "ptr @tep_rt_tls_create({word}, {word}, ptr, ptr, {word}, {word}, ptr, ptr)"
                ));
                let ptr = self.reg(format!(
                    "call ptr @tep_rt_tls_create({word} {}, {word} {}, ptr {}, ptr {}, {word} {}, {word} {}, ptr {}, ptr {})",
                    meta.ret_size,
                    meta.ret_align,
                    meta.trampoline,
                    meta.env_src,
                    meta.env_size,
                    meta.env_align,
                    meta.env_drop,
                    meta.ret_drop,
                ));
                let bad = self.reg(format!("icmp eq ptr {ptr}, null"));
                self.guard(&bad, span, "failed to create thread-local storage");
                Ok(ptr)
            }
            ThreadOp::TlsRelease => {
                let recv_ptr = self.load(body, args[0]);
                let tls_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare("void @tep_rt_tls_release(ptr)");
                self.line(format!("  call void @tep_rt_tls_release(ptr {tls_ptr})"));
                Ok("zeroinitializer".into())
            }
            ThreadOp::TlsGet => {
                let recv_ptr = self.load(body, args[0]);
                let tls_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare("ptr @tep_rt_tls_get_or_init(ptr)");
                Ok(self.reg(format!("call ptr @tep_rt_tls_get_or_init(ptr {tls_ptr})")))
            }
            ThreadOp::PoolNew => {
                let num_threads = self.load(body, args[0]);
                self.declare(format!("ptr @tep_rt_pool_new({word})"));
                let ptr = self.reg(format!("call ptr @tep_rt_pool_new({word} {num_threads})"));
                let bad = self.reg(format!("icmp eq ptr {ptr}, null"));
                self.guard(&bad, span, "failed to create thread pool");
                Ok(ptr)
            }
            ThreadOp::PoolExecute => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                let f_local = args[1];
                let f_ty = body.ty(f_local).clone();
                let meta = self.prepare_callable(f_local, &f_ty, true)?;
                self.declare(format!(
                    "{int_result} @tep_rt_pool_execute(ptr, ptr, ptr, {word}, {word}, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_pool_execute(ptr {pool_ptr}, ptr {}, ptr {}, {word} {}, {word} {}, ptr {})",
                    meta.trampoline,
                    meta.env_src,
                    meta.env_size,
                    meta.env_align,
                    meta.env_drop,
                ));
                let res_ll = self.ty(out);
                if meta.env_needs_drop {
                    let id = self.id();
                    let ok = self.reg(format!("icmp eq i32 {rc}, 0"));
                    self.line(format!(
                        "  br i1 {ok}, label %th_pe_ok{id}, label %th_pe_err{id}"
                    ));
                    self.line(format!("th_pe_ok{id}:"));
                    self.line(format!("  br label %th_pe_done{id}"));
                    self.line(format!("th_pe_err{id}:"));
                    self.line(format!(
                        "  call void {}(ptr {})",
                        meta.env_drop, meta.env_src
                    ));
                    let err0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 1, 0"));
                    let err1 = self.reg(format!("insertvalue {res_ll} {err0}, i32 {rc}, 2, 0, 0"));
                    self.line(format!("  br label %th_pe_done{id}"));
                    self.line(format!("th_pe_done{id}:"));
                    Ok(self.reg(format!(
                        "phi {res_ll} [ zeroinitializer, %th_pe_ok{id} ], [ {err1}, %th_pe_err{id} ]"
                    )))
                } else {
                    let bad = self.reg(format!("icmp ne i32 {rc}, 0"));
                    let tag = self.reg(format!("zext i1 {bad} to i8"));
                    let r0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 {tag}, 0"));
                    Ok(self.reg(format!("insertvalue {res_ll} {r0}, i32 {rc}, 2, 0, 0")))
                }
            }
            ThreadOp::PoolSubmit => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                let f_local = args[1];
                let f_ty = body.ty(f_local).clone();
                let meta = self.prepare_callable(f_local, &f_ty, true)?;
                let raw_slot = self.scratch("ptr");
                self.line(format!("  store ptr null, ptr {raw_slot}"));
                self.declare(
                    format!("{int_result} @tep_rt_pool_submit(ptr, ptr, ptr, {word}, {word}, ptr, {word}, {word}, ptr, ptr)"),
                );
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_pool_submit(ptr {pool_ptr}, ptr {}, ptr {}, {word} {}, {word} {}, ptr {}, {word} {}, {word} {}, ptr {}, ptr {raw_slot})",
                    meta.trampoline,
                    meta.env_src,
                    meta.env_size,
                    meta.env_align,
                    meta.env_drop,
                    meta.ret_size,
                    meta.ret_align,
                    meta.ret_drop,
                ));
                let drop_on_err = meta
                    .env_needs_drop
                    .then_some((meta.env_drop.as_str(), meta.env_src.as_str()));
                Ok(self.thread_result_handle(out, &rc, &raw_slot, Some(1), drop_on_err, span))
            }
            ThreadOp::PoolActive => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare(format!("{word} @tep_rt_pool_active(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_pool_active(ptr {pool_ptr})")))
            }
            ThreadOp::PoolQueued => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare(format!("{word} @tep_rt_pool_queued(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_pool_queued(ptr {pool_ptr})")))
            }
            ThreadOp::PoolThreads => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare(format!("{word} @tep_rt_pool_threads(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_pool_threads(ptr {pool_ptr})")))
            }
            ThreadOp::PoolShutdown => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare("void @tep_rt_pool_shutdown(ptr)");
                self.line(format!("  call void @tep_rt_pool_shutdown(ptr {pool_ptr})"));
                Ok("zeroinitializer".into())
            }
        }
    }
}
