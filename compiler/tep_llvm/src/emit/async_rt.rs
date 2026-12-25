//! LLVM IR lowering for `AsyncOp` (`std.task` native epoll runtime) and drop glue.
use super::*;

impl Emitter<'_> {
    fn async_align_expr(&self, ty: &str) -> String {
        let word = self.word();
        format!("ptrtoint (ptr getelementptr ({{ i1, {ty} }}, ptr null, i32 0, i32 1) to {word})")
    }

    fn async_size_expr(&self, ty: &Ty) -> String {
        if *ty == Ty::Unit || *ty == Ty::Never {
            "0".to_owned()
        } else {
            self.stride(ty)
        }
    }

    fn async_has_val(&self, ty: &Ty) -> u8 {
        u8::from(*ty != Ty::Unit && *ty != Ty::Never)
    }

    fn async_drop_fn(&mut self, inner: &Ty) -> String {
        if self.program.world.needs_drop(inner) {
            self.drop_name(inner)
        } else {
            "null".to_owned()
        }
    }

    fn async_load_ref_ptr(&mut self, body: &Body, id: Local) -> String {
        let r = self.load(body, id);
        self.reg(format!("load ptr, ptr {r}"))
    }

    fn async_pair_ptr(&mut self, ptr: &str) -> String {
        let first = self.reg(format!(
            "insertvalue {{ ptr, ptr }} zeroinitializer, ptr {ptr}, 0"
        ));
        self.reg(format!("insertvalue {{ ptr, ptr }} {first}, ptr {ptr}, 1"))
    }

    fn async_guard_non_null(&mut self, ptr: &str, span: Span, msg: &str) {
        let is_null = self.reg(format!("icmp eq ptr {ptr}, null"));
        self.guard(&is_null, span, msg);
    }

    fn async_field_offset(&self, aggregate_ty: &str, indices: &str) -> String {
        let word = self.word();
        format!("ptrtoint (ptr getelementptr ({aggregate_ty}, ptr null, {indices}) to {word})")
    }

    fn async_try_send_result(
        &mut self,
        body: &Body,
        out: &Ty,
        val_local: Local,
        rc: &str,
    ) -> Result<String> {
        let out_ty = self.ty(out);
        let Ty::Adt(_, out_args) = out else {
            bail!("expected Result output for async channel try_send");
        };
        let err_ty = self.ty(&out_args[1]);
        let elem_ty = self.ty(body.ty(val_local));
        let id = self.id();
        let is_ok = self.reg(format!("icmp eq i32 {rc}, 0"));
        self.line(format!(
            "  br i1 {is_ok}, label %ach_ok{id}, label %ach_err{id}"
        ));
        self.line(format!("ach_ok{id}:"));
        let ok_res = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
        self.line(format!("  br label %ach_done{id}"));

        self.line(format!("ach_err{id}:"));
        let val = self.load(body, val_local);
        let is_full = self.reg(format!("icmp eq i32 {rc}, 1"));
        self.line(format!(
            "  br i1 {is_full}, label %ach_full{id}, label %ach_disc{id}"
        ));
        self.line(format!("ach_full{id}:"));
        let full_err = self.reg(format!(
            "insertvalue {err_ty} zeroinitializer, {elem_ty} {val}, 1, 0"
        ));
        self.line(format!("  br label %ach_pack{id}"));
        self.line(format!("ach_disc{id}:"));
        let disc_tag = self.reg(format!("insertvalue {err_ty} zeroinitializer, i8 1, 0"));
        let disc_err = self.reg(format!(
            "insertvalue {err_ty} {disc_tag}, {elem_ty} {val}, 2, 0"
        ));
        self.line(format!("  br label %ach_pack{id}"));
        self.line(format!("ach_pack{id}:"));
        let err_val = self.reg(format!(
            "phi {err_ty} [ {full_err}, %ach_full{id} ], [ {disc_err}, %ach_disc{id} ]"
        ));
        let tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
        let err_res = self.reg(format!(
            "insertvalue {out_ty} {tag}, {err_ty} {err_val}, 2, 0"
        ));
        self.line(format!("  br label %ach_done{id}"));
        self.line(format!("ach_done{id}:"));
        Ok(self.reg(format!(
            "phi {out_ty} [ {ok_res}, %ach_ok{id} ], [ {err_res}, %ach_pack{id} ]"
        )))
    }

    fn async_try_recv_result(&mut self, out: &Ty, slot: &str, rc: &str) -> Result<String> {
        let out_ty = self.ty(out);
        let Ty::Adt(_, out_args) = out else {
            bail!("expected Result output for async channel try_recv");
        };
        let elem_ty = self.ty(&out_args[0]);
        let err_ty = self.ty(&out_args[1]);
        let id = self.id();
        let is_ok = self.reg(format!("icmp eq i32 {rc}, 0"));
        self.line(format!(
            "  br i1 {is_ok}, label %ach_ok{id}, label %ach_err{id}"
        ));
        self.line(format!("ach_ok{id}:"));
        let val = self.reg(format!("load {elem_ty}, ptr {slot}"));
        let ok_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
        let ok_res = self.reg(format!(
            "insertvalue {out_ty} {ok_tag}, {elem_ty} {val}, 1, 0"
        ));
        self.line(format!("  br label %ach_done{id}"));

        self.line(format!("ach_err{id}:"));
        let is_empty = self.reg(format!("icmp eq i32 {rc}, 1"));
        let err_tag_i8 = self.reg(format!("select i1 {is_empty}, i8 0, i8 1"));
        let err_val = self.reg(format!(
            "insertvalue {err_ty} zeroinitializer, i8 {err_tag_i8}, 0"
        ));
        let tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
        let err_res = self.reg(format!(
            "insertvalue {out_ty} {tag}, {err_ty} {err_val}, 2, 0"
        ));
        self.line(format!("  br label %ach_done{id}"));
        self.line(format!("ach_done{id}:"));
        Ok(self.reg(format!(
            "phi {out_ty} [ {ok_res}, %ach_ok{id} ], [ {err_res}, %ach_err{id} ]"
        )))
    }

    pub(super) fn drop_async_contents(&mut self, t: &Ty) -> bool {
        let Ty::Adt(name, _) = t else {
            return false;
        };
        let Some(kind) =
            tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, name)
        else {
            return false;
        };
        match kind {
            "Runtime" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_async_rt_drop(ptr)");
                self.line(format!("  call void @tep_rt_async_rt_drop(ptr {p})"));
                true
            }
            "Task" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_async_task_detach_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_task_detach_drop(ptr {p})"
                ));
                true
            }
            "CancellationToken" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_async_cancel_token_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_cancel_token_drop(ptr {p})"
                ));
                true
            }
            "AsyncMutex" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_async_mutex_drop(ptr)");
                self.line(format!("  call void @tep_rt_async_mutex_drop(ptr {p})"));
                true
            }
            "AsyncMutexGuard" => {
                let g = self.reg("load { ptr, ptr }, ptr %self");
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {g}, 0"));
                self.declare("void @tep_rt_async_mutex_unlock(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_mutex_unlock(ptr {lock})"
                ));
                true
            }
            "AsyncSender" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_async_chan_sender_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_chan_sender_drop(ptr {p})"
                ));
                true
            }
            "AsyncReceiver" => {
                let p = self.reg("load ptr, ptr %self");
                self.declare("void @tep_rt_async_chan_receiver_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_chan_receiver_drop(ptr {p})"
                ));
                true
            }
            _ => false,
        }
    }

    pub(super) fn async_op(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &AsyncOp,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let byte_arg = self.runtime_arg("i8");
        let word = self.word();
        match op {
            // ---------------------------------------------------------------
            // Runtime lifecycle
            // ---------------------------------------------------------------
            AsyncOp::RuntimeNew | AsyncOp::RuntimeCurrentThread => {
                self.declare("ptr @tep_rt_async_rt_current_thread()");
                let rt = self.reg("call ptr @tep_rt_async_rt_current_thread()");
                self.async_guard_non_null(&rt, span, "async runtime allocation failed");
                Ok(rt)
            }
            AsyncOp::RuntimeMultiThread => {
                let workers = self.load(body, args[0]);
                self.declare(format!("ptr @tep_rt_async_rt_multi_thread({word})"));
                let rt = self.reg(format!(
                    "call ptr @tep_rt_async_rt_multi_thread({word} {workers})"
                ));
                self.async_guard_non_null(&rt, span, "async runtime allocation failed");
                Ok(rt)
            }
            AsyncOp::RuntimeShutdown => {
                let rt = self.async_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_async_rt_shutdown(ptr)");
                self.line(format!("  call void @tep_rt_async_rt_shutdown(ptr {rt})"));
                Ok("zeroinitializer".into())
            }
            AsyncOp::BlockOn | AsyncOp::BlockOnLocal => {
                let fut = self.load(body, args[0]);
                let state = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 0"));
                let vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 1"));
                self.declare("void @tep_rt_async_block_on(ptr, ptr, ptr)");
                if *out == Ty::Unit || *out == Ty::Never {
                    self.line(format!(
                        "  call void @tep_rt_async_block_on(ptr {state}, ptr {vtable}, ptr null)"
                    ));
                    Ok("zeroinitializer".into())
                } else {
                    let out_ty = self.ty(out);
                    let slot = self.scratch(&out_ty);
                    self.line(format!("  store {out_ty} zeroinitializer, ptr {slot}"));
                    self.line(format!(
                        "  call void @tep_rt_async_block_on(ptr {state}, ptr {vtable}, ptr {slot})"
                    ));
                    Ok(self.reg(format!("load {out_ty}, ptr {slot}")))
                }
            }
            AsyncOp::RuntimeBlockOn => {
                let rt = self.async_load_ref_ptr(body, args[0]);
                let fut = self.load(body, args[1]);
                let state = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 0"));
                let vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 1"));
                self.declare("void @tep_rt_async_rt_block_on(ptr, ptr, ptr, ptr)");
                if *out == Ty::Unit || *out == Ty::Never {
                    self.line(format!(
                        "  call void @tep_rt_async_rt_block_on(ptr {rt}, ptr {state}, ptr {vtable}, ptr null)"
                    ));
                    Ok("zeroinitializer".into())
                } else {
                    let out_ty = self.ty(out);
                    let slot = self.scratch(&out_ty);
                    self.line(format!("  store {out_ty} zeroinitializer, ptr {slot}"));
                    self.line(format!(
                        "  call void @tep_rt_async_rt_block_on(ptr {rt}, ptr {state}, ptr {vtable}, ptr {slot})"
                    ));
                    Ok(self.reg(format!("load {out_ty}, ptr {slot}")))
                }
            }

            // ---------------------------------------------------------------
            // Task spawning and handle ops
            // ---------------------------------------------------------------
            AsyncOp::Spawn | AsyncOp::SpawnLocal => {
                let (rt_val, fut_local) = if args.len() == 2 {
                    (self.async_load_ref_ptr(body, args[0]), args[1])
                } else {
                    ("null".to_owned(), args[0])
                };
                let Ty::Adt(_, targs) = out else {
                    bail!("expected Task output for spawn");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.async_size_expr(elem);
                let align = if *elem == Ty::Unit || *elem == Ty::Never {
                    "1".to_owned()
                } else {
                    self.async_align_expr(&elem_ty)
                };
                let drop_fn = self.async_drop_fn(elem);
                let fut = self.load(body, fut_local);
                let state = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 0"));
                let vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 1"));
                let sym = if matches!(op, AsyncOp::Spawn) {
                    "tep_rt_async_spawn"
                } else {
                    "tep_rt_async_spawn_local"
                };
                self.declare(format!("ptr @{sym}(ptr, ptr, ptr, {word}, {word}, ptr)"));
                let task = self.reg(format!(
                    "call ptr @{sym}(ptr {rt_val}, ptr {state}, ptr {vtable}, {word} {size}, {word} {align}, ptr {drop_fn})"
                ));
                self.async_guard_non_null(&task, span, "task spawn failed");
                Ok(task)
            }
            AsyncOp::TaskJoin => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for task join");
                };
                let elem = &fargs[0];
                let size = self.async_size_expr(elem);
                let task = self.load(body, args[0]);
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(format!(
                    "void @tep_rt_async_task_join_new(ptr, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_task_join_new(ptr {task}, {word} {size}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::TaskCancel => {
                let task = self.async_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_async_task_cancel(ptr)");
                self.line(format!("  call void @tep_rt_async_task_cancel(ptr {task})"));
                Ok("zeroinitializer".into())
            }
            AsyncOp::TaskIsFinished => {
                let task = self.async_load_ref_ptr(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_async_task_is_finished(ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_async_task_is_finished(ptr {task})"
                ));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }

            // ---------------------------------------------------------------
            // Timers & combinators
            // ---------------------------------------------------------------
            AsyncOp::YieldNow => {
                let slot = self.scratch("{ ptr, ptr }");
                self.declare("void @tep_rt_async_yield_now_new(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_yield_now_new(ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::SleepMs | AsyncOp::SleepNs => {
                let dur = self.load(body, args[0]);
                let slot = self.scratch("{ ptr, ptr }");
                let sym = if matches!(op, AsyncOp::SleepMs) {
                    "tep_rt_async_sleep_ms_new"
                } else {
                    "tep_rt_async_sleep_ns_new"
                };
                self.declare(format!("void @{sym}(i64, ptr)"));
                self.line(format!("  call void @{sym}(i64 {dur}, ptr {slot})"));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::Timeout => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for timeout");
                };
                let res_ty = &fargs[0];
                let Ty::Adt(_, rargs) = res_ty else {
                    bail!("expected Result output inside timeout Future");
                };
                let elem = &rargs[0];
                let res_llvm = self.ty(res_ty);
                let has_val = self.async_has_val(elem);
                let ok_offset = if has_val != 0 {
                    self.async_field_offset(&res_llvm, "i32 0, i32 1, i32 0")
                } else {
                    "0".to_owned()
                };
                let ms = self.load(body, args[0]);
                let fut = self.load(body, args[1]);
                let state = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 0"));
                let vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 1"));
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(format!(
                    "void @tep_rt_async_timeout_ms_new(i64, ptr, ptr, {word}, {byte_arg}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_timeout_ms_new(i64 {ms}, ptr {state}, ptr {vtable}, {word} {ok_offset}, {byte_arg} {has_val}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::Join2 => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for join2");
                };
                let Ty::Tuple(parts) = &fargs[0] else {
                    bail!("expected tuple output inside join2 Future");
                };
                let (a_ty, b_ty) = (&parts[0], &parts[1]);
                let tup_llvm = self.ty(&fargs[0]);
                let a_llvm = self.ty(a_ty);
                let b_llvm = self.ty(b_ty);
                let a_has = self.async_has_val(a_ty);
                let b_has = self.async_has_val(b_ty);
                let a_size = self.async_size_expr(a_ty);
                let b_size = self.async_size_expr(b_ty);
                let a_align = if a_has != 0 {
                    self.async_align_expr(&a_llvm)
                } else {
                    "1".to_owned()
                };
                let b_align = if b_has != 0 {
                    self.async_align_expr(&b_llvm)
                } else {
                    "1".to_owned()
                };
                let a_drop = self.async_drop_fn(a_ty);
                let b_drop = self.async_drop_fn(b_ty);
                let a_off = if a_has != 0 {
                    self.async_field_offset(&tup_llvm, "i32 0, i32 0")
                } else {
                    "0".to_owned()
                };
                let b_off = if b_has != 0 {
                    self.async_field_offset(&tup_llvm, "i32 0, i32 1")
                } else {
                    "0".to_owned()
                };
                let fa = self.load(body, args[0]);
                let a_state = self.reg(format!("extractvalue {{ ptr, ptr }} {fa}, 0"));
                let a_vt = self.reg(format!("extractvalue {{ ptr, ptr }} {fa}, 1"));
                let fb = self.load(body, args[1]);
                let b_state = self.reg(format!("extractvalue {{ ptr, ptr }} {fb}, 0"));
                let b_vt = self.reg(format!("extractvalue {{ ptr, ptr }} {fb}, 1"));
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(
                    format!("void @tep_rt_async_join2_new(ptr, ptr, {word}, {word}, ptr, ptr, ptr, {word}, {word}, ptr, {word}, {word}, {byte_arg}, {byte_arg}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_join2_new(ptr {a_state}, ptr {a_vt}, {word} {a_size}, {word} {a_align}, ptr {a_drop}, ptr {b_state}, ptr {b_vt}, {word} {b_size}, {word} {b_align}, ptr {b_drop}, {word} {a_off}, {word} {b_off}, {byte_arg} {a_has}, {byte_arg} {b_has}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::JoinAll => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for join_all");
                };
                let Ty::Adt(_, vargs) = &fargs[0] else {
                    bail!("expected Vec output inside join_all Future");
                };
                let elem = &vargs[0];
                let elem_llvm = self.ty(elem);
                let has_val = self.async_has_val(elem);
                let elem_size = self.async_size_expr(elem);
                let elem_stride = elem_size.clone();
                let elem_align = if has_val != 0 {
                    self.async_align_expr(&elem_llvm)
                } else {
                    "1".to_owned()
                };
                let elem_drop = self.async_drop_fn(elem);
                let vec_val = self.load(body, args[0]);
                let data = self.reg(format!(
                    "extractvalue {{ ptr, {word}, {word} }} {vec_val}, 0"
                ));
                let len = self.reg(format!(
                    "extractvalue {{ ptr, {word}, {word} }} {vec_val}, 1"
                ));
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(
                    format!("void @tep_rt_async_join_all_new(ptr, {word}, {word}, {word}, {word}, ptr, {byte_arg}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_join_all_new(ptr {data}, {word} {len}, {word} {elem_size}, {word} {elem_align}, {word} {elem_stride}, ptr {elem_drop}, {byte_arg} {has_val}, ptr {slot})"
                ));
                // The input Vec's future pairs were moved into the join_all state; free only the outer Vec buffer.
                self.declare("void @tep_rt_free(ptr)");
                self.line(format!("  call void @tep_rt_free(ptr {data})"));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::Select2 => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for select2");
                };
                let either_ty = &fargs[0];
                let Ty::Adt(_, eargs) = either_ty else {
                    bail!("expected Either output inside select2 Future");
                };
                let (a_ty, b_ty) = (&eargs[0], &eargs[1]);
                let either_llvm = self.ty(either_ty);
                let a_has = self.async_has_val(a_ty);
                let b_has = self.async_has_val(b_ty);
                let first_off = if a_has != 0 {
                    self.async_field_offset(&either_llvm, "i32 0, i32 1, i32 0")
                } else {
                    "0".to_owned()
                };
                let second_off = if b_has != 0 {
                    self.async_field_offset(&either_llvm, "i32 0, i32 2, i32 0")
                } else {
                    "0".to_owned()
                };
                let fa = self.load(body, args[0]);
                let a_state = self.reg(format!("extractvalue {{ ptr, ptr }} {fa}, 0"));
                let a_vt = self.reg(format!("extractvalue {{ ptr, ptr }} {fa}, 1"));
                let fb = self.load(body, args[1]);
                let b_state = self.reg(format!("extractvalue {{ ptr, ptr }} {fb}, 0"));
                let b_vt = self.reg(format!("extractvalue {{ ptr, ptr }} {fb}, 1"));
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(
                    format!("void @tep_rt_async_select2_new(ptr, ptr, ptr, ptr, {word}, {word}, {byte_arg}, {byte_arg}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_select2_new(ptr {a_state}, ptr {a_vt}, ptr {b_state}, ptr {b_vt}, {word} {first_off}, {word} {second_off}, {byte_arg} {a_has}, {byte_arg} {b_has}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::BoxFuture => Ok(self.load(body, args[0])),

            // ---------------------------------------------------------------
            // CancellationToken
            // ---------------------------------------------------------------
            AsyncOp::CancelTokenNew => {
                self.declare("ptr @tep_rt_async_cancel_token_new()");
                let tok = self.reg("call ptr @tep_rt_async_cancel_token_new()");
                self.async_guard_non_null(&tok, span, "cancellation token allocation failed");
                Ok(tok)
            }
            AsyncOp::CancelTokenChild => {
                let parent = self.async_load_ref_ptr(body, args[0]);
                self.declare("ptr @tep_rt_async_cancel_token_child(ptr)");
                let child = self.reg(format!(
                    "call ptr @tep_rt_async_cancel_token_child(ptr {parent})"
                ));
                self.async_guard_non_null(&child, span, "cancellation token allocation failed");
                Ok(child)
            }
            AsyncOp::CancelTokenCancel => {
                let tok = self.async_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_async_cancel_token_cancel(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_cancel_token_cancel(ptr {tok})"
                ));
                Ok("zeroinitializer".into())
            }
            AsyncOp::CancelTokenIsCancelled => {
                let tok = self.async_load_ref_ptr(body, args[0]);
                self.declare(format!(
                    "{int_result} @tep_rt_async_cancel_token_is_cancelled(ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_async_cancel_token_is_cancelled(ptr {tok})"
                ));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }
            AsyncOp::CancelTokenCancelled => {
                let tok = self.async_load_ref_ptr(body, args[0]);
                let slot = self.scratch("{ ptr, ptr }");
                self.declare("void @tep_rt_async_cancel_token_cancelled_new(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_cancel_token_cancelled_new(ptr {tok}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }

            // ---------------------------------------------------------------
            // AsyncMutex
            // ---------------------------------------------------------------
            AsyncOp::AsyncMutexNew => {
                let Ty::Adt(_, targs) = out else {
                    bail!("expected AsyncMutex output");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.async_size_expr(elem);
                let align = if *elem == Ty::Unit || *elem == Ty::Never {
                    "1".to_owned()
                } else {
                    self.async_align_expr(&elem_ty)
                };
                let drop_fn = self.async_drop_fn(elem);
                self.declare(format!(
                    "ptr @tep_rt_async_mutex_new(ptr, {word}, {word}, ptr)"
                ));
                let m = self.reg(format!(
                    "call ptr @tep_rt_async_mutex_new(ptr %l{}, {word} {size}, {word} {align}, ptr {drop_fn})",
                    args[0]
                ));
                self.async_guard_non_null(&m, span, "async mutex allocation failed");
                Ok(m)
            }
            AsyncOp::AsyncMutexLock => {
                let m = self.async_load_ref_ptr(body, args[0]);
                let slot = self.scratch("{ ptr, ptr }");
                self.declare("void @tep_rt_async_mutex_lock_new(ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_mutex_lock_new(ptr {m}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::AsyncMutexTryLock => {
                let Ty::Adt(_, oargs) = out else {
                    bail!("expected Option output for async mutex try_lock");
                };
                let guard_ty = &oargs[0];
                let m = self.async_load_ref_ptr(body, args[0]);
                let data_slot = self.scratch("ptr");
                self.line(format!("  store ptr null, ptr {data_slot}"));
                self.declare(format!(
                    "{int_result} @tep_rt_async_mutex_try_lock(ptr, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_async_mutex_try_lock(ptr {m}, ptr {data_slot})"
                ));
                let ok = self.reg(format!("icmp ne i32 {rc}, 0"));
                let data = self.reg(format!("load ptr, ptr {data_slot}"));
                let g0 = self.reg(format!(
                    "insertvalue {{ ptr, ptr }} zeroinitializer, ptr {m}, 0"
                ));
                let guard = self.reg(format!("insertvalue {{ ptr, ptr }} {g0}, ptr {data}, 1"));
                Ok(self.optional(guard_ty, &ok, &guard))
            }
            AsyncOp::AsyncMutexUnlock => {
                let val = self.load(body, args[0]);
                let lock = self.reg(format!("extractvalue {{ ptr, ptr }} {val}, 0"));
                self.declare("void @tep_rt_async_mutex_unlock(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_mutex_unlock(ptr {lock})"
                ));
                Ok("zeroinitializer".into())
            }
            AsyncOp::AsyncMutexGuardDeref => {
                let val = self.load(body, args[0]);
                Ok(self.reg(format!("extractvalue {{ ptr, ptr }} {val}, 1")))
            }

            // ---------------------------------------------------------------
            // AsyncChannel
            // ---------------------------------------------------------------
            AsyncOp::AsyncChanBounded => {
                let Ty::Tuple(parts) = out else {
                    bail!("expected tuple output for async bounded channel");
                };
                let Ty::Adt(_, targs) = &parts[0] else {
                    bail!("expected AsyncSender ADT in async bounded channel output");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.async_size_expr(elem);
                let align = if *elem == Ty::Unit || *elem == Ty::Never {
                    "1".to_owned()
                } else {
                    self.async_align_expr(&elem_ty)
                };
                let drop_fn = self.async_drop_fn(elem);
                let cap = self.load(body, args[0]);
                self.declare(format!(
                    "ptr @tep_rt_async_chan_bounded({word}, {word}, {word}, {word}, ptr)"
                ));
                let ch = self.reg(format!(
                    "call ptr @tep_rt_async_chan_bounded({word} {cap}, {word} {size}, {word} {align}, {word} {size}, ptr {drop_fn})"
                ));
                self.async_guard_non_null(&ch, span, "async channel allocation failed");
                Ok(self.async_pair_ptr(&ch))
            }
            AsyncOp::AsyncChanUnbounded => {
                let Ty::Tuple(parts) = out else {
                    bail!("expected tuple output for async unbounded channel");
                };
                let Ty::Adt(_, targs) = &parts[0] else {
                    bail!("expected AsyncSender ADT in async unbounded channel output");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.async_size_expr(elem);
                let align = if *elem == Ty::Unit || *elem == Ty::Never {
                    "1".to_owned()
                } else {
                    self.async_align_expr(&elem_ty)
                };
                let drop_fn = self.async_drop_fn(elem);
                self.declare(format!(
                    "ptr @tep_rt_async_chan_unbounded({word}, {word}, {word}, ptr)"
                ));
                let ch = self.reg(format!(
                    "call ptr @tep_rt_async_chan_unbounded({word} {size}, {word} {align}, {word} {size}, ptr {drop_fn})"
                ));
                self.async_guard_non_null(&ch, span, "async channel allocation failed");
                Ok(self.async_pair_ptr(&ch))
            }
            AsyncOp::AsyncChanSenderClone => {
                let ch = self.async_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_async_chan_sender_clone(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_chan_sender_clone(ptr {ch})"
                ));
                Ok(ch)
            }
            AsyncOp::AsyncChanReceiverClone => {
                let ch = self.async_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_async_chan_receiver_clone(ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_chan_receiver_clone(ptr {ch})"
                ));
                Ok(ch)
            }
            AsyncOp::AsyncChanSend => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for async channel send");
                };
                let res_ty = &fargs[0];
                let res_llvm = self.ty(res_ty);
                let err_tag_off = self.async_field_offset(&res_llvm, "i32 0, i32 2, i32 0, i32 0");
                let err_val_off =
                    self.async_field_offset(&res_llvm, "i32 0, i32 2, i32 0, i32 1, i32 0");
                let ch = self.async_load_ref_ptr(body, args[0]);
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(format!(
                    "void @tep_rt_async_chan_send_new(ptr, ptr, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_chan_send_new(ptr {ch}, ptr %l{}, {word} {err_tag_off}, {word} {err_val_off}, ptr {slot})",
                    args[1]
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::AsyncChanTrySend => {
                let ch = self.async_load_ref_ptr(body, args[0]);
                self.declare(format!(
                    "{int_result} @tep_rt_async_chan_try_send(ptr, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_async_chan_try_send(ptr {ch}, ptr %l{})",
                    args[1]
                ));
                self.async_try_send_result(body, out, args[1], &rc)
            }
            AsyncOp::AsyncChanRecv => {
                let Ty::Adt(_, fargs) = out else {
                    bail!("expected Future output for async channel recv");
                };
                let res_ty = &fargs[0];
                let Ty::Adt(_, rargs) = res_ty else {
                    bail!("expected Result output inside async channel recv Future");
                };
                let elem = &rargs[0];
                let res_llvm = self.ty(res_ty);
                let ok_off = if self.async_has_val(elem) != 0 {
                    self.async_field_offset(&res_llvm, "i32 0, i32 1, i32 0")
                } else {
                    "0".to_owned()
                };
                let ch = self.async_load_ref_ptr(body, args[0]);
                let slot = self.scratch("{ ptr, ptr }");
                self.declare(format!(
                    "void @tep_rt_async_chan_recv_new(ptr, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_chan_recv_new(ptr {ch}, {word} {ok_off}, ptr {slot})"
                ));
                Ok(self.reg(format!("load {{ ptr, ptr }}, ptr {slot}")))
            }
            AsyncOp::AsyncChanTryRecv => {
                let Ty::Adt(_, out_args) = out else {
                    bail!("expected Result output for async channel try_recv");
                };
                let elem_ty = self.ty(&out_args[0]);
                let slot = self.scratch(&elem_ty);
                let ch = self.async_load_ref_ptr(body, args[0]);
                self.declare(format!(
                    "{int_result} @tep_rt_async_chan_try_recv(ptr, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_async_chan_try_recv(ptr {ch}, ptr {slot})"
                ));
                self.async_try_recv_result(out, &slot, &rc)
            }
            AsyncOp::AsyncChanLen => {
                let ch = self.async_load_ref_ptr(body, args[0]);
                self.declare(format!("{word} @tep_rt_async_chan_len(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_async_chan_len(ptr {ch})")))
            }
            AsyncOp::AsyncChanIsClosed => {
                let ch = self.async_load_ref_ptr(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_async_chan_is_closed(ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_async_chan_is_closed(ptr {ch})"
                ));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }
            _ => self.async_io_op(body, out, op, args, span),
        }
    }
}
