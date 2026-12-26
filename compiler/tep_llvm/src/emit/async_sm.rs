//! LLVM IR lowering for pinned `async fn` state machines and the uniform Future ABI.
//!
//! Future value ABI (`{ ptr state, ptr vtable }`, two pointer-sized words):
//! - `vtable[0]`: `void @drop_fn(ptr %state)` — drops active child future and all live
//!   frame locals, then frees `%state` via `tep_rt_free`.
//! - `vtable[1]`: `i8 @poll_fn(ptr %state, ptr %cx, ptr %out)` — returns `0` for `Pending`,
//!   or `1` for `Ready` after writing the result to `%out` (when output != `()` and `%out != null`).
//!
//! An escaping frame is allocated with `tep_rt_async_alloc` (zero-initialized) and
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

/// A yield immediately consumed by await needs just the resume state. Match
/// the checked MIR of the intrinsic or its trivial forwarding wrapper, never
/// a source name. No intervening instruction may observe or move the handle.
fn immediate_yield(program: &Program, body: &Body, ap: &AwaitPoint) -> Option<usize> {
    if ap.output != Ty::Unit {
        return None;
    }
    let before = &body.blocks[ap.block].stmts[..ap.stmt_idx];
    let i = before
        .iter()
        .rposition(|inst| !matches!(inst.kind, Op::Flag(..)))?;
    let Op::Set(dst, value) = &before[i].kind else {
        return None;
    };
    if dst.base != ap.fut_local || !dst.path.is_empty() {
        return None;
    }
    match value {
        Rvalue::Builtin(Builtin::Async(AsyncOp::YieldNow), args) if args.is_empty() => Some(i),
        Rvalue::Call(name, args) if args.is_empty() => {
            let wrapper = program.functions.get(name)?;
            let [block] = wrapper.blocks.as_slice() else {
                return None;
            };
            let [init, drop, set, flag] = block.stmts.as_slice() else {
                return None;
            };
            (wrapper.args == 0 && wrapper.locals.len() == 1
                && matches!(init.kind, Op::Flag(0, false))
                && matches!(&drop.kind, Op::Destroy(p, Some(0)) if *p == Place::new(0))
                && matches!(&set.kind, Op::Set(p, Rvalue::Builtin(Builtin::Async(AsyncOp::YieldNow), a))
                    if *p == Place::new(0) && a.is_empty())
                && matches!(flag.kind, Op::Flag(0, true))
                && matches!(block.term, Term::Return(0))).then_some(i)
        }
        _ => None,
    }
}

/// The two-word Future ABI only applies to observable handles. A compiler
/// temporary with one definition and one await can instead be a pinned
/// subframe. Never rewrite a stored handle, even if its type is concrete.
#[derive(Default)]
struct FramePlan {
    yields: BTreeSet<(BlockId, usize)>,
    inline: BTreeMap<Local, String>,
    elided: BTreeSet<Local>,
    omitted_flags: BTreeSet<usize>,
    scratch: BTreeSet<Local>,
}

fn scalar(ty: &Ty) -> bool {
    matches!(
        ty,
        Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Char | Ty::Unit
    )
}

impl FramePlan {
    fn uses(body: &Body) -> Vec<usize> {
        let mut uses = vec![0; body.locals.len()];
        for block in &body.blocks {
            if let Term::Return(l) | Term::If(l, ..) = block.term {
                uses[l] += 1;
            }
            for inst in &block.stmts {
                match &inst.kind {
                    Op::Set(dst, value) => {
                        for l in dst.used().into_iter().chain(value.inputs()) {
                            uses[l] += 1;
                        }
                    }
                    Op::End(_) | Op::Flag(..) | Op::Destroy(..) => {}
                    Op::Bounds(dst, _) | Op::Reserve(dst) | Op::Release(dst) => {
                        uses[dst.base] += 1;
                    }
                }
            }
        }
        uses
    }

    fn build(program: &Program, body: &Body, machine: &async_lower::AsyncMachine) -> Self {
        let mut plan = Self::default();
        let uses = Self::uses(body);
        for ap in &machine.await_points {
            let l = ap.fut_local;
            let temporary = l >= body.args && body.locals[l].name.is_none() && uses[l] == 2;
            if let Some(i) = immediate_yield(program, body, ap) {
                plan.yields.extend([(ap.block, i), (ap.block, ap.stmt_idx)]);
                if temporary {
                    plan.elided.insert(l);
                }
                continue;
            }
            if !temporary {
                continue;
            }
            let before = &body.blocks[ap.block].stmts[..ap.stmt_idx];
            let Some(inst) = before
                .iter()
                .rev()
                .find(|i| !matches!(i.kind, Op::Flag(..)))
            else {
                continue;
            };
            if let Op::Set(dst, Rvalue::Call(name, _)) = &inst.kind
                && *dst == Place::new(l)
                && program
                    .world
                    .functions
                    .get(name)
                    .is_some_and(|sig| sig.async_)
                && let Some(child) = program.functions.get(name)
                && Self::simple_child(program, child)
            {
                plan.inline.insert(l, sanitize_async_symbol(name));
                plan.elided.insert(l);
            }
        }
        for (place, flag) in &machine.drop_flags {
            if plan.elided.contains(&place.base) {
                plan.omitted_flags.insert(*flag);
            }
        }
        // Unnamed scalar temporaries used only by value and never live
        // across suspension need no pinned address. Keep stack use bounded.
        for (l, decl) in body.locals.iter().enumerate().skip(body.args) {
            if plan.scratch.len() < 32
                && decl.name.is_none()
                && scalar(&decl.ty)
                && !machine.cross_await_locals.contains(&l)
            {
                plan.scratch.insert(l);
            }
        }
        for block in &body.blocks {
            for inst in &block.stmts {
                if let Op::Set(
                    _,
                    Rvalue::Borrow(_, p)
                    | Rvalue::Object(_, p, _)
                    | Rvalue::View(p)
                    | Rvalue::Slice(_, p, _),
                ) = &inst.kind
                {
                    plan.scratch.remove(&p.base);
                }
            }
        }
        for ap in &machine.await_points {
            // A projected destination is recomputed on every resume.
            if !ap.dst.path.is_empty() {
                for l in ap.dst.used() {
                    plan.scratch.remove(&l);
                }
            }
        }
        plan
    }

    /// No owned captures, no user drop glue, and no nested subframes. A
    /// yielding child still suspends and resumes through its real poll fn.
    fn simple_child(program: &Program, child: &Body) -> bool {
        if child.locals.len() > 16 || child.args > 2 {
            return false;
        }
        if child.locals.iter().all(|l| scalar(&l.ty)) {
            return true;
        }
        let analysis = async_lower::analyze(&program.world, child);
        let uses = Self::uses(child);
        let mut yields = BTreeSet::new();
        for ap in &analysis.await_points {
            if uses[ap.fut_local] != 2 || immediate_yield(program, child, ap).is_none() {
                return false;
            }
            yields.insert(ap.fut_local);
        }
        child.locals.iter().enumerate().all(|(l, decl)| {
            scalar(&decl.ty) || (l >= child.args && decl.name.is_none() && yields.contains(&l))
        })
    }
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
    /// - frame type `%__af_<key>` = `{ i32 state, { locals... }, [D x i1]? }`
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

        let plan = FramePlan::build(self.program, body, &machine);
        let locals_ty = format!(
            "{{ {} }}",
            body.locals
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    if let Some(key) = plan.inline.get(&i) {
                        format!("%__af_{key}")
                    } else if plan.elided.contains(&i) || plan.scratch.contains(&i) {
                        "{}".to_string()
                    } else {
                        self.ty(&l.ty)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut fields = vec!["i32".to_string(), locals_ty];
        let flags_field = if body.drop_flags > plan.omitted_flags.len() {
            let idx = fields.len();
            fields.push(format!("[{} x i1]", body.drop_flags));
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
        self.emit_async_drop(body, &frame_ty, &drop_sym, flags_field, &plan, &machine);
        self.emit_async_poll(
            body,
            &frame_ty,
            &poll_sym,
            flags_field,
            &plan,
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
                "getelementptr inbounds {frame_ty}, ptr {frame}, i32 0, i32 1, i32 {i}"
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
        plan: &FramePlan,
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
        // While suspended, no instruction can overwrite the moved future's
        // pinned local. The resume state identifies the one live child and
        // its ordinary local drop flag is already clear.
        self.line(format!("  switch i32 {state}, label %drop_locals ["));
        for ap in &machine.await_points {
            if !plan.yields.contains(&(ap.block, ap.stmt_idx))
                && !plan.elided.contains(&ap.fut_local)
            {
                self.line(format!(
                    "    i32 {}, label %drop_child_{}",
                    ap.id + 1,
                    ap.id
                ));
            }
        }
        self.line("  ]");
        for ap in &machine.await_points {
            if plan.yields.contains(&(ap.block, ap.stmt_idx)) || plan.elided.contains(&ap.fut_local)
            {
                continue;
            }
            self.line(format!("drop_child_{}:", ap.id));
            let slot = self.reg(format!(
                "getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 1, i32 {}",
                ap.fut_local
            ));
            self.emit_future_drop_at(&slot);
            self.line("  br label %drop_locals");
        }
        self.line("drop_locals:");
        if let Some(ff) = flags_field {
            let bases: BTreeSet<Local> = machine.drop_flags.keys().map(|p| p.base).collect();
            for base in bases {
                self.line(format!(
                    "  %l{base} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 1, i32 {base}"
                ));
            }
            for &flag in machine.drop_flags.values() {
                self.line(format!(
                    "  %flag{flag} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {ff}, i32 {flag}"
                ));
            }
            for (place, &flag) in machine.drop_flags.iter().rev() {
                if plan.omitted_flags.contains(&flag) {
                    continue;
                }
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
        plan: &FramePlan,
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
        if let Some(ff) = flags_field {
            for flag in 0..body.drop_flags {
                self.line(format!(
                    "  %flag{flag} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 {ff}, i32 {flag}"
                ));
            }
        }
        for i in 0..body.locals.len() {
            if plan.scratch.contains(&i) {
                self.line(format!("  %l{i} = alloca {}", self.ty(body.ty(i))));
                continue;
            }
            self.line(format!(
                "  %l{i} = getelementptr inbounds {frame_ty}, ptr %frame, i32 0, i32 1, i32 {i}"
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
                if plan.yields.contains(&(block_id, stmt_idx))
                    && !await_map.contains_key(&(block_id, stmt_idx))
                {
                    continue; // The sole consumer below performs the yield.
                }
                if let Some(ap) = await_map.get(&(block_id, stmt_idx)) {
                    // Clearing the moved future's drop flags here is idempotent with
                    // `cleanup::elaborate` and guarantees no double-drop if cancelled.
                    for (place, &flag) in &machine.drop_flags {
                        if place.base == ap.fut_local && !plan.omitted_flags.contains(&flag) {
                            self.line(format!("  store i1 false, ptr %flag{flag}"));
                        }
                    }
                    self.line(format!("  store i32 {}, ptr {state_ptr}", ap.id + 1));
                    if plan.yields.contains(&(ap.block, ap.stmt_idx)) {
                        self.declare(format!("{byte_result} @tep_rt_async_yield(ptr)"));
                        let status =
                            self.reg(format!("call {byte_result} @tep_rt_async_yield(ptr %cx)"));
                        let ready = self.reg(format!("icmp ne i8 {status}, 0"));
                        self.line(format!(
                            "  br i1 {ready}, label %poll_await_{}, label %await_pending_{}",
                            ap.id, ap.id
                        ));
                        self.line(format!("await_pending_{}:", ap.id));
                        self.line("  ret i8 0");
                        self.line(format!("poll_await_{}:", ap.id));
                        continue;
                    }
                    self.line(format!("  br label %poll_await_{}", ap.id));
                    self.line(format!("poll_await_{}:", ap.id));
                    let out_ptr = if ap.output == Ty::Unit || ap.output == Ty::Never {
                        "null".to_string()
                    } else {
                        self.address(body, &ap.dst)
                    };
                    let (c_state, c_poll, vtable) = if let Some(key) =
                        plan.inline.get(&ap.fut_local)
                    {
                        (
                            format!("%l{}", ap.fut_local),
                            format!("@tep.__poll_{key}"),
                            None,
                        )
                    } else {
                        let pair = self.reg(format!("load {{ ptr, ptr }}, ptr %l{}", ap.fut_local));
                        let state = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 0"));
                        let vt = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 1"));
                        let slot = self.reg(format!("getelementptr ptr, ptr {vt}, {word} 1"));
                        (state, self.reg(format!("load ptr, ptr {slot}")), Some(vt))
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
                    let Some(c_vtable) = vtable else {
                        continue; // A trivial subframe has no independent drop.
                    };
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
                    Op::Set(dst, Rvalue::Call(_, args)) if plan.inline.contains_key(&dst.base) => {
                        let key = &plan.inline[&dst.base];
                        let slot = dst.base;
                        // A loop can reuse the same pinned slot. Reset state
                        // and flags before copying each new set of arguments.
                        self.line(format!("  store %__af_{key} zeroinitializer, ptr %l{slot}"));
                        for (i, &arg) in args.iter().enumerate() {
                            let ty = self.ty(body.ty(arg));
                            let value = self.load(body, arg);
                            let dst = self.reg(format!(
                                "getelementptr inbounds %__af_{key}, ptr %l{slot}, i32 0, i32 1, i32 {i}"
                            ));
                            self.line(format!("  store {ty} {value}, ptr {dst}"));
                        }
                    }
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
                    Op::Flag(flag, _) if plan.omitted_flags.contains(flag) => {}
                    Op::Destroy(p, _) if plan.elided.contains(&p.base) => {}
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
