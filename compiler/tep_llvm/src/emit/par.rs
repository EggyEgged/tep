//! LLVM IR lowering for `std.par` (`Builtin::Par(ParOp::...)`) and fused
//! parallel iterator pipelines emitted by `tep_compiler::check::parallel`.
use super::*;

// Must match constants in `compiler/tep_compiler/src/check/parallel.rs`.
const PAR_SRC_ITER: u128 = 0;
const PAR_SRC_ITER_MUT: u128 = 1;
const PAR_SRC_INTO_VEC: u128 = 2;
const PAR_SRC_INTO_VEC_OWNED: u128 = 3;
const PAR_SRC_INTO_ARR: u128 = 4;
const PAR_SRC_INTO_ARR_OWNED: u128 = 5;
const PAR_SRC_CHUNKS_MUT: u128 = 6;

// PAR_TERM_FOR_EACH = 0
const PAR_TERM_SUM: u128 = 1;
const PAR_TERM_COUNT: u128 = 2;
const PAR_TERM_ANY: u128 = 3;
const PAR_TERM_ALL: u128 = 4;
const PAR_TERM_COLLECT: u128 = 5;
const PAR_TERM_FIND_ANY: u128 = 6;
const PAR_TERM_COMBINE: u128 = 7;

fn par_const_int(body: &Body, id: Local) -> Result<u128> {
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
    bail!("expected constant integer local %l{id} in parallel op")
}

fn par_const_fn(body: &Body, id: Local) -> Option<String> {
    for block in &body.blocks {
        for inst in &block.stmts {
            if let Op::Set(dst, Rvalue::Function(sym)) = &inst.kind
                && dst.base == id
                && dst.path.is_empty()
            {
                return Some(sym.clone());
            }
        }
    }
    None
}

impl Emitter<'_> {
    fn par_align_of(&self, t: &Ty) -> String {
        let word = self.word();
        let ty = self.ty(t);
        format!("ptrtoint (ptr getelementptr ({{ i8, {ty} }}, ptr null, i32 0, i32 1) to {word})")
    }

    fn par_env_ptr(&self, f_local: Local, f_ty: &Ty) -> String {
        match f_ty {
            Ty::Closure(env) if env.fields.is_empty() => "null".to_owned(),
            _ => format!("%l{f_local}"),
        }
    }

    fn par_return_ty(&self, f_ty: &Ty) -> Result<Ty> {
        match f_ty {
            Ty::Fn(_, out) => Ok((**out).clone()),
            Ty::Closure(env) => match &env.signature {
                Ty::Fn(_, out) => Ok((**out).clone()),
                other => bail!("invalid closure signature in par op: {other}"),
            },
            other => bail!("expected callable in par op, found {other}"),
        }
    }

    fn par_trampoline_count(&self, prefix: &str) -> usize {
        self.decls.iter().filter(|d| d.starts_with(prefix)).count()
    }

    fn par_emit_call(
        &mut self,
        f_ty: &Ty,
        env_ptr: &str,
        extra_args: &[String],
        ret_ty: &Ty,
        consume_env: bool,
    ) -> Result<(String, Vec<(usize, Ty)>)> {
        let ret_ll = self.ty(ret_ty);
        let mut drop_after = Vec::new();
        let val = match f_ty {
            Ty::Fn(..) => {
                let fn_ptr = self.reg(format!("load ptr, ptr {env_ptr}"));
                self.pointer_call(&fn_ptr, &extra_args.join(", "), ret_ty)
            }
            Ty::Closure(env) => {
                let mut call_args = Vec::with_capacity(env.fields.len() + extra_args.len());
                if !env.fields.is_empty() {
                    let env_ll = self.ty(&Ty::Tuple(env.fields.clone()));
                    for (i, (field_ty, mode)) in env.fields.iter().zip(&env.modes).enumerate() {
                        let field_ptr = self.reg(format!(
                            "getelementptr {env_ll}, ptr {env_ptr}, i32 0, i32 {i}"
                        ));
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
                call_args.extend(extra_args.iter().cloned());
                self.reg(format!(
                    "call {ret_ll} @tep.{}({})",
                    env.symbol,
                    call_args.join(", ")
                ))
            }
            other => bail!("expected callable in par trampoline, found {other}"),
        };
        Ok((val, drop_after))
    }

    fn par_drop_env_fields(&mut self, f_ty: &Ty, env_ptr: &str, drop_after: Vec<(usize, Ty)>) {
        if let Ty::Closure(env) = f_ty
            && !drop_after.is_empty()
        {
            let env_ll = self.ty(&Ty::Tuple(env.fields.clone()));
            for (i, field_ty) in drop_after.into_iter().rev() {
                let drop_fn = self.drop_name(&field_ty);
                let field_ptr = self.reg(format!(
                    "getelementptr {env_ll}, ptr {env_ptr}, i32 0, i32 {i}"
                ));
                self.line(format!("  call void {drop_fn}(ptr {field_ptr})"));
            }
        }
    }

    fn par_drop_local_if_needed(&mut self, f_local: Local, f_ty: &Ty) {
        if self.program.world.needs_drop(f_ty) {
            let drop_fn = self.drop_name(f_ty);
            self.line(format!("  call void {drop_fn}(ptr %l{f_local})"));
        }
    }

    fn par_emit_join_trampoline(
        &mut self,
        f_ty: &Ty,
        ret_ty: &Ty,
        consume_env: bool,
    ) -> Result<String> {
        let idx = self.par_trampoline_count("define internal void @tep.__par_join_trampoline.");
        let sym = format!("@tep.__par_join_trampoline.{idx}");

        let saved_code = std::mem::take(&mut self.code);
        let saved_scratch = std::mem::take(&mut self.scratch);
        let saved_next = self.next;
        self.next = 0;

        self.line(format!(
            "define internal void {sym}(ptr %env, ptr %ret_out) {{"
        ));
        self.line("entry:");
        let stack = self.code.len();

        let ret_ll = self.ty(ret_ty);
        let res = self.par_emit_call(f_ty, "%env", &[], ret_ty, consume_env);
        let (call_val, drop_after) = match res {
            Ok(v) => v,
            Err(e) => {
                self.code = saved_code;
                self.scratch = saved_scratch;
                self.next = saved_next;
                return Err(e);
            }
        };

        if *ret_ty != Ty::Unit && *ret_ty != Ty::Never {
            let has_out = self.reg("icmp ne ptr %ret_out, null");
            self.line(format!(
                "  br i1 {has_out}, label %pj_store, label %pj_after"
            ));
            self.line("pj_store:");
            self.line(format!("  store {ret_ll} {call_val}, ptr %ret_out"));
            self.line("  br label %pj_after");
            self.line("pj_after:");
        }
        self.par_drop_env_fields(f_ty, "%env", drop_after);
        self.line("  ret void");
        self.line("}");

        self.code.insert_str(stack, &self.scratch);
        let def = std::mem::replace(&mut self.code, saved_code);
        self.scratch = saved_scratch;
        self.next = saved_next;
        self.decls.insert(def);
        Ok(sym)
    }

    fn par_emit_range_trampoline(&mut self, f_ty: &Ty) -> Result<String> {
        let word = self.word();
        let idx = self.par_trampoline_count("define internal void @tep.__par_range_trampoline.");
        let sym = format!("@tep.__par_range_trampoline.{idx}");

        let saved_code = std::mem::take(&mut self.code);
        let saved_scratch = std::mem::take(&mut self.scratch);
        let saved_next = self.next;
        self.next = 0;

        self.line(format!(
            "define internal void {sym}(ptr %env, {word} %start, {word} %end) {{"
        ));
        self.line("entry:");
        let stack = self.code.len();
        self.line("  br label %loop");
        self.line("loop:");
        let i = self.reg(format!("phi {word} [ %start, %entry ], [ %next, %body ]"));
        let cond = self.reg(format!("icmp ult {word} {i}, %end"));
        self.line(format!("  br i1 {cond}, label %body, label %exit"));
        self.line("body:");
        let args = vec![format!("{word} {i}")];
        if let Err(e) = self.par_emit_call(f_ty, "%env", &args, &Ty::Unit, false) {
            self.code = saved_code;
            self.scratch = saved_scratch;
            self.next = saved_next;
            return Err(e);
        }
        self.line(format!("  %next = add {word} {i}, 1"));
        self.line("  br label %loop");
        self.line("exit:");
        self.line("  ret void");
        self.line("}");

        self.code.insert_str(stack, &self.scratch);
        let def = std::mem::replace(&mut self.code, saved_code);
        self.scratch = saved_scratch;
        self.next = saved_next;
        self.decls.insert(def);
        Ok(sym)
    }

    fn par_emit_chunks_mut_trampoline(&mut self, f_ty: &Ty, elem_ty: &Ty) -> Result<String> {
        let word = self.word();
        let idx = self.par_trampoline_count("define internal void @tep.__par_cmut_trampoline.");
        let sym = format!("@tep.__par_cmut_trampoline.{idx}");

        let saved_code = std::mem::take(&mut self.code);
        let saved_scratch = std::mem::take(&mut self.scratch);
        let saved_next = self.next;
        self.next = 0;

        let env_ty = &format!("{{ ptr, {word}, {word}, ptr }}");
        let elem_ll = self.ty(elem_ty);
        self.line(format!(
            "define internal void {sym}(ptr %env, {word} %chunk_idx) {{"
        ));
        self.line("entry:");
        let stack = self.code.len();
        let data_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 0"));
        let data = self.reg(format!("load ptr, ptr {data_p}"));
        let len_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 1"));
        let len = self.reg(format!("load {word}, ptr {len_p}"));
        let csz_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 2"));
        let csz = self.reg(format!("load {word}, ptr {csz_p}"));
        let fenv_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 3"));
        let fenv = self.reg(format!("load ptr, ptr {fenv_p}"));
        let lo = self.reg(format!("mul {word} %chunk_idx, {csz}"));
        let rem = self.reg(format!("sub {word} {len}, {lo}"));
        let fits = self.reg(format!("icmp ult {word} {rem}, {csz}"));
        let clen = self.reg(format!("select i1 {fits}, {word} {rem}, {word} {csz}"));
        let ptr = self.reg(format!("getelementptr {elem_ll}, ptr {data}, {word} {lo}"));
        let slice0 = self.reg(format!(
            "insertvalue {{ ptr, {word} }} zeroinitializer, ptr {ptr}, 0"
        ));
        let slice = self.reg(format!(
            "insertvalue {{ ptr, {word} }} {slice0}, {word} {clen}, 1"
        ));
        let call_args = vec![format!("{{ ptr, {word} }} {slice}")];
        if let Err(e) = self.par_emit_call(f_ty, &fenv, &call_args, &Ty::Unit, false) {
            self.code = saved_code;
            self.scratch = saved_scratch;
            self.next = saved_next;
            return Err(e);
        }
        self.line("  ret void");
        self.line("}");

        self.code.insert_str(stack, &self.scratch);
        let def = std::mem::replace(&mut self.code, saved_code);
        self.scratch = saved_scratch;
        self.next = saved_next;
        self.decls.insert(def);
        Ok(sym)
    }

    fn par_emit_less_trampoline(&mut self, f_ty: &Ty) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let idx = self.par_trampoline_count(&format!(
            "define internal {int_result} @tep.__par_less_trampoline."
        ));
        let sym = format!("@tep.__par_less_trampoline.{idx}");

        let saved_code = std::mem::take(&mut self.code);
        let saved_scratch = std::mem::take(&mut self.scratch);
        let saved_next = self.next;
        self.next = 0;

        self.line(format!(
            "define internal {int_result} {sym}(ptr %a, ptr %b, ptr %env) {{"
        ));
        self.line("entry:");
        let stack = self.code.len();
        let args = vec!["ptr %a".to_owned(), "ptr %b".to_owned()];
        let (cmp, _) = match self.par_emit_call(f_ty, "%env", &args, &Ty::Bool, false) {
            Ok(v) => v,
            Err(e) => {
                self.code = saved_code;
                self.scratch = saved_scratch;
                self.next = saved_next;
                return Err(e);
            }
        };
        let ret = self.reg(format!("zext i1 {cmp} to i32"));
        self.line(format!("  ret i32 {ret}"));
        self.line("}");

        self.code.insert_str(stack, &self.scratch);
        let def = std::mem::replace(&mut self.code, saved_code);
        self.scratch = saved_scratch;
        self.next = saved_next;
        self.decls.insert(def);
        Ok(sym)
    }

    fn par_emit_ord_trampoline(&mut self, less_sym: &str) -> String {
        let int_result = self.runtime_result("i32");
        let idx = self.par_trampoline_count(&format!(
            "define internal {int_result} @tep.__par_ord_trampoline."
        ));
        let sym = format!("@tep.__par_ord_trampoline.{idx}");
        let def = format!(
            "define internal {int_result} {sym}(ptr %a, ptr %b, ptr %env) {{\nentry:\n  %r = call i1 @tep.{less_sym}(ptr %a, ptr %b)\n  %z = zext i1 %r to i32\n  ret i32 %z\n}}\n"
        );
        self.decls.insert(def);
        sym
    }

    fn par_emit_prim_less_trampoline(&mut self, elem_ty: &Ty) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let idx = self.par_trampoline_count(&format!(
            "define internal {int_result} @tep.__par_prim_trampoline."
        ));
        let sym = format!("@tep.__par_prim_trampoline.{idx}");
        let elem_ll = self.ty(elem_ty);
        let cmp_op = match elem_ty {
            Ty::Int(n) if n.signed => "icmp slt",
            Ty::Int(_) | Ty::Char => "icmp ult",
            Ty::Float(_) => "fcmp olt",
            other => bail!("parallel sort primitive comparator unsupported for {other}"),
        };
        let def = format!(
            "define internal {int_result} {sym}(ptr %a, ptr %b, ptr %env) {{\nentry:\n  %va = load {elem_ll}, ptr %a\n  %vb = load {elem_ll}, ptr %b\n  %c = {cmp_op} {elem_ll} %va, %vb\n  %z = zext i1 %c to i32\n  ret i32 %z\n}}\n"
        );
        self.decls.insert(def);
        Ok(sym)
    }

    #[allow(clippy::too_many_arguments)]
    fn par_emit_chunk_trampoline(
        &mut self,
        chunk_sym: &str,
        elem_ty: &Ty,
        acc_ty: &Ty,
        is_owned_into: bool,
        term_kind: u128,
        has_cancel: bool,
        span: Span,
    ) -> String {
        let word = self.word();
        let idx = self.par_trampoline_count("define internal void @tep.__par_chunk_trampoline.");
        let sym = format!("@tep.__par_chunk_trampoline.{idx}");

        let saved_code = std::mem::take(&mut self.code);
        let saved_scratch = std::mem::take(&mut self.scratch);
        let saved_next = self.next;
        self.next = 0;

        // Env layout: { data_ptr, total_len, ctx_ptr, chunk_size, acc_arr_ptr, cancel_ptr }
        let env_ty = &format!("{{ ptr, {word}, ptr, {word}, ptr, ptr }}");
        let elem_ll = self.ty(elem_ty);
        let acc_ll = self.ty(acc_ty);
        let has_acc = *acc_ty != Ty::Unit && *acc_ty != Ty::Never;

        self.line(format!(
            "define internal void {sym}(ptr %env, {word} %chunk_idx) {{"
        ));
        self.line("entry:");
        let stack = self.code.len();

        let data_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 0"));
        let data = self.reg(format!("load ptr, ptr {data_p}"));
        let len_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 1"));
        let total_len = self.reg(format!("load {word}, ptr {len_p}"));
        let ctx_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 2"));
        let ctx_ptr = self.reg(format!("load ptr, ptr {ctx_p}"));
        let csz_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 3"));
        let chunk_size = self.reg(format!("load {word}, ptr {csz_p}"));
        let acc_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 4"));
        let acc_arr = self.reg(format!("load ptr, ptr {acc_p}"));
        let cancel_p = self.reg(format!("getelementptr {env_ty}, ptr %env, i32 0, i32 5"));
        let cancel_ptr = self.reg(format!("load ptr, ptr {cancel_p}"));

        let lo = self.reg(format!("mul {word} %chunk_idx, {chunk_size}"));
        let rem = self.reg(format!("sub {word} {total_len}, {lo}"));
        let fits = self.reg(format!("icmp ult {word} {rem}, {chunk_size}"));
        let clen = self.reg(format!(
            "select i1 {fits}, {word} {rem}, {word} {chunk_size}"
        ));
        let elem_ptr = self.reg(format!("getelementptr {elem_ll}, ptr {data}, {word} {lo}"));

        if has_cancel {
            let flag = self.reg(format!(
                "load atomic i32, ptr {cancel_ptr} monotonic, align 4"
            ));
            let cancelled = self.reg(format!("icmp ne i32 {flag}, 0"));
            self.line(format!(
                "  br i1 {cancelled}, label %pc_cancel, label %pc_run"
            ));
            self.line("pc_cancel:");
            if is_owned_into && self.program.world.needs_drop(elem_ty) {
                self.drop_sequence(elem_ty, &elem_ptr, &clen);
            }
            if has_acc {
                let slot = self.reg(format!(
                    "getelementptr {acc_ll}, ptr {acc_arr}, {word} %chunk_idx"
                ));
                let empty_val = match term_kind {
                    PAR_TERM_ALL => "true",
                    PAR_TERM_ANY => "false",
                    _ => "zeroinitializer",
                };
                self.line(format!("  store {acc_ll} {empty_val}, ptr {slot}"));
            }
            self.line("  ret void");
            self.line("pc_run:");
        }

        let acc_val = if is_owned_into {
            let vec_ty = Ty::vector(elem_ty.clone());
            let vec_ll = self.ty(&vec_ty);
            let vec_slot = self.buffer(&vec_ty, &clen, span);
            let elem_stride = self.stride(elem_ty);
            self.append(&vec_slot, &elem_ptr, &clen, &elem_stride, span);
            let chunk_vec = self.reg(format!("load {vec_ll}, ptr {vec_slot}"));
            self.reg(format!(
                "call {acc_ll} @tep.{chunk_sym}({vec_ll} {chunk_vec}, {word} {lo}, ptr {ctx_ptr})"
            ))
        } else {
            let s0 = self.reg(format!(
                "insertvalue {{ ptr, {word} }} zeroinitializer, ptr {elem_ptr}, 0"
            ));
            let slice = self.reg(format!(
                "insertvalue {{ ptr, {word} }} {s0}, {word} {clen}, 1"
            ));
            self.reg(format!(
                "call {acc_ll} @tep.{chunk_sym}({{ ptr, {word} }} {slice}, {word} {lo}, ptr {ctx_ptr})"
            ))
        };

        if has_acc {
            let slot = self.reg(format!(
                "getelementptr {acc_ll}, ptr {acc_arr}, {word} %chunk_idx"
            ));
            self.line(format!("  store {acc_ll} {acc_val}, ptr {slot}"));
        }

        if has_cancel {
            let trigger = match term_kind {
                PAR_TERM_ANY => acc_val,
                PAR_TERM_ALL => self.reg(format!("xor i1 {acc_val}, true")),
                PAR_TERM_FIND_ANY => {
                    let tag = self.reg(format!("extractvalue {acc_ll} {acc_val}, 0"));
                    self.reg(format!("icmp eq i8 {tag}, 1"))
                }
                _ => "false".to_owned(),
            };
            self.line(format!(
                "  br i1 {trigger}, label %pc_set_cancel, label %pc_done"
            ));
            self.line("pc_set_cancel:");
            self.line(format!(
                "  store atomic i32 1, ptr {cancel_ptr} monotonic, align 4"
            ));
            self.line("  br label %pc_done");
            self.line("pc_done:");
        }

        self.line("  ret void");
        self.line("}");

        self.code.insert_str(stack, &self.scratch);
        let def = std::mem::replace(&mut self.code, saved_code);
        self.scratch = saved_scratch;
        self.next = saved_next;
        self.decls.insert(def);
        sym
    }

    fn par_is_pool_ref(&self, ty: &Ty) -> bool {
        matches!(
            ty,
            Ty::Ref(_, inner)
                if matches!(
                    inner.as_ref(),
                    Ty::Adt(name, _)
                        if tep_compiler::concurrency::builtin_concurrency_adt(
                            &self.program.world,
                            name,
                        ) == Some("ParPool")
                )
        )
    }

    fn par_source_ptr_len(
        &mut self,
        body: &Body,
        src_local: Local,
        src_kind: u128,
    ) -> (String, String, Ty) {
        let src_ty = body.ty(src_local).clone();
        match src_kind {
            PAR_SRC_ITER | PAR_SRC_ITER_MUT | PAR_SRC_CHUNKS_MUT => {
                let Ty::Ref(_, inner) = &src_ty else {
                    unreachable!("expected slice ref")
                };
                let Ty::Slice(elem) = inner.as_ref() else {
                    unreachable!("expected slice")
                };
                let view = self.load(body, src_local);
                let (ptr, len) = self.view(&view);
                (ptr, len, (**elem).clone())
            }
            PAR_SRC_INTO_VEC | PAR_SRC_INTO_VEC_OWNED => {
                let elem = src_ty.sequence_item().unwrap().clone();
                let vec_val = self.load(body, src_local);
                let vec_ll = self.ty(&src_ty);
                let ptr = self.reg(format!("extractvalue {vec_ll} {vec_val}, 0"));
                let len = self.reg(format!("extractvalue {vec_ll} {vec_val}, 1"));
                (ptr, len, elem)
            }
            PAR_SRC_INTO_ARR | PAR_SRC_INTO_ARR_OWNED => {
                let Ty::Array(elem, n) = &src_ty else {
                    unreachable!("expected array")
                };
                (format!("%l{src_local}"), n.to_string(), (**elem).clone())
            }
            _ => unreachable!("invalid par src_kind {src_kind}"),
        }
    }

    fn par_pipeline_builtin(
        &mut self,
        body: &Body,
        out: &Ty,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        let word = self.word();
        let src_local = args[0];
        let chunk_sz_local = args[1];
        let ctx_local = args[2];
        let chunk_fn_local = args[3];
        let combine_fn_local = args[4];
        let mode_val = par_const_int(body, args[5])?;
        let src_kind = mode_val & 0x7;
        let term_kind = (mode_val >> 3) & 0xF;
        let is_owned_into = matches!(src_kind, PAR_SRC_INTO_VEC_OWNED | PAR_SRC_INTO_ARR_OWNED);
        let is_vec_into = matches!(src_kind, PAR_SRC_INTO_VEC | PAR_SRC_INTO_VEC_OWNED);
        let has_cancel = matches!(term_kind, PAR_TERM_ANY | PAR_TERM_ALL | PAR_TERM_FIND_ANY);
        let has_acc = *out != Ty::Unit && *out != Ty::Never;

        let chunk_sym = par_const_fn(body, chunk_fn_local)
            .ok_or_else(|| anyhow::anyhow!("expected constant chunk function symbol"))?;
        let combine_sym = if matches!(term_kind, PAR_TERM_FIND_ANY | PAR_TERM_COMBINE) {
            Some(
                par_const_fn(body, combine_fn_local)
                    .ok_or_else(|| anyhow::anyhow!("expected constant combine function symbol"))?,
            )
        } else {
            None
        };

        let (data_ptr, total_len, elem_ty) = self.par_source_ptr_len(body, src_local, src_kind);
        let ctx_ty = body.ty(ctx_local).clone();
        let acc_ll = self.ty(out);
        let id = self.id();

        let (chunk_size, num_chunks) = if src_kind == PAR_SRC_CHUNKS_MUT {
            let csz = self.load(body, chunk_sz_local);
            let bad = self.reg(format!("icmp eq {word} {csz}, 0"));
            self.guard(&bad, span, "chunk size must be greater than zero");
            let is_empty = self.reg(format!("icmp eq {word} {total_len}, 0"));
            self.line(format!(
                "  br i1 {is_empty}, label %par_nc_zero{id}, label %par_nc_pos{id}"
            ));
            self.line(format!("par_nc_zero{id}:"));
            self.line(format!("  br label %par_nc_done{id}"));
            self.line(format!("par_nc_pos{id}:"));
            let m1 = self.reg(format!("sub {word} {total_len}, 1"));
            let q = self.reg(format!("udiv {word} {m1}, {csz}"));
            let nc_pos = self.reg(format!("add {word} {q}, 1"));
            self.line(format!("  br label %par_nc_done{id}"));
            self.line(format!("par_nc_done{id}:"));
            let nc = self.reg(format!(
                "phi {word} [ 0, %par_nc_zero{id} ], [ {nc_pos}, %par_nc_pos{id} ]"
            ));
            (csz, nc)
        } else {
            self.declare(format!("{word} @tep_rt_par_chunk_count(ptr, {word})"));
            let nc = self.reg(format!(
                "call {word} @tep_rt_par_chunk_count(ptr null, {word} {total_len})"
            ));
            let is_empty = self.reg(format!("icmp eq {word} {nc}, 0"));
            self.line(format!(
                "  br i1 {is_empty}, label %par_cs_zero{id}, label %par_cs_pos{id}"
            ));
            self.line(format!("par_cs_zero{id}:"));
            self.line(format!("  br label %par_cs_done{id}"));
            self.line(format!("par_cs_pos{id}:"));
            let m1 = self.reg(format!("sub {word} {total_len}, 1"));
            let q = self.reg(format!("udiv {word} {m1}, {nc}"));
            let csz_pos = self.reg(format!("add {word} {q}, 1"));
            // Rounding up the grain can put the last requested chunk
            // beyond the input (17 elements, 16 slots, grain 2). Keep
            // existing valid boundaries, including an empty terminal slice.
            let last = self.reg(format!("udiv {word} {total_len}, {csz_pos}"));
            let trim = self.reg(format!("icmp ult {word} {last}, {nc}"));
            let max_count = self.reg(format!("add {word} {last}, 1"));
            let count = self.reg(format!("select i1 {trim}, {word} {max_count}, {word} {nc}"));
            self.line(format!("  br label %par_cs_done{id}"));
            self.line(format!("par_cs_done{id}:"));
            let csz = self.reg(format!(
                "phi {word} [ 1, %par_cs_zero{id} ], [ {csz_pos}, %par_cs_pos{id} ]"
            ));
            let valid = self.reg(format!(
                "phi {word} [ 0, %par_cs_zero{id} ], [ {count}, %par_cs_pos{id} ]"
            ));
            (csz, valid)
        };

        let res_slot = if has_acc {
            let slot = self.scratch(&acc_ll);
            let init_val = match term_kind {
                PAR_TERM_ALL => "true",
                PAR_TERM_ANY => "false",
                _ => "zeroinitializer",
            };
            self.line(format!("  store {acc_ll} {init_val}, ptr {slot}"));
            Some(slot)
        } else {
            None
        };

        let empty = self.reg(format!("icmp eq {word} {num_chunks}, 0"));
        self.line(format!(
            "  br i1 {empty}, label %par_empty{id}, label %par_exec{id}"
        ));

        self.line(format!("par_empty{id}:"));
        if term_kind == PAR_TERM_COLLECT
            && let Some(slot) = &res_slot
        {
            let empty_vec_slot = self.buffer(out, "0", span);
            let empty_vec = self.reg(format!("load {acc_ll}, ptr {empty_vec_slot}"));
            self.line(format!("  store {acc_ll} {empty_vec}, ptr {slot}"));
        }
        self.line(format!("  br label %par_cleanup{id}"));

        self.line(format!("par_exec{id}:"));
        let acc_arr = if has_acc {
            let acc_stride = self.stride(out);
            let acc_align = self.par_align_of(out);
            self.declare(format!("ptr @tep_rt_par_alloc({word}, {word}, {word})"));
            let ptr = self.reg(format!(
                "call ptr @tep_rt_par_alloc({word} {num_chunks}, {word} {acc_stride}, {word} {acc_align})"
            ));
            let oom = self.reg(format!("icmp eq ptr {ptr}, null"));
            self.guard(&oom, span, "allocation failed");
            ptr
        } else {
            "null".to_owned()
        };

        let cancel_ptr = if has_cancel {
            let slot = self.scratch("i32");
            self.line(format!("  store i32 0, ptr {slot}"));
            slot
        } else {
            "null".to_owned()
        };

        let env_ty = &format!("{{ ptr, {word}, ptr, {word}, ptr, ptr }}");
        let env_slot = self.scratch(env_ty);
        let e0 = self.reg(format!(
            "insertvalue {env_ty} zeroinitializer, ptr {data_ptr}, 0"
        ));
        let e1 = self.reg(format!("insertvalue {env_ty} {e0}, {word} {total_len}, 1"));
        let e2 = self.reg(format!("insertvalue {env_ty} {e1}, ptr %l{ctx_local}, 2"));
        let e3 = self.reg(format!("insertvalue {env_ty} {e2}, {word} {chunk_size}, 3"));
        let e4 = self.reg(format!("insertvalue {env_ty} {e3}, ptr {acc_arr}, 4"));
        let e5 = self.reg(format!("insertvalue {env_ty} {e4}, ptr {cancel_ptr}, 5"));
        self.line(format!("  store {env_ty} {e5}, ptr {env_slot}"));

        let trampoline = self.par_emit_chunk_trampoline(
            &chunk_sym,
            &elem_ty,
            out,
            is_owned_into,
            term_kind,
            has_cancel,
            span,
        );
        self.declare(format!(
            "void @tep_rt_par_for_chunks(ptr, {word}, ptr, ptr)"
        ));
        self.line(format!(
            "  call void @tep_rt_par_for_chunks(ptr null, {word} {num_chunks}, ptr {env_slot}, ptr {trampoline})"
        ));

        // Combine chunk results sequentially in deterministic chunk index order.
        if let Some(slot) = &res_slot {
            match term_kind {
                PAR_TERM_COUNT | PAR_TERM_SUM | PAR_TERM_ANY | PAR_TERM_ALL => {
                    let loop_pre = format!("par_red_pre{id}");
                    let loop_hdr = format!("par_red_hdr{id}");
                    let loop_body = format!("par_red_body{id}");
                    let loop_done = format!("par_red_done{id}");
                    self.line(format!("  br label %{loop_pre}"));
                    self.line(format!("{loop_pre}:"));
                    self.line(format!("  br label %{loop_hdr}"));
                    self.line(format!("{loop_hdr}:"));
                    let ci = self.reg(format!(
                        "phi {word} [ 0, %{loop_pre} ], [ %ci_next{id}, %{loop_body} ]"
                    ));
                    let more = self.reg(format!("icmp ult {word} {ci}, {num_chunks}"));
                    self.line(format!(
                        "  br i1 {more}, label %{loop_body}, label %{loop_done}"
                    ));
                    self.line(format!("{loop_body}:"));
                    let cur = self.reg(format!("load {acc_ll}, ptr {slot}"));
                    let elem_p = self.reg(format!(
                        "getelementptr {acc_ll}, ptr {acc_arr}, {word} {ci}"
                    ));
                    let next_v = self.reg(format!("load {acc_ll}, ptr {elem_p}"));
                    let combined = match term_kind {
                        PAR_TERM_COUNT => self.reg(format!("add {acc_ll} {cur}, {next_v}")),
                        PAR_TERM_SUM if matches!(out, Ty::Float(_)) => {
                            self.reg(format!("fadd {acc_ll} {cur}, {next_v}"))
                        }
                        PAR_TERM_SUM => self.reg(format!("add {acc_ll} {cur}, {next_v}")),
                        PAR_TERM_ANY => self.reg(format!("or i1 {cur}, {next_v}")),
                        PAR_TERM_ALL => self.reg(format!("and i1 {cur}, {next_v}")),
                        _ => unreachable!(),
                    };
                    self.line(format!("  store {acc_ll} {combined}, ptr {slot}"));
                    self.line(format!("  %ci_next{id} = add {word} {ci}, 1"));
                    self.line(format!("  br label %{loop_hdr}"));
                    self.line(format!("{loop_done}:"));
                }
                PAR_TERM_COLLECT => {
                    let elem_u = out.sequence_item().unwrap().clone();
                    let u_stride = self.stride(&elem_u);
                    let out_buf = self.buffer(out, "0", span);
                    let ci_slot = self.scratch(word);
                    let loop_pre = format!("par_col_pre{id}");
                    let loop_hdr = format!("par_col_hdr{id}");
                    let loop_body = format!("par_col_body{id}");
                    let loop_done = format!("par_col_done{id}");
                    self.line(format!("  br label %{loop_pre}"));
                    self.line(format!("{loop_pre}:"));
                    self.line(format!("  store {word} 0, ptr {ci_slot}"));
                    self.line(format!("  br label %{loop_hdr}"));
                    self.line(format!("{loop_hdr}:"));
                    let ci = self.reg(format!("load {word}, ptr {ci_slot}"));
                    let more = self.reg(format!("icmp ult {word} {ci}, {num_chunks}"));
                    self.line(format!(
                        "  br i1 {more}, label %{loop_body}, label %{loop_done}"
                    ));
                    self.line(format!("{loop_body}:"));
                    let cp = self.reg(format!(
                        "getelementptr {acc_ll}, ptr {acc_arr}, {word} {ci}"
                    ));
                    let cvec = self.reg(format!("load {acc_ll}, ptr {cp}"));
                    let cdata = self.reg(format!("extractvalue {acc_ll} {cvec}, 0"));
                    let clen = self.reg(format!("extractvalue {acc_ll} {cvec}, 1"));
                    self.append(&out_buf, &cdata, &clen, &u_stride, span);
                    self.declare("void @tep_rt_free(ptr)");
                    self.line(format!("  call void @tep_rt_free(ptr {cdata})"));
                    self.line(format!("  %ci_next{id} = add {word} {ci}, 1"));
                    self.line(format!("  store {word} %ci_next{id}, ptr {ci_slot}"));
                    self.line(format!("  br label %{loop_hdr}"));
                    self.line(format!("{loop_done}:"));
                    let final_vec = self.reg(format!("load {acc_ll}, ptr {out_buf}"));
                    self.line(format!("  store {acc_ll} {final_vec}, ptr {slot}"));
                }
                PAR_TERM_FIND_ANY | PAR_TERM_COMBINE => {
                    let comb_sym = combine_sym.unwrap();
                    let s0 = self.reg(format!(
                        "insertvalue {{ ptr, {word} }} zeroinitializer, ptr {data_ptr}, 0"
                    ));
                    let full_slice = self.reg(format!(
                        "insertvalue {{ ptr, {word} }} {s0}, {word} {total_len}, 1"
                    ));
                    let first = self.reg(format!("load {acc_ll}, ptr {acc_arr}"));
                    self.line(format!("  store {acc_ll} {first}, ptr {slot}"));
                    let loop_pre = format!("par_cmb_pre{id}");
                    let loop_hdr = format!("par_cmb_hdr{id}");
                    let loop_body = format!("par_cmb_body{id}");
                    let loop_done = format!("par_cmb_done{id}");
                    self.line(format!("  br label %{loop_pre}"));
                    self.line(format!("{loop_pre}:"));
                    self.line(format!("  br label %{loop_hdr}"));
                    self.line(format!("{loop_hdr}:"));
                    let ci = self.reg(format!(
                        "phi {word} [ 1, %{loop_pre} ], [ %ci_next{id}, %{loop_body} ]"
                    ));
                    let more = self.reg(format!("icmp ult {word} {ci}, {num_chunks}"));
                    self.line(format!(
                        "  br i1 {more}, label %{loop_body}, label %{loop_done}"
                    ));
                    self.line(format!("{loop_body}:"));
                    let cur = self.reg(format!("load {acc_ll}, ptr {slot}"));
                    let np = self.reg(format!(
                        "getelementptr {acc_ll}, ptr {acc_arr}, {word} {ci}"
                    ));
                    let next_v = self.reg(format!("load {acc_ll}, ptr {np}"));
                    let merged = self.reg(format!(
                        "call {acc_ll} @tep.{comb_sym}({{ ptr, {word} }} {full_slice}, ptr %l{ctx_local}, {acc_ll} {cur}, {acc_ll} {next_v})"
                    ));
                    self.line(format!("  store {acc_ll} {merged}, ptr {slot}"));
                    self.line(format!("  %ci_next{id} = add {word} {ci}, 1"));
                    self.line(format!("  br label %{loop_hdr}"));
                    self.line(format!("{loop_done}:"));
                }
                _ => {}
            }
            self.declare("void @tep_rt_par_free(ptr)");
            self.line(format!("  call void @tep_rt_par_free(ptr {acc_arr})"));
        }

        self.line(format!("  br label %par_cleanup{id}"));
        self.line(format!("par_cleanup{id}:"));
        self.par_drop_local_if_needed(ctx_local, &ctx_ty);
        if is_vec_into {
            self.declare("void @tep_rt_free(ptr)");
            self.line(format!("  call void @tep_rt_free(ptr {data_ptr})"));
        }

        if let Some(slot) = res_slot {
            Ok(self.reg(format!("load {acc_ll}, ptr {slot}")))
        } else {
            Ok("zeroinitializer".into())
        }
    }

    pub(super) fn par_builtin(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &ParOp,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let word = self.word();
        match op {
            ParOp::PoolNew => {
                let threads = self.load(body, args[0]);
                let raw_slot = self.scratch("ptr");
                self.line(format!("  store ptr null, ptr {raw_slot}"));
                self.declare(format!("{int_result} @tep_rt_par_pool_new({word}, ptr)"));
                let rc = self.reg(format!(
                    "call {int_result} @tep_rt_par_pool_new({word} {threads}, ptr {raw_slot})"
                ));
                let res_ll = self.ty(out);
                let id = self.id();
                let ok = self.reg(format!("icmp eq i32 {rc}, 0"));
                self.line(format!("  br i1 {ok}, label %pp_ok{id}, label %pp_err{id}"));
                self.line(format!("pp_ok{id}:"));
                let raw = self.reg(format!("load ptr, ptr {raw_slot}"));
                let ok0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 0, 0"));
                let ok1 = self.reg(format!("insertvalue {res_ll} {ok0}, ptr {raw}, 1, 0"));
                self.line(format!("  br label %pp_done{id}"));
                self.line(format!("pp_err{id}:"));
                let err0 = self.reg(format!("insertvalue {res_ll} zeroinitializer, i8 1, 0"));
                let err1 = self.reg(format!("insertvalue {res_ll} {err0}, i32 {rc}, 2, 0, 0"));
                self.line(format!("  br label %pp_done{id}"));
                self.line(format!("pp_done{id}:"));
                Ok(self.reg(format!(
                    "phi {res_ll} [ {ok1}, %pp_ok{id} ], [ {err1}, %pp_err{id} ]"
                )))
            }
            ParOp::PoolThreads => {
                let recv_ptr = self.load(body, args[0]);
                let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                self.declare(format!("{word} @tep_rt_par_pool_threads(ptr)"));
                Ok(self.reg(format!(
                    "call {word} @tep_rt_par_pool_threads(ptr {pool_ptr})"
                )))
            }
            ParOp::PoolShutdown => {
                let pool_ptr = self.load(body, args[0]);
                self.declare("void @tep_rt_par_pool_drop(ptr)");
                self.line(format!("  call void @tep_rt_par_pool_drop(ptr {pool_ptr})"));
                Ok("zeroinitializer".into())
            }
            ParOp::Join2 => {
                // Disambiguate:
                //   [&ParPool, f]    -> pool.install(&self, f)
                //   [f, g]           -> par.join(f, g)
                //   [&ParPool, f, g] -> pool.join(&self, f, g)
                if args.len() == 2 && self.par_is_pool_ref(body.ty(args[0])) {
                    let recv_ptr = self.load(body, args[0]);
                    let pool_ptr = self.reg(format!("load ptr, ptr {recv_ptr}"));
                    let f_local = args[1];
                    let f_ty = body.ty(f_local).clone();
                    let ret_ty = self.par_return_ty(&f_ty)?;
                    let tramp = self.par_emit_join_trampoline(&f_ty, &ret_ty, true)?;
                    let env_ptr = self.par_env_ptr(f_local, &f_ty);
                    let is_unit = ret_ty == Ty::Unit || ret_ty == Ty::Never;
                    let out_ptr = if is_unit {
                        "null".to_owned()
                    } else {
                        let ll = self.ty(&ret_ty);
                        let slot = self.scratch(&ll);
                        self.line(format!("  store {ll} zeroinitializer, ptr {slot}"));
                        slot
                    };
                    self.declare("void @tep_rt_par_install(ptr, ptr, ptr, ptr)");
                    self.line(format!(
                        "  call void @tep_rt_par_install(ptr {pool_ptr}, ptr {env_ptr}, ptr {tramp}, ptr {out_ptr})"
                    ));
                    if is_unit {
                        return Ok("zeroinitializer".into());
                    }
                    let ll = self.ty(&ret_ty);
                    return Ok(self.reg(format!("load {ll}, ptr {out_ptr}")));
                }

                let (pool_ptr, f_local, g_local) = if args.len() == 3 {
                    let recv_ptr = self.load(body, args[0]);
                    (
                        self.reg(format!("load ptr, ptr {recv_ptr}")),
                        args[1],
                        args[2],
                    )
                } else {
                    ("null".to_owned(), args[0], args[1])
                };

                let f_ty = body.ty(f_local).clone();
                let g_ty = body.ty(g_local).clone();
                let a_ty = self.par_return_ty(&f_ty)?;
                let b_ty = self.par_return_ty(&g_ty)?;
                let tramp_a = self.par_emit_join_trampoline(&f_ty, &a_ty, true)?;
                let tramp_b = self.par_emit_join_trampoline(&g_ty, &b_ty, true)?;
                let env_a = self.par_env_ptr(f_local, &f_ty);
                let env_b = self.par_env_ptr(g_local, &g_ty);
                let a_unit = a_ty == Ty::Unit || a_ty == Ty::Never;
                let b_unit = b_ty == Ty::Unit || b_ty == Ty::Never;
                let out_a = if a_unit {
                    "null".to_owned()
                } else {
                    let ll = self.ty(&a_ty);
                    let slot = self.scratch(&ll);
                    self.line(format!("  store {ll} zeroinitializer, ptr {slot}"));
                    slot
                };
                let out_b = if b_unit {
                    "null".to_owned()
                } else {
                    let ll = self.ty(&b_ty);
                    let slot = self.scratch(&ll);
                    self.line(format!("  store {ll} zeroinitializer, ptr {slot}"));
                    slot
                };
                self.declare("void @tep_rt_par_join(ptr, ptr, ptr, ptr, ptr, ptr, ptr)");
                self.line(format!(
                    "  call void @tep_rt_par_join(ptr {pool_ptr}, ptr {env_a}, ptr {tramp_a}, ptr {out_a}, ptr {env_b}, ptr {tramp_b}, ptr {out_b})"
                ));
                let a_ll = self.ty(&a_ty);
                let b_ll = self.ty(&b_ty);
                let val_a = if a_unit {
                    "zeroinitializer".to_owned()
                } else {
                    self.reg(format!("load {a_ll}, ptr {out_a}"))
                };
                let val_b = if b_unit {
                    "zeroinitializer".to_owned()
                } else {
                    self.reg(format!("load {b_ll}, ptr {out_b}"))
                };
                let tup_ll = self.ty(out);
                let p0 = self.reg(format!(
                    "insertvalue {tup_ll} zeroinitializer, {a_ll} {val_a}, 0"
                ));
                Ok(self.reg(format!("insertvalue {tup_ll} {p0}, {b_ll} {val_b}, 1")))
            }
            ParOp::ForRange => {
                if args.len() == 6 {
                    return self.par_pipeline_builtin(body, out, args, span);
                }
                let start = self.load(body, args[0]);
                let end = self.load(body, args[1]);
                let f_local = args[2];
                let f_ty = body.ty(f_local).clone();
                let tramp = self.par_emit_range_trampoline(&f_ty)?;
                let env_ptr = self.par_env_ptr(f_local, &f_ty);
                self.declare(format!(
                    "void @tep_rt_par_for_range(ptr, {word}, {word}, {word}, ptr, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_par_for_range(ptr null, {word} {start}, {word} {end}, {word} 0, ptr {env_ptr}, ptr {tramp})"
                ));
                self.par_drop_local_if_needed(f_local, &f_ty);
                Ok("zeroinitializer".into())
            }
            ParOp::ChunksMut => {
                let items_local = args[0];
                let csz = self.load(body, args[1]);
                let f_local = args[2];
                let bad = self.reg(format!("icmp eq {word} {csz}, 0"));
                self.guard(&bad, span, "chunk size must be greater than zero");

                let Ty::Ref(_, inner) = body.ty(items_local) else {
                    bail!("expected &mut [T] in par.chunks_mut");
                };
                let Ty::Slice(elem_ty) = inner.as_ref() else {
                    bail!("expected &mut [T] in par.chunks_mut");
                };
                let elem_ty = (**elem_ty).clone();
                let view = self.load(body, items_local);
                let (data_ptr, total_len) = self.view(&view);
                let f_ty = body.ty(f_local).clone();
                let env_ptr = self.par_env_ptr(f_local, &f_ty);

                let id = self.id();
                let is_empty = self.reg(format!("icmp eq {word} {total_len}, 0"));
                self.line(format!(
                    "  br i1 {is_empty}, label %pcm_done{id}, label %pcm_run{id}"
                ));
                self.line(format!("pcm_run{id}:"));
                let m1 = self.reg(format!("sub {word} {total_len}, 1"));
                let q = self.reg(format!("udiv {word} {m1}, {csz}"));
                let num_chunks = self.reg(format!("add {word} {q}, 1"));
                let env_ty = &format!("{{ ptr, {word}, {word}, ptr }}");
                let env_slot = self.scratch(env_ty);
                let e0 = self.reg(format!(
                    "insertvalue {env_ty} zeroinitializer, ptr {data_ptr}, 0"
                ));
                let e1 = self.reg(format!("insertvalue {env_ty} {e0}, {word} {total_len}, 1"));
                let e2 = self.reg(format!("insertvalue {env_ty} {e1}, {word} {csz}, 2"));
                let e3 = self.reg(format!("insertvalue {env_ty} {e2}, ptr {env_ptr}, 3"));
                self.line(format!("  store {env_ty} {e3}, ptr {env_slot}"));
                let tramp = self.par_emit_chunks_mut_trampoline(&f_ty, &elem_ty)?;
                self.declare(format!(
                    "void @tep_rt_par_for_chunks(ptr, {word}, ptr, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_par_for_chunks(ptr null, {word} {num_chunks}, ptr {env_slot}, ptr {tramp})"
                ));
                self.line(format!("  br label %pcm_done{id}"));
                self.line(format!("pcm_done{id}:"));
                self.par_drop_local_if_needed(f_local, &f_ty);
                Ok("zeroinitializer".into())
            }
            ParOp::Sort => {
                let items_local = args[0];
                let Ty::Ref(_, inner) = body.ty(items_local) else {
                    bail!("expected &mut [T] in par.sort");
                };
                let Ty::Slice(elem_ty) = inner.as_ref() else {
                    bail!("expected &mut [T] in par.sort");
                };
                let elem_ty = (**elem_ty).clone();
                let view = self.load(body, items_local);
                let (data_ptr, total_len) = self.view(&view);
                // Only the prelude's integer order is interchangeable with
                // the in-place runtime algorithm. Keep sort_by and custom
                // comparators on the stable merge path.
                if self.optimize
                    && let Ty::Int(int) = &elem_ty
                    && int.bits <= 64
                    && args.len() == 1
                {
                    let symbol = format!("@tep_rt_par_sort{}", int.width(self.ptr_width()));
                    let arg = self.runtime_arg("i32");
                    self.declare(format!("void {symbol}(ptr, {word}, {arg})"));
                    self.line(format!(
                        "  call void {symbol}(ptr {data_ptr}, {word} {total_len}, {arg} {})",
                        u8::from(int.signed)
                    ));
                    return Ok("zeroinitializer".into());
                }
                let elem_stride = self.stride(&elem_ty);
                let elem_align = self.par_align_of(&elem_ty);
                let (tramp, env_ptr) = if args.len() == 2 {
                    if let Some(less_sym) = par_const_fn(body, args[1]) {
                        (self.par_emit_ord_trampoline(&less_sym), "null".to_owned())
                    } else {
                        let f_ty = body.ty(args[1]).clone();
                        (
                            self.par_emit_less_trampoline(&f_ty)?,
                            self.par_env_ptr(args[1], &f_ty),
                        )
                    }
                } else {
                    (
                        self.par_emit_prim_less_trampoline(&elem_ty)?,
                        "null".to_owned(),
                    )
                };
                self.declare(format!(
                    "void @tep_rt_par_sort(ptr, ptr, {word}, {word}, {word}, ptr, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_par_sort(ptr null, ptr {data_ptr}, {word} {total_len}, {word} {elem_stride}, {word} {elem_align}, ptr {tramp}, ptr {env_ptr})"
                ));
                Ok("zeroinitializer".into())
            }
            ParOp::SortBy => {
                let items_local = args[0];
                let less_local = args[1];
                let Ty::Ref(_, inner) = body.ty(items_local) else {
                    bail!("expected &mut [T] in par.sort_by");
                };
                let Ty::Slice(elem_ty) = inner.as_ref() else {
                    bail!("expected &mut [T] in par.sort_by");
                };
                let elem_ty = (**elem_ty).clone();
                let view = self.load(body, items_local);
                let (data_ptr, total_len) = self.view(&view);
                let elem_stride = self.stride(&elem_ty);
                let elem_align = self.par_align_of(&elem_ty);
                let f_ty = body.ty(less_local).clone();
                let tramp = self.par_emit_less_trampoline(&f_ty)?;
                let env_ptr = self.par_env_ptr(less_local, &f_ty);
                self.declare(format!(
                    "void @tep_rt_par_sort(ptr, ptr, {word}, {word}, {word}, ptr, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_par_sort(ptr null, ptr {data_ptr}, {word} {total_len}, {word} {elem_stride}, {word} {elem_align}, ptr {tramp}, ptr {env_ptr})"
                ));
                self.par_drop_local_if_needed(less_local, &f_ty);
                Ok("zeroinitializer".into())
            }
        }
    }
}
