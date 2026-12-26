use super::*;
impl Emitter<'_> {
    pub(super) fn copy_bytes(&mut self, dst: &str, src: &str, bytes: &str) {
        self.memory_intrinsic("memcpy.p0.p0", "ptr", dst, src, bytes)
    }

    pub(super) fn zero_bytes(&mut self, dst: &str, bytes: &str) {
        self.memory_intrinsic("memset.p0", "i8", dst, "0", bytes)
    }

    pub(super) fn move_bytes(&mut self, dst: &str, src: &str, bytes: &str) {
        self.memory_intrinsic("memmove.p0.p0", "ptr", dst, src, bytes)
    }

    fn memory_intrinsic(&mut self, op: &str, arg: &str, dst: &str, src: &str, bytes: &str) {
        let word = self.word();
        self.declare(format!(
            "void @llvm.{op}.{word}(ptr, {arg}, {word}, i1 immarg)"
        ));
        self.line(format!(
            "  call void @llvm.{op}.{word}(ptr {dst}, {arg} {src}, {word} {bytes}, i1 false)"
        ));
    }

    pub(super) fn system_op(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &SystemOp,
        args: &[Local],
        span: Span,
    ) -> String {
        let word = self.word();
        use SystemOp::*;
        let ty = self.ty(out);
        let vals: Vec<_> = args.iter().map(|id| self.load(body, *id)).collect();
        match op {
            Vector(operation) => return self.simd(operation, body.ty(args[0]), out, &vals),
            Variadic(name) => {
                let sig = &self.program.world.functions[name];
                let fixed = sig
                    .args
                    .iter()
                    .map(|t| self.ty(t))
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut params = Vec::new();
                for (idx, &id) in args.iter().enumerate() {
                    let t = body.ty(id);
                    let v = &vals[idx];
                    let arg_ty = self.ty(t);
                    params.push(if idx < sig.args.len() {
                        format!("{arg_ty} {}{v}", self.extension(t))
                    } else if let Ty::Int(i) = t
                        && matches!(i.bits, 8 | 16)
                    {
                        let ext = if i.signed { "sext" } else { "zext" };
                        format!(
                            "i32 {}{}",
                            self.extension(&Ty::I32),
                            self.reg(format!("{ext} {arg_ty} {v} to i32"))
                        )
                    } else if *t == Ty::Float(32) {
                        format!("double {}", self.reg(format!("fpext float {v} to double")))
                    } else {
                        format!("{arg_ty} {}{v}", self.extension(t))
                    });
                }
                let ret = if *out == Ty::Unit {
                    "void".into()
                } else {
                    format!("{}{ty}", self.extension(out))
                };
                let call = format!(
                    "call {ret} ({fixed}, ...) @{}({})",
                    sig.import.as_ref().unwrap(),
                    params.join(", ")
                );
                if *out != Ty::Unit {
                    return self.reg(call);
                }
                self.line(format!("  {call}"));
            }
            Asm {
                template,
                constraints,
            } => {
                let template = template
                    .bytes()
                    .map(|b| format!("\\{b:02X}"))
                    .collect::<String>();
                let params = args
                    .iter()
                    .zip(&vals)
                    .map(|(&id, v)| format!("{} {v}", self.ty(body.ty(id))))
                    .collect::<Vec<_>>()
                    .join(", ");
                let ret = if *out == Ty::Unit { "void" } else { &ty };
                let call = format!(
                    "call {ret} asm sideeffect \"{template}\", \"{constraints}\"({params})"
                );
                if *out != Ty::Unit {
                    return self.reg(call);
                }
                self.line(format!("  {call}"));
            }
            Feature { edx, bit } => {
                let tuple = "{ i32, i32, i32, i32 }";
                let cpuid=self.reg(format!("call {tuple} asm sideeffect \"cpuid\", \"={{ax}},={{bx}},={{cx}},={{dx}},0,2,~{{flags}}\"(i32 1, i32 0)"));
                let reg = self.reg(format!(
                    "extractvalue {tuple} {cpuid}, {}",
                    if *edx { 3 } else { 2 }
                ));
                let masked = self.reg(format!("and i32 {reg}, {}", 1u32 << bit));
                return self.reg(format!("icmp ne i32 {masked}, 0"));
            }
            Fence(true) => self.line("  fence seq_cst"),
            Fence(false) if self.program.world.config.target.arch == "wasm32" => {
                self.line(r#"  fence syncscope("singlethread") seq_cst"#)
            }
            Fence(false) => self.line("  call void asm sideeffect \"\", \"~{memory}\"()"),
            Load { volatile } | Store { volatile } => {
                let p = &vals[0];
                if *volatile {
                    let Ty::Raw(_, elem) = body.ty(args[0]) else {
                        unreachable!()
                    };
                    self.check_address(p, elem, span);
                } else {
                    let null = self.reg(format!("icmp eq ptr {p}, null"));
                    self.guard(&null, span, "null pointer access");
                }
                let (v, a) = if *volatile {
                    ("volatile ", "")
                } else {
                    ("", ", align 1")
                };
                if matches!(op, Load { .. }) {
                    return self.reg(format!("load {v}{ty}, ptr {p}{a}"));
                }
                self.line(format!(
                    "  store {v}{} {}, ptr {p}{a}",
                    self.ty(body.ty(args[1])),
                    vals[1]
                ));
            }
            Address => return self.reg(format!("ptrtoint ptr {} to {ty}", vals[0])),
            Cast => return vals[0].clone(),
            ByteSwap => {
                self.declare(format!("{ty} @llvm.bswap.{ty}({ty})"));
                return self.reg(format!("call {ty} @llvm.bswap.{ty}({ty} {})", vals[0]));
            }
            Remaining => {
                self.declare(format!("{word} @tep_rt_remaining(ptr)"));
                return self.reg(format!("call {word} @tep_rt_remaining(ptr {})", vals[0]));
            }
            AllocateIn => {
                self.declare(format!("ptr @tep_rt_allocate_in({word}, {word}, ptr, ptr)"));
                return self.reg(format!(
                    "call ptr @tep_rt_allocate_in({word} {}, {word} {}, ptr {}, ptr {})",
                    vals[0], vals[1], vals[2], vals[3]
                ));
            }
            SetAllocator | ResetAllocator => {
                self.declare("void @tep_rt_set_allocator(ptr, ptr)");
                if vals.is_empty() {
                    self.line("  call void @tep_rt_set_allocator(ptr null, ptr null)");
                } else {
                    self.line(format!(
                        "  call void @tep_rt_set_allocator(ptr {}, ptr {})",
                        vals[0], vals[1]
                    ));
                }
            }
            Allocate => {
                self.declare(format!("ptr @tep_rt_aligned_alloc({word}, {word})"));
                return self.reg(format!(
                    "call ptr @tep_rt_aligned_alloc({word} {}, {word} {})",
                    vals[0], vals[1]
                ));
            }
            Deallocate => {
                self.declare("void @tep_rt_aligned_free(ptr)");
                self.line(format!("  call void @tep_rt_aligned_free(ptr {})", vals[0]));
            }
            Compare => {
                // Keep the primitive available on core targets without libc.
                self.decls.insert(format!(
                    r"define internal i32 @tep.bytes.compare(ptr %a, ptr %b, {word} %n){} {{
entry:
  br label %next
next:
  %i = phi {word} [ 0, %entry ], [ %j, %read ]
  %done = icmp eq {word} %i, %n
  br i1 %done, label %equal, label %read
read:
  %x = getelementptr i8, ptr %a, {word} %i
  %y = getelementptr i8, ptr %b, {word} %i
  %u = load i8, ptr %x
  %v = load i8, ptr %y
  %same = icmp eq i8 %u, %v
  %j = add {word} %i, 1
  br i1 %same, label %next, label %different
equal:
  ret i32 0
different:
  %less = icmp ult i8 %u, %v
  %order = select i1 %less, i32 -1, i32 1
  ret i32 %order
}}",
                    self.attributes
                ));
                return self.reg(format!(
                    "call i32 @tep.bytes.compare(ptr {}, ptr {}, {word} {})",
                    vals[0], vals[1], vals[2]
                ));
            }
            Copy => self.copy_bytes(&vals[0], &vals[1], &vals[2]),
            Move => self.move_bytes(&vals[0], &vals[1], &vals[2]),
            Fill => self.memory_intrinsic("memset.p0", "i8", &vals[0], &vals[1], &vals[2]),
        }
        "zeroinitializer".into()
    }
}

impl Emitter<'_> {
    // Preserve the array ABI. Use explicit lane packing so <N x i1> never aliases
    // [N x i1], whose booleans occupy separate bytes.
    fn simd(&mut self, op: &VectorOp, input: &Ty, out: &Ty, vals: &[String]) -> String {
        use VectorOp::*;
        let Ty::Array(elem, n) = input else {
            unreachable!()
        };
        let scalar = self.ty(elem);
        let array = self.ty(input);
        let vector = format!("<{n} x {scalar}>");
        let float = matches!(**elem, Ty::Float(_));
        let inst = match (op, float) {
            (Add | Sum, true) => "fadd",
            (Sub, true) => "fsub",
            (Mul, true) => "fmul",
            (Div, true) => "fdiv",
            (Eq, true) => "fcmp oeq",
            (Lt, true) => "fcmp olt",
            (Add | Sum | SaturatingAdd, false) => "add",
            (Sub | SaturatingSub, false) => "sub",
            (Mul, false) => "mul",
            (Eq, false) => "icmp eq",
            (Lt, false) if matches!(&**elem,Ty::Int(i) if i.signed) => "icmp slt",
            (Lt, false) => "icmp ult",
            (Shuffle(_), _) => "shufflevector",
            _ => unreachable!(),
        };
        let lanes: Vec<Vec<_>> = vals
            .iter()
            .map(|v| {
                (0..*n)
                    .map(|i| self.reg(format!("extractvalue {array} {v}, {i}")))
                    .collect()
            })
            .collect();
        if *op == Sum {
            return lanes[0]
                .iter()
                .cloned()
                .reduce(|a, b| self.reg(format!("{inst} {scalar} {a}, {b}")))
                .unwrap();
        }
        let result_elem = if matches!(op, Eq | Lt) { "i1" } else { &scalar };
        let result_vec = format!("<{n} x {result_elem}>");
        let mut result = "poison".to_string();
        let out_ty = self.ty(out);
        let fallback = self.program.world.config.flag("simd_scalar");
        // Saturating LLVM intrinsics select NEON uqadd/sqsub, WebAssembly
        // add_sat/sub_sat, or scalar instructions for the selected subtarget.
        let saturation = if matches!(op, SaturatingAdd | SaturatingSub) {
            let sign = if matches!(&**elem,Ty::Int(i) if i.signed) {
                "s"
            } else {
                "u"
            };
            let (ty, suffix) = if fallback {
                (&scalar, scalar.clone())
            } else {
                (&vector, format!("v{n}{scalar}"))
            };
            let name = format!("@llvm.{sign}{inst}.sat.{suffix}");
            self.declare(format!("{ty} {name}({ty}, {ty})"));
            Some(name)
        } else {
            None
        };
        let packed = if fallback {
            None
        } else {
            let values: Vec<_> = lanes
                .iter()
                .map(|items| {
                    let mut v = "poison".to_string();
                    for (i, x) in items.iter().enumerate() {
                        v = self.reg(format!("insertelement {vector} {v}, {scalar} {x}, i32 {i}"));
                    }
                    v
                })
                .collect();
            Some(if let Shuffle(mask) = op {
                let mask = mask
                    .iter()
                    .map(|i| format!("i32 {i}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.reg(format!(
                    "shufflevector {vector} {}, {vector} poison, <{n} x i32> <{mask}>",
                    values[0]
                ))
            } else if let Some(name) = &saturation {
                self.reg(format!(
                    "call {vector} {name}({vector} {}, {vector} {})",
                    values[0], values[1]
                ))
            } else {
                self.reg(format!("{inst} {vector} {}, {}", values[0], values[1]))
            })
        };
        for i in 0..*n {
            let x = if let Some(v) = &packed {
                self.reg(format!("extractelement {result_vec} {v}, i32 {i}"))
            } else if let Shuffle(mask) = op {
                lanes[0][mask[i]].clone()
            } else if let Some(name) = &saturation {
                self.reg(format!(
                    "call {scalar} {name}({scalar} {}, {scalar} {})",
                    lanes[0][i], lanes[1][i]
                ))
            } else {
                self.reg(format!("{inst} {scalar} {}, {}", lanes[0][i], lanes[1][i]))
            };
            result = self.reg(format!(
                "insertvalue {out_ty} {result}, {result_elem} {x}, {i}"
            ));
        }
        result
    }
}

impl Emitter<'_> {
    pub(super) fn check_address(&mut self, p: &str, ty: &Ty, span: Span) {
        let word = self.word();
        let null = self.reg(format!("icmp eq ptr {p}, null"));
        self.guard(&null, span, "null pointer access");
        if let Ok(layout) = self.program.world.layout(ty, span)
            && layout.align > 1
        {
            let addr = self.reg(format!("ptrtoint ptr {p} to {word}"));
            let bits = self.reg(format!("and {word} {addr}, {}", layout.align - 1));
            let bad = self.reg(format!("icmp ne {word} {bits}, 0"));
            self.guard(&bad, span, "misaligned pointer access");
        }
    }
    pub(super) fn check_extent(&mut self, elem: &Ty, count: &str, span: Span) {
        let word = self.word();
        if let Ok(layout) = self.program.world.layout(elem, span)
            && layout.size > 0
        {
            let bad = self.reg(format!(
                "icmp ugt {word} {count}, {}",
                self.max_offset() / layout.size
            ));
            self.guard(&bad, span, "raw pointer extent exceeds isize");
        }
    }
}
