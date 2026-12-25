//! LLVM IR lowering for pinned `async fn` state machines and the uniform Future ABI.
//!
//! Future value ABI (`{ ptr state, ptr vtable }`, two pointer-sized words):
//! - `vtable[0]`: `void @drop_fn(ptr %state)` — drops active child future and all live
//!   frame locals, then frees `%state` via `tep_rt_free`.
//! - `vtable[1]`: `i8 @poll_fn(ptr %state, ptr %cx, ptr %out)` — returns `0` for `Pending`,
//!   or `1` for `Ready` after writing the result to `%out` (when output != `()` and `%out != null`).
//!
//! Each async frame is heap-allocated with `tep_rt_async_alloc` (zero-initialized) and
//! pinned at a stable address until `@drop_fn` frees it, so intra-frame borrows remain
//! valid across suspension points.
use super::*;
use anyhow::ensure;
use tep_compiler::async_lower::{self, AwaitPoint};

fn sanitize_async_symbol(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        match b {
            b'_' => out.push_str("__"),
            b'.' => out.push_str("_d"),
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => out.push(char::from(b)),
            _ => {
                let _ = write!(out, "_x{b:02x}");
            }
        }
    }
    out
}

impl Emitter<'_> {
    fn async_panic(&mut self, span: Span, msg: &str) {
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

    fn emit_future_drop_at(&mut self, slot: &str) {
        let id = self.id();
        let pair = self.reg(format!("load {{ ptr, ptr }}, ptr {slot}"));
        let state = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 0"));
        let vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 1"));
        let has_state = self.reg(format!("icmp ne ptr {state}, null"));
        self.line(format!(
            "  br i1 {has_state}, label %fdrop{id}, label %fdone{id}"
        ));
        self.line(format!("fdrop{id}:"));
        let drop_fn = self.reg(format!("load ptr, ptr {vtable}"));
        self.line(format!("  call void {drop_fn}(ptr {state})"));
        self.line(format!("  br label %fdone{id}"));
        self.line(format!("fdone{id}:"));
    }

    /// Drop glue body for `Ty::Future`, `Future[T]`, and `LocalFuture[T]`.
    /// `vtable[0]` owns freeing `state`, so callers must not call `tep_rt_free` afterward.
    pub(super) fn drop_future_contents(&mut self, _t: &Ty) {
        self.emit_future_drop_at("%self");
    }

    /// Emit `tep_rt_async_block_on` entry glue inside C `main` when tep `main` is `async fn`.
    pub(super) fn emit_async_main(&mut self, entry: &str, output: &Ty) {
        let int_arg = self.runtime_arg("i32");
        self.declare("void @tep_rt_async_block_on(ptr, ptr, ptr)");
        let fut = self.reg(format!("call {{ ptr, ptr }} @tep.{entry}()"));
        let state = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 0"));
        let vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {fut}, 1"));
        if output.is_adt("Result") {
            let ty = self.ty(output);
            self.declare(format!("void @tep_rt_io_error({int_arg}, {int_arg})"));
            let slot = self.reg(format!("alloca {ty}"));
            self.line(format!("  store {ty} zeroinitializer, ptr {slot}"));
            self.line(format!(
                "  call void @tep_rt_async_block_on(ptr {state}, ptr {vtable}, ptr {slot})"
            ));
            let result = self.reg(format!("load {ty}, ptr {slot}"));
            let tag = self.reg(format!("extractvalue {ty} {result}, 0"));
            let ok = self.reg(format!("icmp eq i8 {tag}, 0"));
            self.line(format!("  br i1 {ok}, label %success, label %failure"));
            self.line("success:\n  ret i32 0\nfailure:");
            let err = self.reg(format!("extractvalue {ty} {result}, 2, 0"));
            self.line(format!(
                "  call void @tep_rt_io_error({int_arg} 1, {int_arg} {err})"
            ));
            self.line("  ret i32 1");
        } else if *output == Ty::Unit {
            self.line(format!(
                "  call void @tep_rt_async_block_on(ptr {state}, ptr {vtable}, ptr null)"
            ));
            self.line("  ret i32 0");
        } else {
            let slot = self.reg("alloca i32");
            self.line(format!("  store i32 0, ptr {slot}"));
            self.line(format!(
                "  call void @tep_rt_async_block_on(ptr {state}, ptr {vtable}, ptr {slot})"
            ));
            let status = self.reg(format!("load i32, ptr {slot}"));
            self.line(format!("  ret i32 {status}"));
        }
    }

    /// Lower an `async fn` into:
    /// - frame type `%__af_<key>` = `{ i32 state, i32 active_await, { locals... }, [D x i1]?, [A x { ptr, ptr }]? }`
    /// - read-only vtable `@tep.vtable.async.<key>` = `[2 x ptr] [ptr @tep.__drop_<key>, ptr @tep.__poll_<key>]`
    /// - constructor `@tep.<name>(args...) -> { ptr, ptr }`
    /// - destructor `@tep.__drop_<key>(ptr %frame)`
    /// - poll function `@tep.__poll_<key>(ptr %frame, ptr %cx, ptr %out) -> i8`
    pub(super) fn emit_async_function(&mut self, body: &Body) -> Result<()> {
        let machine = async_lower::analyze(&self.program.world, body);
        ensure!(
            machine.drop_flags.len() == body.drop_flags,
            "async drop-flag count mismatch in {}: analyzed {}, body has {}",
            body.name,
            machine.drop_flags.len(),
            body.drop_flags
        );
        let span = self.program.world.functions[&body.name].span;
        let key = sanitize_async_symbol(&body.name);
        let frame_ty = format!("%__af_{key}");
        let vtable_sym = format!("@tep.vtable.async.{key}");
        let drop_sym = format!("@tep.__drop_{key}");
        let poll_sym = format!("@tep.__poll_{key}");

        let locals_ty = format!(
            "{{ {} }}",
            body.locals
                .iter()
                .map(|l| self.ty(&l.ty))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut fields = vec!["i32".to_string(), "i32".to_string(), locals_ty];
        let flags_field = if body.drop_flags > 0 {
            let idx = fields.len();
            fields.push(format!("[{} x i1]", body.drop_flags));
            Some(idx)
        } else {
            None
        };
        let children_field = if !machine.await_points.is_empty() {
            let idx = fields.len();
            fields.push(format!("[{} x {{ ptr, ptr }}]", machine.await_points.len()));
            Some(idx)
        } else {
            None
        };
        self.decls
            .insert(format!("{frame_ty} = type {{ {} }}", fields.join(", ")));
        self.decls.insert(format!(
            "{vtable_sym} = private constant [2 x ptr] [ptr {drop_sym}, ptr {poll_sym}]"
        ));

        self.emit_async_ctor(body, &frame_ty, &vtable_sym, flags_field, &machine);
        self.emit_async_drop(
            body,
            &frame_ty,
            &drop_sym,
            flags_field,
            children_field,
            &machine,
        );
        self.emit_async_poll(
            body,
            &frame_ty,
            &poll_sym,
            flags_field,
            children_field,
            &machine,
            span,
        )
    }

    fn emit_async_ctor(
        &mut self,
        body: &Body,
        frame_ty: &str,
        vtable_sym: &str,
        flags_field: Option<usize>,
        machine: &async_lower::AsyncMachine,
    ) {
        let word = self.word();
        self.next = 0;
        let arg_tys = self.program.world.functions[&body.name].args.clone();
        let params = arg_tys
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} %a{i}", self.ty(t)))
            .collect::<Vec<_>>()
            .join(", ");
        let linkage = if !self.program.world.config.executable
            && self
                .program
                .world
                .items
                .get(&body.name)
                .is_some_and(|i| i.public)
            && self.program.world.functions[&body.name].export.is_none()
        {
            "hidden"
        } else {
            "internal"
        };
        self.line(format!(
            "define {linkage} {{ ptr, ptr }} @tep.{}({params}) {{",
            body.name
        ));
        self.line("entry:");
        self.declare(format!("ptr @tep_rt_async_alloc({word})"));
        let frame_size =
            format!("ptrtoint (ptr getelementptr ({frame_ty}, ptr null, i32 1) to {word})");
        let frame = self.reg(format!("call ptr @tep_rt_async_alloc({word} {frame_size})"));
        for (i, ty) in arg_tys.iter().enumerate().take(body.args) {
            let arg_ty = self.ty(ty);
            let dst = self.reg(format!(
                "getelementptr inbounds {frame_ty}, ptr {frame}, i32 0, i32 2, i32 {i}"
            ));
            self.line(format!("  store {arg_ty} %a{i}, ptr {dst}"));
        }
        if let Some(ff) = flags_field {
            for &flag in &machine.param_flags {
                let fptr = self.reg(format!(
                    "getelementptr inbounds {frame_ty}, ptr {frame}, i32 0, i32 {ff}, i32 {flag}"
                ));
                self.line(format!("  store i1 true, ptr {fptr}"));
            }
        }
        let first = self.reg(format!(
            "insertvalue {{ ptr, ptr }} zeroinitializer, ptr {frame}, 0"
        ));
        let pair = self.reg(format!(
            "insertvalue {{ ptr, ptr }} {first}, ptr {vtable_sym}, 1"
        ));
        self.line(format!("  ret {{ ptr, ptr }} {pair}"));
        self.line("}");
    }

    fn emit_async_drop(
        &mut self,
        body: &Body,
        frame_ty: &str,
        drop_sym: &str,
        flags_field: Option<usize>,
        children_field: Option<usize>,
        machine: &async_lower::AsyncMachine,
    ) {
        self.next = 0;
        self.line(format!("define internal void {drop_sym}(ptr %frame) {{"));
        self.line("entry:");
        let non_null = self.reg("icmp ne ptr %frame, null");
        self.line(format!(
            "  br i1 {non_null}, label %drop_check, label %drop_ret"
        ));
        self.line("drop_check:");
        let state_ptr = self.reg(format!(
            "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 0"
        ));
        let state = self.reg(format!("load i32, ptr {state_ptr}"));
        let completed = self.reg(format!("icmp eq i32 {state}, -1"));
        self.line(format!(
            "  br i1 {completed}, label %drop_free, label %drop_active"
        ));
        self.line("drop_active:");
        if let Some(cf) = children_field {
            let active_ptr = self.reg(format!(
                "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 1"
            ));
            let active = self.reg(format!("load i32, ptr {active_ptr}"));
            self.line(format!("  switch i32 {active}, label %drop_locals ["));
            for ap in &machine.await_points {
                self.line(format!(
                    "    i32 {}, label %drop_child_{}",
                    ap.id + 1,
                    ap.id
                ));
            }
            self.line("  ]");
            for ap in &machine.await_points {
                self.line(format!("drop_child_{}:", ap.id));
                let slot = self.reg(format!(
                    "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {cf}, i32 {}",
                    ap.id
                ));
                self.emit_future_drop_at(&slot);
                self.line("  br label %drop_locals");
            }
        } else {
            self.line("  br label %drop_locals");
        }
        self.line("drop_locals:");
        if let Some(ff) = flags_field {
            let bases: BTreeSet<Local> = machine.drop_flags.keys().map(|p| p.base).collect();
            for base in bases {
                self.line(format!(
                    "  %l{base} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 2, i32 {base}"
                ));
            }
            for &flag in machine.drop_flags.values() {
                self.line(format!(
                    "  %flag{flag} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {ff}, i32 {flag}"
                ));
            }
            for (place, &flag) in machine.drop_flags.iter().rev() {
                self.destroy(body, place, Some(flag));
            }
        }
        self.line("  br label %drop_free");
        self.line("drop_free:");
        self.declare("void @tep_rt_free(ptr)");
        self.line("  call void @tep_rt_free(ptr %frame)");
        self.line("  br label %drop_ret");
        self.line("drop_ret:");
        self.line("  ret void");
        self.line("}");
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_async_poll(
        &mut self,
        body: &Body,
        frame_ty: &str,
        poll_sym: &str,
        flags_field: Option<usize>,
        children_field: Option<usize>,
        machine: &async_lower::AsyncMachine,
        span: Span,
    ) -> Result<()> {
        let byte_result = self.runtime_result("i8");
        let word = self.word();
        self.next = 0;
        let output = self.program.world.functions[&body.name].output.clone();
        let debug = self.debug_function(body, &poll_sym[1..]);
        self.line(format!(
            "define internal {byte_result} {poll_sym}(ptr %frame, ptr %cx, ptr %out){debug} {{"
        ));
        self.line("entry:");
        let state_ptr = self.reg(format!(
            "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 0"
        ));
        let active_ptr = self.reg(format!(
            "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 1"
        ));
        if let Some(ff) = flags_field {
            for flag in 0..body.drop_flags {
                self.line(format!(
                    "  %flag{flag} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {ff}, i32 {flag}"
                ));
            }
        }
        for i in 0..body.locals.len() {
            self.line(format!(
                "  %l{i} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 2, i32 {i}"
            ));
        }
        self.debug_locals(body);
        let scratch_pos = self.code.len();
        let state = self.reg(format!("load i32, ptr {state_ptr}"));
        self.line(format!("  switch i32 {state}, label %poll_default ["));
        self.line("    i32 0, label %bb0");
        for ap in &machine.await_points {
            self.line(format!(
                "    i32 {}, label %poll_await_{}",
                ap.id + 1,
                ap.id
            ));
        }
        self.line("  ]");
        self.line("poll_default:");
        self.async_panic(span, "polled completed future");
        self.line("  unreachable");

        let await_map: BTreeMap<(BlockId, usize), &AwaitPoint> = machine
            .await_points
            .iter()
            .map(|ap| ((ap.block, ap.stmt_idx), ap))
            .collect();
        let reachable = body.reachable();

        for (block_id, block) in body.blocks.iter().enumerate() {
            if !reachable[block_id] {
                continue;
            }
            self.line(format!("bb{block_id}:"));
            for (stmt_idx, inst) in block.stmts.iter().enumerate() {
                self.debug_location(inst);
                if let Some(ap) = await_map.get(&(block_id, stmt_idx)) {
                    let cf = children_field.expect("await point requires child slot array");
                    let fut_val = self.reg(format!("load {{ ptr, ptr }}, ptr %l{}", ap.fut_local));
                    // Clearing the moved future's drop flags here is idempotent with
                    // `cleanup::elaborate` and guarantees no double-drop if cancelled.
                    for (place, &flag) in &machine.drop_flags {
                        if place.base == ap.fut_local {
                            self.line(format!("  store i1 false, ptr %flag{flag}"));
                        }
                    }
                    let init_slot = self.reg(format!(
                        "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {cf}, i32 {}",
                        ap.id
                    ));
                    self.line(format!("  store {{ ptr, ptr }} {fut_val}, ptr {init_slot}"));
                    self.line(format!("  store i32 {}, ptr {state_ptr}", ap.id + 1));
                    self.line(format!("  store i32 {}, ptr {active_ptr}", ap.id + 1));
                    self.line(format!("  br label %poll_await_{}", ap.id));

                    // Recompute child slot and out pointer inside `poll_await_{k}` because
                    // re-polls after `Pending` jump here directly from `entry`.
                    self.line(format!("poll_await_{}:", ap.id));
                    let cslot = self.reg(format!(
                        "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {cf}, i32 {}",
                        ap.id
                    ));
                    let pair = self.reg(format!("load {{ ptr, ptr }}, ptr {cslot}"));
                    let c_state = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 0"));
                    let c_vtable = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 1"));
                    let poll_slot =
                        self.reg(format!("getelementptr ptr, ptr {c_vtable}, {word} 1"));
                    let c_poll = self.reg(format!("load ptr, ptr {poll_slot}"));
                    let out_ptr = if ap.output == Ty::Unit || ap.output == Ty::Never {
                        "null".to_string()
                    } else {
                        self.address(body, &ap.dst)
                    };
                    let status = self.reg(format!(
                        "call {byte_result} {c_poll}(ptr {c_state}, ptr %cx, ptr {out_ptr})"
                    ));
                    let ready = self.reg(format!("icmp ne i8 {status}, 0"));
                    self.line(format!(
                        "  br i1 {ready}, label %await_ready_{}, label %await_pending_{}",
                        ap.id, ap.id
                    ));

                    self.line(format!("await_pending_{}:", ap.id));
                    self.line("  ret i8 0");

                    self.line(format!("await_ready_{}:", ap.id));
                    self.line(format!("  store i32 0, ptr {active_ptr}"));
                    self.line(format!(
                        "  store {{ ptr, ptr }} zeroinitializer, ptr {cslot}"
                    ));
                    let drop_non_null = self.reg(format!("icmp ne ptr {c_state}, null"));
                    let did = self.id();
                    self.line(format!(
                        "  br i1 {drop_non_null}, label %await_cdrop_{did}, label %resume_await_{}",
                        ap.id
                    ));
                    self.line(format!("await_cdrop_{did}:"));
                    let c_drop = self.reg(format!("load ptr, ptr {c_vtable}"));
                    self.line(format!("  call void {c_drop}(ptr {c_state})"));
                    self.line(format!("  br label %resume_await_{}", ap.id));

                    self.line(format!("resume_await_{}:", ap.id));
                    continue;
                }
                match &inst.kind {
                    Op::Set(dst, value) => {
                        let ty = self.program.world.place_ty(body, dst);
                        let rhs = self.rvalue(body, &ty, value, inst.span)?;
                        self.store_place(body, dst, &ty, &rhs);
                    }
                    Op::Bounds(p, i) => {
                        let (_, len) = self.sequence(body, p);
                        let index = self.load(body, *i);
                        let size = self.ty(&Ty::USIZE);
                        let bad = self.reg(format!("icmp uge {size} {index}, {len}"));
                        self.guard(&bad, inst.span, "index out of bounds");
                    }
                    Op::Flag(flag, value) => {
                        self.line(format!("  store i1 {value}, ptr %flag{flag}"));
                    }
                    Op::Destroy(p, flag) => self.destroy(body, p, *flag),
                    Op::End(_) | Op::Reserve(_) | Op::Release(_) => {}
                }
            }
            match block.term {
                Term::Goto(to) => self.line(format!("  br label %bb{to}")),
                Term::If(test, yes, no) => {
                    let value = self.load(body, test);
                    self.line(format!("  br i1 {value}, label %bb{yes}, label %bb{no}"));
                }
                Term::Return(id) => {
                    if output != Ty::Unit && output != Ty::Never {
                        let ret_ty = self.ty(&output);
                        let has_out = self.reg("icmp ne ptr %out, null");
                        let rid = self.id();
                        self.line(format!(
                            "  br i1 {has_out}, label %ret_store_{rid}, label %ret_drop_{rid}"
                        ));
                        self.line(format!("ret_store_{rid}:"));
                        let value = self.load(body, id);
                        self.line(format!("  store {ret_ty} {value}, ptr %out"));
                        self.line(format!("  br label %ret_done_{rid}"));
                        self.line(format!("ret_drop_{rid}:"));
                        if self.program.world.needs_drop(&output) {
                            let drop_fn = self.drop_name(&output);
                            self.line(format!("  call void {drop_fn}(ptr %l{id})"));
                        }
                        self.line(format!("  br label %ret_done_{rid}"));
                        self.line(format!("ret_done_{rid}:"));
                    }
                    for (place, &flag) in &machine.drop_flags {
                        if place.base == id {
                            self.line(format!("  store i1 false, ptr %flag{flag}"));
                        }
                    }
                    self.line(format!("  store i32 -1, ptr {state_ptr}"));
                    self.line(format!("  store i32 0, ptr {active_ptr}"));
                    self.line("  ret i8 1");
                }
                Term::Unreachable => self.line("  unreachable"),
                Term::Open => bail!("unterminated block in {}", body.name),
            }
        }
        self.line("}");
        self.debug_instructions();
        self.code.insert_str(scratch_pos, &self.scratch);
        self.scratch.clear();
        Ok(())
    }
}
