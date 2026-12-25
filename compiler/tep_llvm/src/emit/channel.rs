//! LLVM IR lowering for `ChanOp` MPMC channels, oneshot channels, select, and drop glue.
use super::*;

enum SendErrKind {
    Single,
    FullOrDisconnected,
    TimeoutOrDisconnected,
}

enum RecvErrKind {
    Single,
    EmptyOrDisconnected,
    TimeoutOrDisconnected,
}

impl Emitter<'_> {
    fn chan_align_expr(&self, ty: &str) -> String {
        let word = self.word();
        format!("ptrtoint (ptr getelementptr ({{ i1, {ty} }}, ptr null, i32 0, i32 1) to {word})")
    }

    fn chan_drop_fn(&mut self, inner: &Ty) -> String {
        if self.program.world.needs_drop(inner) {
            self.drop_name(inner)
        } else {
            "null".to_owned()
        }
    }

    fn chan_pair(&mut self, ptr: &str) -> String {
        let first = self.reg(format!(
            "insertvalue {{ ptr, ptr }} zeroinitializer, ptr {ptr}, 0"
        ));
        self.reg(format!("insertvalue {{ ptr, ptr }} {first}, ptr {ptr}, 1"))
    }

    fn chan_load_ref_ptr(&mut self, body: &Body, id: Local) -> String {
        let r = self.load(body, id);
        self.reg(format!("load ptr, ptr {r}"))
    }

    fn chan_guard_non_null(&mut self, ptr: &str, span: Span, msg: &str) {
        let is_null = self.reg(format!("icmp eq ptr {ptr}, null"));
        self.guard(&is_null, span, msg);
    }

    fn chan_send_result(
        &mut self,
        body: &Body,
        out: &Ty,
        val_local: Local,
        rc: &str,
        kind: SendErrKind,
    ) -> Result<String> {
        let out_ty = self.ty(out);
        let Ty::Adt(_, out_args) = out else {
            bail!("expected Result output for channel send");
        };
        let err_ty = self.ty(&out_args[1]);
        let elem_ty = self.ty(body.ty(val_local));
        let id = self.id();
        let is_ok = self.reg(format!("icmp eq i32 {rc}, 0"));
        self.line(format!(
            "  br i1 {is_ok}, label %ch_ok{id}, label %ch_err{id}"
        ));
        self.line(format!("ch_ok{id}:"));
        let ok_res = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
        self.line(format!("  br label %ch_done{id}"));

        self.line(format!("ch_err{id}:"));
        let val = self.load(body, val_local);
        let err_res = match kind {
            SendErrKind::Single => {
                let err_val = self.reg(format!(
                    "insertvalue {err_ty} zeroinitializer, {elem_ty} {val}, 1, 0"
                ));
                let tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                self.reg(format!(
                    "insertvalue {out_ty} {tag}, {err_ty} {err_val}, 2, 0"
                ))
            }
            SendErrKind::FullOrDisconnected | SendErrKind::TimeoutOrDisconnected => {
                let alt_code = match kind {
                    SendErrKind::FullOrDisconnected => 1,
                    SendErrKind::TimeoutOrDisconnected => 3,
                    SendErrKind::Single => unreachable!(),
                };
                let is_alt = self.reg(format!("icmp eq i32 {rc}, {alt_code}"));
                self.line(format!(
                    "  br i1 {is_alt}, label %ch_alt{id}, label %ch_disc{id}"
                ));
                self.line(format!("ch_alt{id}:"));
                let alt_err = self.reg(format!(
                    "insertvalue {err_ty} zeroinitializer, {elem_ty} {val}, 1, 0"
                ));
                self.line(format!("  br label %ch_pack{id}"));
                self.line(format!("ch_disc{id}:"));
                let disc_tag = self.reg(format!("insertvalue {err_ty} zeroinitializer, i8 1, 0"));
                let disc_err = self.reg(format!(
                    "insertvalue {err_ty} {disc_tag}, {elem_ty} {val}, 2, 0"
                ));
                self.line(format!("  br label %ch_pack{id}"));
                self.line(format!("ch_pack{id}:"));
                let err_val = self.reg(format!(
                    "phi {err_ty} [ {alt_err}, %ch_alt{id} ], [ {disc_err}, %ch_disc{id} ]"
                ));
                let tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                self.reg(format!(
                    "insertvalue {out_ty} {tag}, {err_ty} {err_val}, 2, 0"
                ))
            }
        };
        let err_pred = match kind {
            SendErrKind::Single => format!("%ch_err{id}"),
            SendErrKind::FullOrDisconnected | SendErrKind::TimeoutOrDisconnected => {
                format!("%ch_pack{id}")
            }
        };
        self.line(format!("  br label %ch_done{id}"));
        self.line(format!("ch_done{id}:"));
        Ok(self.reg(format!(
            "phi {out_ty} [ {ok_res}, %ch_ok{id} ], [ {err_res}, {err_pred} ]"
        )))
    }

    fn chan_recv_result(
        &mut self,
        out: &Ty,
        slot: &str,
        rc: &str,
        kind: RecvErrKind,
    ) -> Result<String> {
        let out_ty = self.ty(out);
        let Ty::Adt(_, out_args) = out else {
            bail!("expected Result output for channel recv");
        };
        let elem_ty = self.ty(&out_args[0]);
        let err_ty = self.ty(&out_args[1]);
        let id = self.id();
        let is_ok = self.reg(format!("icmp eq i32 {rc}, 0"));
        self.line(format!(
            "  br i1 {is_ok}, label %ch_ok{id}, label %ch_err{id}"
        ));
        self.line(format!("ch_ok{id}:"));
        let val = self.reg(format!("load {elem_ty}, ptr {slot}"));
        let ok_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 0, 0"));
        let ok_res = self.reg(format!(
            "insertvalue {out_ty} {ok_tag}, {elem_ty} {val}, 1, 0"
        ));
        self.line(format!("  br label %ch_done{id}"));

        self.line(format!("ch_err{id}:"));
        let err_res = match kind {
            RecvErrKind::Single => {
                self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"))
            }
            RecvErrKind::EmptyOrDisconnected | RecvErrKind::TimeoutOrDisconnected => {
                let alt_code = match kind {
                    RecvErrKind::EmptyOrDisconnected => 1,
                    RecvErrKind::TimeoutOrDisconnected => 3,
                    RecvErrKind::Single => unreachable!(),
                };
                let is_alt = self.reg(format!("icmp eq i32 {rc}, {alt_code}"));
                let err_tag_i8 = self.reg(format!("select i1 {is_alt}, i8 0, i8 1"));
                let err_val = self.reg(format!(
                    "insertvalue {err_ty} zeroinitializer, i8 {err_tag_i8}, 0"
                ));
                let tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                self.reg(format!(
                    "insertvalue {out_ty} {tag}, {err_ty} {err_val}, 2, 0"
                ))
            }
        };
        self.line(format!("  br label %ch_done{id}"));
        self.line(format!("ch_done{id}:"));
        Ok(self.reg(format!(
            "phi {out_ty} [ {ok_res}, %ch_ok{id} ], [ {err_res}, %ch_err{id} ]"
        )))
    }

    pub(super) fn drop_channel_contents(&mut self, t: &Ty) -> bool {
        let Ty::Adt(name, _) = t else {
            return false;
        };
        let Some(kind) =
            tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, name)
        else {
            return false;
        };
        let sym = match kind {
            "Sender" => "tep_rt_chan_sender_drop",
            "Receiver" => "tep_rt_chan_receiver_drop",
            "OneshotSender" => "tep_rt_oneshot_sender_drop",
            "OneshotReceiver" => "tep_rt_oneshot_receiver_drop",
            "Select" => "tep_rt_select_drop",
            _ => return false,
        };
        let p = self.reg("load ptr, ptr %self");
        self.declare(format!("void @{sym}(ptr)"));
        self.line(format!("  call void @{sym}(ptr {p})"));
        true
    }

    pub(super) fn channel_op(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &ChanOp,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let word = self.word();
        match op {
            // ---------------------------------------------------------------
            // MPMC channel creation and cloning
            // ---------------------------------------------------------------
            ChanOp::Bounded => {
                let Ty::Tuple(parts) = out else {
                    bail!("expected tuple output for bounded channel");
                };
                let Ty::Adt(_, targs) = &parts[0] else {
                    bail!("expected Sender ADT in bounded channel output");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.chan_align_expr(&elem_ty);
                let drop_fn = self.chan_drop_fn(elem);
                let cap = self.load(body, args[0]);
                self.declare(format!(
                    "ptr @tep_rt_chan_bounded({word}, {word}, {word}, ptr)"
                ));
                let ch = self.reg(format!(
                    "call ptr @tep_rt_chan_bounded({word} {cap}, {word} {size}, {word} {align}, ptr {drop_fn})"
                ));
                self.chan_guard_non_null(&ch, span, "channel allocation failed");
                Ok(self.chan_pair(&ch))
            }
            ChanOp::Unbounded => {
                let Ty::Tuple(parts) = out else {
                    bail!("expected tuple output for unbounded channel");
                };
                let Ty::Adt(_, targs) = &parts[0] else {
                    bail!("expected Sender ADT in unbounded channel output");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.chan_align_expr(&elem_ty);
                let drop_fn = self.chan_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_chan_unbounded({word}, {word}, ptr)"));
                let ch = self.reg(format!(
                    "call ptr @tep_rt_chan_unbounded({word} {size}, {word} {align}, ptr {drop_fn})"
                ));
                self.chan_guard_non_null(&ch, span, "channel allocation failed");
                Ok(self.chan_pair(&ch))
            }
            ChanOp::SenderClone => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_chan_sender_clone(ptr)");
                self.line(format!("  call void @tep_rt_chan_sender_clone(ptr {ch})"));
                Ok(ch)
            }
            ChanOp::ReceiverClone => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare("void @tep_rt_chan_receiver_clone(ptr)");
                self.line(format!("  call void @tep_rt_chan_receiver_clone(ptr {ch})"));
                Ok(ch)
            }

            // ---------------------------------------------------------------
            // MPMC send / recv
            // ---------------------------------------------------------------
            ChanOp::Send => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_chan_send(ptr, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_chan_send(ptr {ch}, ptr %l{})",
                    args[1]
                ));
                self.chan_send_result(body, out, args[1], &rc, SendErrKind::Single)
            }
            ChanOp::TrySend => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_chan_try_send(ptr, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_chan_try_send(ptr {ch}, ptr %l{})",
                    args[1]
                ));
                self.chan_send_result(body, out, args[1], &rc, SendErrKind::FullOrDisconnected)
            }
            ChanOp::SendTimeoutMs => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                let ms = self.load(body, args[2]);
                self.declare(format!(
                    "{int_result} @tep_rt_chan_send_timeout_ms(ptr, ptr, i64)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_chan_send_timeout_ms(ptr {ch}, ptr %l{}, i64 {ms})",
                    args[1]
                ));
                self.chan_send_result(body, out, args[1], &rc, SendErrKind::TimeoutOrDisconnected)
            }
            ChanOp::Recv | ChanOp::TryRecv => {
                let Ty::Adt(_, out_args) = out else {
                    bail!("expected Result output for channel recv");
                };
                let elem_ty = self.ty(&out_args[0]);
                let slot = self.scratch(&elem_ty);
                let ch = self.chan_load_ref_ptr(body, args[0]);
                let (sym, kind) = if matches!(op, ChanOp::Recv) {
                    ("tep_rt_chan_recv", RecvErrKind::Single)
                } else {
                    ("tep_rt_chan_try_recv", RecvErrKind::EmptyOrDisconnected)
                };
                self.declare(format!("{int_result} @{sym}(ptr, ptr)"));
                let rc = self.reg(format!("call {int_result} @{sym}(ptr {ch}, ptr {slot})"));
                self.chan_recv_result(out, &slot, &rc, kind)
            }
            ChanOp::RecvTimeoutMs => {
                let Ty::Adt(_, out_args) = out else {
                    bail!("expected Result output for channel recv_timeout_ms");
                };
                let elem_ty = self.ty(&out_args[0]);
                let slot = self.scratch(&elem_ty);
                let ch = self.chan_load_ref_ptr(body, args[0]);
                let ms = self.load(body, args[1]);
                self.declare(format!(
                    "{int_result} @tep_rt_chan_recv_timeout_ms(ptr, ptr, i64)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_chan_recv_timeout_ms(ptr {ch}, ptr {slot}, i64 {ms})"
                ));
                self.chan_recv_result(out, &slot, &rc, RecvErrKind::TimeoutOrDisconnected)
            }

            // ---------------------------------------------------------------
            // MPMC inspection and close
            // ---------------------------------------------------------------
            ChanOp::Len => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare(format!("{word} @tep_rt_chan_len(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_chan_len(ptr {ch})")))
            }
            ChanOp::Capacity => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare(format!("{word} @tep_rt_chan_cap(ptr)"));
                Ok(self.reg(format!("call {word} @tep_rt_chan_cap(ptr {ch})")))
            }
            ChanOp::IsDisconnected => {
                let ch = self.chan_load_ref_ptr(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_chan_is_disconnected(ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_chan_is_disconnected(ptr {ch})"
                ));
                Ok(self.reg(format!("icmp ne i32 {rc}, 0")))
            }
            ChanOp::CloseSender => {
                let ch = self.load(body, args[0]);
                self.declare("void @tep_rt_chan_close_sender(ptr)");
                self.line(format!("  call void @tep_rt_chan_close_sender(ptr {ch})"));
                Ok("zeroinitializer".into())
            }
            ChanOp::CloseReceiver => {
                let ch = self.load(body, args[0]);
                self.declare("void @tep_rt_chan_receiver_drop(ptr)");
                self.line(format!("  call void @tep_rt_chan_receiver_drop(ptr {ch})"));
                Ok("zeroinitializer".into())
            }

            // ---------------------------------------------------------------
            // Oneshot channel
            // ---------------------------------------------------------------
            ChanOp::OneshotNew => {
                let Ty::Tuple(parts) = out else {
                    bail!("expected tuple output for oneshot channel");
                };
                let Ty::Adt(_, targs) = &parts[0] else {
                    bail!("expected OneshotSender ADT in oneshot channel output");
                };
                let elem = &targs[0];
                let elem_ty = self.ty(elem);
                let size = self.stride(elem);
                let align = self.chan_align_expr(&elem_ty);
                let drop_fn = self.chan_drop_fn(elem);
                self.declare(format!("ptr @tep_rt_oneshot_new({word}, {word}, ptr)"));
                let os = self.reg(format!(
                    "call ptr @tep_rt_oneshot_new({word} {size}, {word} {align}, ptr {drop_fn})"
                ));
                self.chan_guard_non_null(&os, span, "oneshot channel allocation failed");
                Ok(self.chan_pair(&os))
            }
            ChanOp::OneshotSend => {
                let os = self.load(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_oneshot_send(ptr, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oneshot_send(ptr {os}, ptr %l{})",
                    args[1]
                ));
                // `self` is consumed by value (drop flag cleared); release the handle once.
                self.declare("void @tep_rt_oneshot_sender_drop(ptr)");
                self.line(format!("  call void @tep_rt_oneshot_sender_drop(ptr {os})"));
                self.chan_send_result(body, out, args[1], &rc, SendErrKind::Single)
            }
            ChanOp::OneshotRecv => {
                let Ty::Adt(_, out_args) = out else {
                    bail!("expected Result output for oneshot recv");
                };
                let elem_ty = self.ty(&out_args[0]);
                let slot = self.scratch(&elem_ty);
                let os = self.load(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_oneshot_recv(ptr, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oneshot_recv(ptr {os}, ptr {slot})"
                ));
                // `self` is consumed by value (drop flag cleared); release the handle once.
                self.declare("void @tep_rt_oneshot_receiver_drop(ptr)");
                self.line(format!(
                    "  call void @tep_rt_oneshot_receiver_drop(ptr {os})"
                ));
                self.chan_recv_result(out, &slot, &rc, RecvErrKind::Single)
            }
            ChanOp::OneshotTryRecv => {
                let Ty::Adt(_, out_args) = out else {
                    bail!("expected Result output for oneshot try_recv");
                };
                let elem_ty = self.ty(&out_args[0]);
                let slot = self.scratch(&elem_ty);
                let os = self.chan_load_ref_ptr(body, args[0]);
                self.declare(format!("{int_result} @tep_rt_oneshot_try_recv(ptr, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oneshot_try_recv(ptr {os}, ptr {slot})"
                ));
                self.chan_recv_result(out, &slot, &rc, RecvErrKind::EmptyOrDisconnected)
            }
            ChanOp::OneshotRecvTimeoutMs => {
                let Ty::Adt(_, out_args) = out else {
                    bail!("expected Result output for oneshot recv_timeout_ms");
                };
                let elem_ty = self.ty(&out_args[0]);
                let slot = self.scratch(&elem_ty);
                let os = self.chan_load_ref_ptr(body, args[0]);
                let ms = self.load(body, args[1]);
                self.declare(format!(
                    "{int_result} @tep_rt_oneshot_recv_timeout_ms(ptr, ptr, i64)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_oneshot_recv_timeout_ms(ptr {os}, ptr {slot}, i64 {ms})"
                ));
                self.chan_recv_result(out, &slot, &rc, RecvErrKind::TimeoutOrDisconnected)
            }

            // ---------------------------------------------------------------
            // Select
            // ---------------------------------------------------------------
            ChanOp::SelectNew => {
                self.declare("ptr @tep_rt_select_new()");
                let sel = self.reg("call ptr @tep_rt_select_new()");
                self.chan_guard_non_null(&sel, span, "select allocation failed");
                Ok(sel)
            }
            ChanOp::SelectAddRecv => {
                let sel = self.chan_load_ref_ptr(body, args[0]);
                let ch = self.chan_load_ref_ptr(body, args[1]);
                self.declare(format!("{word} @tep_rt_select_add_recv(ptr, ptr)"));
                let idx = self.reg(format!(
                    "call {word} @tep_rt_select_add_recv(ptr {sel}, ptr {ch})"
                ));
                let bad = self.reg(format!("icmp eq {word} {idx}, -1"));
                self.guard(&bad, span, "select registration failed");
                Ok(idx)
            }
            ChanOp::SelectReady | ChanOp::SelectTryReady => {
                let sel = self.chan_load_ref_ptr(body, args[0]);
                let slot = self.scratch(word);
                self.line(format!("  store {word} 0, ptr {slot}"));
                let sym = if matches!(op, ChanOp::SelectReady) {
                    "tep_rt_select_ready"
                } else {
                    "tep_rt_select_try_ready"
                };
                self.declare(format!("{int_result} @{sym}(ptr, ptr)"));
                let rc = self.reg(format!("call {int_result} @{sym}(ptr {sel}, ptr {slot})"));
                let ok = self.reg(format!("icmp eq i32 {rc}, 0"));
                let idx = self.reg(format!("load {word}, ptr {slot}"));
                Ok(self.optional(&Ty::USIZE, &ok, &idx))
            }
            ChanOp::SelectReadyTimeoutMs => {
                let sel = self.chan_load_ref_ptr(body, args[0]);
                let ms = self.load(body, args[1]);
                let slot = self.scratch(word);
                self.line(format!("  store {word} 0, ptr {slot}"));
                self.declare(format!(
                    "{int_result} @tep_rt_select_ready_timeout_ms(ptr, i64, ptr)"
                ));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_select_ready_timeout_ms(ptr {sel}, i64 {ms}, ptr {slot})"
                ));
                let ok = self.reg(format!("icmp eq i32 {rc}, 0"));
                let idx = self.reg(format!("load {word}, ptr {slot}"));
                Ok(self.optional(&Ty::USIZE, &ok, &idx))
            }
            ChanOp::SelectDrop => {
                let sel = self.load(body, args[0]);
                self.declare("void @tep_rt_select_drop(ptr)");
                self.line(format!("  call void @tep_rt_select_drop(ptr {sel})"));
                Ok("zeroinitializer".into())
            }
        }
    }
}
