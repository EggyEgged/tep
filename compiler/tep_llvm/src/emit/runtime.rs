use super::*;
impl Emitter<'_> {
    pub(super) fn view(&mut self, value: &str) -> (String, String) {
        let ty = self.ty(&Ty::text());
        (
            self.reg(format!("extractvalue {ty} {value}, 0")),
            self.reg(format!("extractvalue {ty} {value}, 1")),
        )
    }
    fn panic_at(&mut self, span: Span, ptr: &str, len: &str) {
        let src = &self.sources[span.file];
        let (line, col) = src.location(span.start);
        let site = self.string(&format!("{}:{line}:{col}", src.path.display()));
        self.declare("void @tep_rt_panic(ptr, ptr, i64) noreturn");
        self.line(format!(
            "  call void @tep_rt_panic(ptr {site}, ptr {ptr}, i64 {len})"
        ));
    }
    pub(super) fn guard(&mut self, bad: &str, span: Span, msg: &str) {
        let id = self.id();
        self.line(format!("  br i1 {bad}, label %fail{id}, label %ok{id}"));
        self.line(format!("fail{id}:"));
        let ptr = self.string(msg);
        self.panic_at(span, &ptr, &msg.len().to_string());
        self.line("  unreachable");
        self.line(format!("ok{id}:"));
    }
    fn host_call(&mut self, body: &Body, out: &Ty, symbol: &str, args: &[Local]) -> String {
        let mut types = Vec::new();
        let mut params = Vec::new();
        for &arg in args {
            let value = self.load(body, arg);
            if matches!(body.ty(arg), Ty::Ref(..)) {
                let (ptr, n) = self.view(&value);
                types.extend(["ptr".to_string(), "i64".to_string()]);
                params.extend([format!("ptr {ptr}"), format!("i64 {n}")]);
            } else {
                let arg_ty = self.ty(body.ty(arg));
                types.push(arg_ty.clone());
                params.push(format!("{arg_ty} {value}"));
            }
        }
        let item = &self.program.world.payload(out, 0)[0];
        let slot = if *item == Ty::Unit {
            None
        } else {
            let ty = self.ty(item);
            let ptr = self.scratch(&ty);
            self.line(format!("  store {ty} zeroinitializer, ptr {ptr}"));
            types.push("ptr".to_string());
            params.push(format!("ptr {ptr}"));
            Some((ty, ptr))
        };
        self.declare(format!("i32 @tep_rt_{symbol}({})", types.join(", ")));
        let code = self.reg(format!("call i32 @tep_rt_{symbol}({})", params.join(", ")));
        let bad = self.reg(format!("icmp ne i32 {code}, 0"));
        let tag = self.reg(format!("zext i1 {bad} to i8"));
        let ty = self.ty(out);
        let mut result = self.reg(format!("insertvalue {ty} zeroinitializer, i8 {tag}, 0"));
        if let Some((inner, slot)) = slot {
            let data = self.reg(format!("load {inner}, ptr {slot}"));
            result = self.reg(format!("insertvalue {ty} {result}, {inner} {data}, 1, 0"));
        }
        self.reg(format!("insertvalue {ty} {result}, i32 {code}, 2, 0"))
    }
    pub(super) fn builtin(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &Builtin,
        args: &[Local],
        span: Span,
    ) -> Result<String> {
        if let Builtin::System(sys) = op {
            return Ok(self.system_op(body, out, sys, args, span));
        }
        if *op == Builtin::Drop {
            return Ok("zeroinitializer".into());
        }
        if *op == Builtin::PtrNull {
            return Ok("null".into());
        }
        if let Builtin::Host(symbol) = op {
            return Ok(self.host_call(body, out, symbol, args));
        }
        if let Builtin::Thread(thread_op) = op {
            return self.thread_builtin(body, out, thread_op, args, span);
        }
        if let Builtin::Sync(sync_op) = op {
            return self.sync_op(body, out, sync_op, args, span);
        }
        if let Builtin::Channel(chan_op) = op {
            return self.channel_op(body, out, chan_op, args, span);
        }
        if let Builtin::Async(async_op) = op {
            return self.async_op(body, out, async_op, args, span);
        }
        if let Builtin::Par(par_op) = op {
            return self.par_builtin(body, out, par_op, args, span);
        }
        let value = self.load(body, args[0]);
        match op {
            Builtin::PtrFromRef => return Ok(value),
            Builtin::PtrFromAddr => {
                return Ok(self.reg(format!("inttoptr i{} {value} to ptr", self.ptr_width())));
            }
            Builtin::RawRead => {
                self.check_address(&value, out, span);
                return Ok(self.reg(format!("load {}, ptr {value}", self.ty(out))));
            }
            Builtin::PtrAdd => {
                let Ty::Raw(_, elem) = body.ty(args[0]) else {
                    bail!("expected raw pointer")
                };
                let count = self.load(body, args[1]);
                self.check_extent(elem, &count, span);
                let item = self.ty(elem);
                let size = self.ty(&Ty::USIZE);
                return Ok(self.reg(format!("getelementptr {item}, ptr {value}, {size} {count}")));
            }
            Builtin::IoErrorCode => {
                return Ok(self.reg(format!("load i32, ptr {value}")));
            }
            Builtin::IoErrorIs(kind) => {
                let code = self.reg(format!("load i32, ptr {value}"));
                let res = match *kind {
                    "not_found" => self.reg(format!("icmp eq i32 {code}, 2")),
                    "timed_out" => self.reg(format!("icmp eq i32 {code}, 110")),
                    "would_block" => self.reg(format!("icmp eq i32 {code}, 11")),
                    "permission_denied" => {
                        let a = self.reg(format!("icmp eq i32 {code}, 13"));
                        let b = self.reg(format!("icmp eq i32 {code}, 1"));
                        self.reg(format!("or i1 {a}, {b}"))
                    }
                    "already_exists" => self.reg(format!("icmp eq i32 {code}, 17")),
                    _ => bail!("unknown IoError predicate '{kind}'"),
                };
                return Ok(res);
            }
            Builtin::DecodeUtf8 => {
                let buf_ty = self.ty(&Ty::string());
                let out_ty = self.ty(out);
                let slot = self.scratch(&out_ty);
                let data = self.reg(format!("extractvalue {buf_ty} {value}, 0"));
                let len = self.reg(format!("extractvalue {buf_ty} {value}, 1"));
                let id = self.id();
                self.line(format!("  br label %u_pre{id}"));
                self.line(format!("u_pre{id}:"));
                self.line(format!("  br label %u_head{id}"));
                self.line(format!("u_head{id}:"));
                self.line(format!(
                    "  %ui{id} = phi i64 [ 0, %u_pre{id} ], [ %ui_next{id}, %u_adv{id} ]"
                ));
                let has = self.reg(format!("icmp ult i64 %ui{id}, {len}"));
                self.line(format!("  br i1 {has}, label %u_byte{id}, label %u_ok{id}"));
                self.line(format!("u_byte{id}:"));
                let p0 = self.reg(format!("getelementptr i8, ptr {data}, i64 %ui{id}"));
                let b0 = self.reg(format!("load i8, ptr {p0}"));
                let b0z = self.reg(format!("zext i8 {b0} to i32"));
                let is_ascii = self.reg(format!("icmp ult i32 {b0z}, 128"));
                self.line(format!(
                    "  br i1 {is_ascii}, label %u_adv1{id}, label %u_mb{id}"
                ));
                self.line(format!("u_adv1{id}:"));
                let i1 = self.reg(format!("add i64 %ui{id}, 1"));
                self.line(format!("  br label %u_adv{id}"));
                self.line(format!("u_mb{id}:"));
                let too_lo = self.reg(format!("icmp ult i32 {b0z}, 194"));
                let too_hi = self.reg(format!("icmp ugt i32 {b0z}, 244"));
                let bad_lead = self.reg(format!("or i1 {too_lo}, {too_hi}"));
                self.line(format!(
                    "  br i1 {bad_lead}, label %u_err{id}, label %u_len{id}"
                ));
                self.line(format!("u_len{id}:"));
                let lt224 = self.reg(format!("icmp ult i32 {b0z}, 224"));
                let lt240 = self.reg(format!("icmp ult i32 {b0z}, 240"));
                let m23 = self.reg(format!("select i1 {lt240}, i64 2, i64 3"));
                let more = self.reg(format!("select i1 {lt224}, i64 1, i64 {m23}"));
                let rem = self.reg(format!("sub i64 {len}, %ui{id}"));
                let rem1 = self.reg(format!("sub i64 {rem}, 1"));
                let short = self.reg(format!("icmp ugt i64 {more}, {rem1}"));
                self.line(format!(
                    "  br i1 {short}, label %u_err{id}, label %u_init{id}"
                ));
                self.line(format!("u_init{id}:"));
                let m32 = self.reg(format!("trunc i64 {more} to i32"));
                let mask = self.reg(format!("lshr i32 63, {m32}"));
                let scalar0 = self.reg(format!("and i32 {b0z}, {mask}"));
                self.line(format!("  br label %u_cont{id}"));
                self.line(format!("u_cont{id}:"));
                self.line(format!(
                    "  %uj{id} = phi i64 [ 0, %u_init{id} ], [ %uj1{id}, %u_cont_ok{id} ]"
                ));
                self.line(format!(
                    "  %us{id} = phi i32 [ {scalar0}, %u_init{id} ], [ %us1{id}, %u_cont_ok{id} ]"
                ));
                self.line(format!("  %uj1{id} = add i64 %uj{id}, 1"));
                let off = self.reg(format!("add i64 %ui{id}, %uj1{id}"));
                let pj = self.reg(format!("getelementptr i8, ptr {data}, i64 {off}"));
                let bj = self.reg(format!("load i8, ptr {pj}"));
                let bjz = self.reg(format!("zext i8 {bj} to i32"));
                let top = self.reg(format!("and i32 {bjz}, 192"));
                let is_cont = self.reg(format!("icmp eq i32 {top}, 128"));
                self.line(format!(
                    "  br i1 {is_cont}, label %u_cont_ok{id}, label %u_err{id}"
                ));
                self.line(format!("u_cont_ok{id}:"));
                let low6 = self.reg(format!("and i32 {bjz}, 63"));
                let sh = self.reg(format!("shl i32 %us{id}, 6"));
                self.line(format!("  %us1{id} = or i32 {sh}, {low6}"));
                let done_j = self.reg(format!("icmp eq i64 %uj1{id}, {more}"));
                self.line(format!(
                    "  br i1 {done_j}, label %u_chk{id}, label %u_cont{id}"
                ));
                self.line(format!("u_chk{id}:"));
                let is2 = self.reg(format!("icmp eq i64 {more}, 2"));
                let ov2 = self.reg(format!("icmp ult i32 %us1{id}, 2048"));
                let bad2 = self.reg(format!("and i1 {is2}, {ov2}"));
                let is3 = self.reg(format!("icmp eq i64 {more}, 3"));
                let ov3 = self.reg(format!("icmp ult i32 %us1{id}, 65536"));
                let bad3 = self.reg(format!("and i1 {is3}, {ov3}"));
                let sur_lo = self.reg(format!("icmp uge i32 %us1{id}, 55296"));
                let sur_hi = self.reg(format!("icmp ule i32 %us1{id}, 57343"));
                let sur = self.reg(format!("and i1 {sur_lo}, {sur_hi}"));
                let over = self.reg(format!("icmp ugt i32 %us1{id}, 1114111"));
                let b12 = self.reg(format!("or i1 {bad2}, {bad3}"));
                let b34 = self.reg(format!("or i1 {sur}, {over}"));
                let bad_sc = self.reg(format!("or i1 {b12}, {b34}"));
                self.line(format!(
                    "  br i1 {bad_sc}, label %u_err{id}, label %u_advmb{id}"
                ));
                self.line(format!("u_advmb{id}:"));
                let step = self.reg(format!("add i64 {more}, 1"));
                let imb = self.reg(format!("add i64 %ui{id}, {step}"));
                self.line(format!("  br label %u_adv{id}"));
                self.line(format!("u_adv{id}:"));
                self.line(format!(
                    "  %ui_next{id} = phi i64 [ {i1}, %u_adv1{id} ], [ {imb}, %u_advmb{id} ]"
                ));
                self.line(format!("  br label %u_head{id}"));
                self.line(format!("u_ok{id}:"));
                let ok_val = self.reg(format!(
                    "insertvalue {out_ty} zeroinitializer, {buf_ty} {value}, 1, 0"
                ));
                self.line(format!("  store {out_ty} {ok_val}, ptr {slot}"));
                self.line(format!("  br label %u_done{id}"));
                self.line(format!("u_err{id}:"));
                self.declare("void @tep_rt_free(ptr)");
                self.line(format!("  call void @tep_rt_free(ptr {data})"));
                let msg = "invalid UTF-8";
                let msg_ptr = self.string(msg);
                let err_buf = self.buffer(&Ty::string(), &msg.len().to_string(), span);
                self.append(&err_buf, &msg_ptr, &msg.len().to_string(), "1", span);
                let err_str = self.reg(format!("load {buf_ty}, ptr {err_buf}"));
                let err_tag = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let err_val = self.reg(format!(
                    "insertvalue {out_ty} {err_tag}, {buf_ty} {err_str}, 2, 0"
                ));
                self.line(format!("  store {out_ty} {err_val}, ptr {slot}"));
                self.line(format!("  br label %u_done{id}"));
                self.line(format!("u_done{id}:"));
                return Ok(self.reg(format!("load {out_ty}, ptr {slot}")));
            }
            Builtin::ParseFloat => {
                let (ptr, len) = self.view(&value);
                let slot = self.scratch("double");
                self.declare("i32 @tep_rt_parse_f64(ptr, i64, ptr)");
                let code = self.reg(format!(
                    "call i32 @tep_rt_parse_f64(ptr {ptr}, i64 {len}, ptr {slot})"
                ));
                let valid = self.reg(format!("icmp ne i32 {code}, 0"));
                let n = self.reg(format!("load double, ptr {slot}"));
                return Ok(self.optional(&Ty::Float(64), &valid, &n));
            }
            Builtin::Math(symbol) => {
                let mut params = format!("double {value}");
                let mut types = "double".to_string();
                if args.len() == 2 {
                    types.push_str(", double");
                    params.push_str(&format!(", double {}", self.load(body, args[1])));
                }
                self.declare(format!("double @{symbol}({types})"));
                return Ok(self.reg(format!("call double @{symbol}({params})")));
            }
            Builtin::Print(stderr) => self.print(body.ty(args[0]), &value, *stderr, None)?,
            Builtin::FormatAppend => {
                let arg = self.load(body, args[1]);
                self.print(body.ty(args[1]), &arg, false, Some(&value))?
            }
            Builtin::Swap | Builtin::Replace => {
                let Ty::Ref(_, inner) = body.ty(args[0]) else {
                    bail!("invalid memory operation")
                };
                let ty = self.ty(inner);
                let old = self.reg(format!("load {ty}, ptr {value}"));
                let other = self.load(body, args[1]);
                if *op == Builtin::Replace {
                    self.line(format!("  store {ty} {other}, ptr {value}"));
                    return Ok(old);
                }
                let b = self.reg(format!("load {ty}, ptr {other}"));
                self.line(format!("  store {ty} {b}, ptr {value}"));
                self.line(format!("  store {ty} {old}, ptr {other}"));
            }
            Builtin::Pointer | Builtin::PointerMut => return Ok(self.view(&value).0),
            Builtin::IsNull => return Ok(self.reg(format!("icmp eq ptr {value}, null"))),
            Builtin::RawSlice => {
                let n = self.load(body, args[1]);
                let Ty::Raw(_, elem) = body.ty(args[0]) else {
                    bail!("expected pointer")
                };
                self.check_address(&value, elem, span);
                self.check_extent(elem, &n, span);
                return Ok(self.pair(&value, &n));
            }
            Builtin::RawWrite => {
                self.check_address(&value, body.ty(args[1]), span);
                let item = self.load(body, args[1]);
                self.line(format!(
                    "  store {} {item}, ptr {value}",
                    self.ty(body.ty(args[1]))
                ))
            }
            Builtin::NextChar | Builtin::NextLine | Builtin::Trim => {
                let (ptr, len) = self.view(&value);
                if *op == Builtin::NextChar {
                    self.declare("i32 @tep_rt_char_next(ptr, i64, ptr)");
                    return Ok(self.reg(format!(
                        "call i32 @tep_rt_char_next(ptr {ptr}, i64 {len}, ptr %l{})",
                        args[1]
                    )));
                }
                let ty = self.ty(out);
                let slot = self.scratch(&ty);
                if *op == Builtin::NextLine {
                    self.declare("void @tep_rt_line(ptr, i64, ptr, ptr)");
                    self.line(format!(
                        "  call void @tep_rt_line(ptr {ptr}, i64 {len}, ptr %l{}, ptr {slot})",
                        args[1]
                    ));
                } else {
                    self.declare("void @tep_rt_trim(ptr, i64, ptr)");
                    self.line(format!(
                        "  call void @tep_rt_trim(ptr {ptr}, i64 {len}, ptr {slot})"
                    ));
                }
                return Ok(self.reg(format!("load {ty}, ptr {slot}")));
            }
            Builtin::Assert => {
                let failed = self.reg(format!("xor i1 {value}, true"));
                self.guard(&failed, span, "assertion failed");
            }
            Builtin::Panic => {
                let (ptr, len) = self.view(&value);
                self.panic_at(span, &ptr, &len);
            }
            Builtin::Drop => {}
            Builtin::TryFrom | Builtin::ScalarFromU32 | Builtin::TruncI32 => {
                return self.fallible_conversion(body.ty(args[0]), out, &value);
            }
            Builtin::Convert => return self.convert(body.ty(args[0]), out, &value),
            Builtin::Bits => {
                return Ok(self.reg(format!(
                    "bitcast {} {value} to {}",
                    self.ty(body.ty(args[0])),
                    self.ty(out)
                )));
            }
            Builtin::Checked(op) => {
                let rhs = self.load(body, args[1]);
                return self.checked(body.ty(args[0]), op, &value, &rhs);
            }
            Builtin::Split => {
                let (base, len) = self.view(&value);
                let pivot = self.load(body, args[1]);
                let bad = self.reg(format!("icmp ugt i64 {pivot}, {len}"));
                self.guard(&bad, span, "slice split out of bounds");
                let Ty::Ref(_, seq) = body.ty(args[0]) else {
                    bail!("invalid split input")
                };
                let item = self.ty(seq.sequence_item().unwrap());
                let ptr = self.reg(format!("getelementptr {item}, ptr {base}, i64 {pivot}"));
                let n = self.reg(format!("sub i64 {len}, {pivot}"));
                let left = self.pair(&base, &pivot);
                let right = self.pair(&ptr, &n);
                let ty = self.ty(out);
                let pair = self.reg(format!(
                    "insertvalue {ty} zeroinitializer, {{ ptr, i64 }} {left}, 0"
                ));
                return Ok(self.reg(format!(
                    "insertvalue {ty} {pair}, {{ ptr, i64 }} {right}, 1"
                )));
            }
            Builtin::Get | Builtin::GetRange => return self.get(body, out, args, &value),
            Builtin::Wrapping(op) => {
                let b = self.load(body, args[1]);
                return Ok(self.reg(format!("{op} {} {value}, {b}", self.ty(out))));
            }
            Builtin::Saturating(op) => {
                let b = self.load(body, args[1]);
                return self.saturating(out, op, &value, &b);
            }
            Builtin::StringTruncate => {
                let new_len = self.load(body, args[1]);
                let buf_ty = self.ty(&Ty::string());
                let view = self.reg(format!("load {{ ptr, i64 }}, ptr {value}"));
                let (data, len) = self.view(&view);
                let shrink = self.reg(format!("icmp ult i64 {new_len}, {len}"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {shrink}, label %st_chk{id}, label %st_done{id}"
                ));
                self.line(format!("st_chk{id}:"));
                let bp = self.reg(format!("getelementptr i8, ptr {data}, i64 {new_len}"));
                let b = self.reg(format!("load i8, ptr {bp}"));
                let masked = self.reg(format!("and i8 {b}, -64"));
                let is_cont = self.reg(format!("icmp eq i8 {masked}, -128"));
                self.guard(&is_cont, span, "truncate index is not a UTF-8 boundary");
                let len_ptr =
                    self.reg(format!("getelementptr {buf_ty}, ptr {value}, i32 0, i32 1"));
                self.line(format!("  store i64 {new_len}, ptr {len_ptr}"));
                self.line(format!("  br label %st_done{id}"));
                self.line(format!("st_done{id}:"));
            }
            Builtin::StringPop => {
                let buf_ty = self.ty(&Ty::string());
                let out_ty = self.ty(out);
                let view = self.reg(format!("load {{ ptr, i64 }}, ptr {value}"));
                let (data, len) = self.view(&view);
                let nonempty = self.reg(format!("icmp ne i64 {len}, 0"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {nonempty}, label %sp_scan_pre{id}, label %sp_none{id}"
                ));
                self.line(format!("sp_scan_pre{id}:"));
                let start_pos = self.reg(format!("sub i64 {len}, 1"));
                self.line(format!("  br label %sp_scan{id}"));
                self.line(format!("sp_scan{id}:"));
                self.line(format!(
                    "  %sp_pos{id} = phi i64 [ {start_pos}, %sp_scan_pre{id} ], [ %sp_prev{id}, %sp_back{id} ]"
                ));
                let bp = self.reg(format!("getelementptr i8, ptr {data}, i64 %sp_pos{id}"));
                let b = self.reg(format!("load i8, ptr {bp}"));
                let masked = self.reg(format!("and i8 {b}, -64"));
                let is_cont = self.reg(format!("icmp eq i8 {masked}, -128"));
                let gt0 = self.reg(format!("icmp ugt i64 %sp_pos{id}, 0"));
                let keep_back = self.reg(format!("and i1 {is_cont}, {gt0}"));
                self.line(format!(
                    "  br i1 {keep_back}, label %sp_back{id}, label %sp_lead{id}"
                ));
                self.line(format!("sp_back{id}:"));
                self.line(format!("  %sp_prev{id} = sub i64 %sp_pos{id}, 1"));
                self.line(format!("  br label %sp_scan{id}"));
                self.line(format!("sp_lead{id}:"));
                let ch_len = self.reg(format!("sub i64 {len}, %sp_pos{id}"));
                let invalid = self.reg(format!("icmp ugt i64 {ch_len}, 4"));
                self.guard(&invalid, span, "invalid UTF-8 sequence in String.pop");
                self.line(format!("  br label %sp_lead_ok{id}"));
                self.line(format!("sp_lead_ok{id}:"));
                let b0z = self.reg(format!("zext i8 {b} to i32"));
                let is_ascii = self.reg(format!("icmp eq i64 {ch_len}, 1"));
                let ch_len_m1 = self.reg(format!("sub i64 {ch_len}, 1"));
                let sh_amt = self.reg(format!("trunc i64 {ch_len_m1} to i32"));
                let mb_mask = self.reg(format!("lshr i32 63, {sh_amt}"));
                let mask = self.reg(format!("select i1 {is_ascii}, i32 127, i32 {mb_mask}"));
                let init_acc = self.reg(format!("and i32 {b0z}, {mask}"));
                self.line(format!("  br label %sp_dec{id}"));
                self.line(format!("sp_dec{id}:"));
                self.line(format!(
                    "  %sp_i{id} = phi i64 [ %sp_pos{id}, %sp_lead_ok{id} ], [ %sp_ni{id}, %sp_cont{id} ]"
                ));
                self.line(format!(
                    "  %sp_acc{id} = phi i32 [ {init_acc}, %sp_lead_ok{id} ], [ %sp_nacc{id}, %sp_cont{id} ]"
                ));
                self.line(format!("  %sp_ni{id} = add i64 %sp_i{id}, 1"));
                let more = self.reg(format!("icmp ult i64 %sp_ni{id}, {len}"));
                self.line(format!(
                    "  br i1 {more}, label %sp_cont{id}, label %sp_some{id}"
                ));
                self.line(format!("sp_cont{id}:"));
                let cp = self.reg(format!("getelementptr i8, ptr {data}, i64 %sp_ni{id}"));
                let cb = self.reg(format!("load i8, ptr {cp}"));
                let cbz = self.reg(format!("zext i8 {cb} to i32"));
                let low6 = self.reg(format!("and i32 {cbz}, 63"));
                let shifted = self.reg(format!("shl i32 %sp_acc{id}, 6"));
                self.line(format!("  %sp_nacc{id} = or i32 {shifted}, {low6}"));
                self.line(format!("  br label %sp_dec{id}"));
                self.line(format!("sp_some{id}:"));
                let len_ptr =
                    self.reg(format!("getelementptr {buf_ty}, ptr {value}, i32 0, i32 1"));
                self.line(format!("  store i64 %sp_pos{id}, ptr {len_ptr}"));
                let tagged = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let some_val = self.reg(format!(
                    "insertvalue {out_ty} {tagged}, i32 %sp_acc{id}, 2, 0"
                ));
                self.line(format!("  br label %sp_done{id}"));
                self.line(format!("sp_none{id}:"));
                self.line(format!("  br label %sp_done{id}"));
                self.line(format!("sp_done{id}:"));
                return Ok(self.reg(format!(
                    "phi {out_ty} [ {some_val}, %sp_some{id} ], [ zeroinitializer, %sp_none{id} ]"
                )));
            }
            Builtin::SliceIterMutNew => {
                let (data, len) = self.view(&value);
                let ty = self.ty(out);
                let a = self.reg(format!("insertvalue {ty} zeroinitializer, ptr {data}, 0"));
                let b = self.reg(format!("insertvalue {ty} {a}, i64 0, 1"));
                return Ok(self.reg(format!("insertvalue {ty} {b}, i64 {len}, 2")));
            }
            Builtin::SliceIterMutNext | Builtin::SliceIterMutNextBack => {
                let Ty::Adt(_, elems) = out else {
                    bail!("expected Option output for SliceIterMut")
                };
                let Ty::Ref(_, inner) = &elems[0] else {
                    bail!("expected mutable reference item for SliceIterMut")
                };
                let elem_ty = self.ty(inner);
                let cur_ty = "{ ptr, i64, i64 }";
                let out_ty = self.ty(out);
                let cur = self.reg(format!("load {cur_ty}, ptr {value}"));
                let data = self.reg(format!("extractvalue {cur_ty} {cur}, 0"));
                let start = self.reg(format!("extractvalue {cur_ty} {cur}, 1"));
                let end = self.reg(format!("extractvalue {cur_ty} {cur}, 2"));
                let has = self.reg(format!("icmp ult i64 {start}, {end}"));
                let id = self.id();
                self.line(format!(
                    "  br i1 {has}, label %sim_some{id}, label %sim_none{id}"
                ));
                self.line(format!("sim_some{id}:"));
                let idx = if *op == Builtin::SliceIterMutNext {
                    let next = self.reg(format!("add i64 {start}, 1"));
                    let p = self.reg(format!("getelementptr {cur_ty}, ptr {value}, i32 0, i32 1"));
                    self.line(format!("  store i64 {next}, ptr {p}"));
                    start
                } else {
                    let prev = self.reg(format!("sub i64 {end}, 1"));
                    let p = self.reg(format!("getelementptr {cur_ty}, ptr {value}, i32 0, i32 2"));
                    self.line(format!("  store i64 {prev}, ptr {p}"));
                    prev
                };
                let addr = self.reg(format!("getelementptr {elem_ty}, ptr {data}, i64 {idx}"));
                let tagged = self.reg(format!("insertvalue {out_ty} zeroinitializer, i8 1, 0"));
                let some_val = self.reg(format!("insertvalue {out_ty} {tagged}, ptr {addr}, 2, 0"));
                self.line(format!("  br label %sim_done{id}"));
                self.line(format!("sim_none{id}:"));
                self.line(format!("  br label %sim_done{id}"));
                self.line(format!("sim_done{id}:"));
                return Ok(self.reg(format!(
                    "phi {out_ty} [ {some_val}, %sim_some{id} ], [ zeroinitializer, %sim_none{id} ]"
                )));
            }
            _ => return self.allocation(body, out, op, args, &value, span),
        }
        Ok("zeroinitializer".into())
    }
    fn print(&mut self, t: &Ty, x: &str, stderr: bool, buffer: Option<&str>) -> Result<()> {
        let (prefix, head, sink) = if let Some(buffer) = buffer {
            ("tep_rt_fmt", "ptr", format!("ptr {buffer}"))
        } else {
            ("tep_rt", "i32", format!("i32 {}", u32::from(stderr)))
        };
        let ty = self.ty(t);
        match t {
            Ty::Ref(_, inner) if inner.sized() => {
                let value = self.reg(format!("load {}, ptr {x}", self.ty(inner)));
                self.print(inner, &value, stderr, buffer)?;
            }
            Ty::Adt(name, _) if name == "IoError" => {
                self.declare(format!("void @{prefix}_io_error({head}, i32)"));
                self.line(format!("  call void @{prefix}_io_error({sink}, i32 {x})"));
            }
            Ty::Int(n) => {
                let v = if n.width(self.ptr_width()) == 128 {
                    x.into()
                } else {
                    let cast = if n.signed { "sext" } else { "zext" };
                    self.reg(format!("{cast} {ty} {x} to i128"))
                };
                let (magnitude, neg) = if n.signed {
                    let sign = self.reg(format!("icmp slt i128 {v}, 0"));
                    let inv = self.reg(format!("sub i128 0, {v}"));
                    let abs = self.reg(format!("select i1 {sign}, i128 {inv}, i128 {v}"));
                    let flag = self.reg(format!("zext i1 {sign} to i32"));
                    (abs, flag)
                } else {
                    (v, "0".into())
                };
                let low = self.reg(format!("trunc i128 {magnitude} to i64"));
                let high = self.reg(format!("lshr i128 {magnitude}, 64"));
                let high = self.reg(format!("trunc i128 {high} to i64"));
                self.declare(format!("void @{prefix}_int({head}, i64, i64, i32)"));
                self.line(format!(
                    "  call void @{prefix}_int({sink}, i64 {low}, i64 {high}, i32 {neg})"
                ));
            }
            Ty::Float(width) => {
                let single = u32::from(*width == 32);
                let v = if single == 1 {
                    self.reg(format!("fpext float {x} to double"))
                } else {
                    x.to_string()
                };
                self.declare(format!("void @{prefix}_float({head}, double, i32)"));
                self.line(format!(
                    "  call void @{prefix}_float({sink}, double {v}, i32 {single})"
                ));
            }
            Ty::Char => {
                self.declare(format!("void @{prefix}_char({head}, i32)"));
                self.line(format!("  call void @{prefix}_char({sink}, i32 {x})"));
            }
            _ => {
                let (ptr, len) = if *t == Ty::Bool {
                    let yes = self.string("true");
                    let no = self.string("false");
                    (
                        self.reg(format!("select i1 {x}, ptr {yes}, ptr {no}")),
                        self.reg(format!("select i1 {x}, i64 4, i64 5")),
                    )
                } else if t.is_adt("String") {
                    (
                        self.reg(format!("extractvalue {ty} {x}, 0")),
                        self.reg(format!("extractvalue {ty} {x}, 1")),
                    )
                } else if *t == Ty::text() {
                    self.view(x)
                } else {
                    bail!("cannot print {t}")
                };
                self.declare(format!("void @{prefix}_text({head}, ptr, i64)"));
                self.line(format!(
                    "  call void @{prefix}_text({sink}, ptr {ptr}, i64 {len})"
                ));
            }
        }
        Ok(())
    }
}
