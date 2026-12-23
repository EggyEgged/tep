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
        let mut types = vec![];
        let mut params = vec![];
        for &arg in args {
            let value = self.load(body, arg);
            if matches!(body.ty(arg), Ty::Ref(..)) {
                let (ptr, n) = self.view(&value);
                types.extend(["ptr", "i64"]);
                params.extend([format!("ptr {ptr}"), format!("i64 {n}")]);
            } else {
                types.push("i64");
                params.push(format!("i64 {value}"));
            }
        }
        let item = &self.program.world.payload(out, 0)[0];
        let slot = if *item == Ty::Unit {
            None
        } else {
            let ty = self.ty(item);
            let ptr = self.scratch(&ty);
            self.line(format!("  store {ty} zeroinitializer, ptr {ptr}"));
            types.push("ptr");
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
        if *op == Builtin::Drop {
            return Ok("zeroinitializer".into());
        }
        if let Builtin::Host(symbol) = op {
            return Ok(self.host_call(body, out, symbol, args));
        }
        let value = self.load(body, args[0]);
        match op {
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
            Builtin::Pointer => return Ok(self.view(&value).0),
            Builtin::IsNull => return Ok(self.reg(format!("icmp eq ptr {value}, null"))),
            Builtin::RawSlice => {
                let n = self.load(body, args[1]);
                return Ok(self.pair(&value, &n));
            }
            Builtin::RawWrite => {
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
