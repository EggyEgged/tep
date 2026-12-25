//! Target operations have fixed signatures. No user text becomes an LLVM type or symbol.
use super::{expr::arity, *};

fn text_literal(expr: &Expr) -> DResult<&str> {
    match &expr.kind {
        ExprKind::Lit(Literal::Text(s)) if !s.contains('\0') => Ok(s),
        _ => Err(Diagnostic::new(
            "E0620",
            expr.span,
            "expected a string literal without NUL",
        )),
    }
}

fn register(arch: &str, s: &str) -> bool {
    // Portable assembly uses only the target's general register class. Fixed
    // registers and x86-only constraints are deliberately target-specific.
    if !matches!(arch, "x86" | "x86_64") {
        return s == "r";
    }
    if arch == "x86" && s.starts_with("{r") {
        return false;
    }
    matches!(
        s,
        "r" | "q"
            | "{ax}"
            | "{bx}"
            | "{cx}"
            | "{dx}"
            | "{si}"
            | "{di}"
            | "{al}"
            | "{bl}"
            | "{cl}"
            | "{dl}"
            | "{eax}"
            | "{ebx}"
            | "{ecx}"
            | "{edx}"
            | "{rax}"
            | "{rbx}"
            | "{rcx}"
            | "{rdx}"
            | "{rsi}"
            | "{rdi}"
            | "{r8}"
            | "{r9}"
            | "{r10}"
            | "{r11}"
            | "{r12}"
            | "{r13}"
            | "{r14}"
            | "{r15}"
    )
}
// Keep the first non-x86 subset deliberately small. Clang still validates
// operand spellings and encodings. Assembly remains an unsafe operation.
fn instruction(arch: &str, op: &str) -> bool {
    match arch {
        "arm" | "aarch64" => {
            matches!(
                op,
                "nop"
                    | "wfi"
                    | "wfe"
                    | "sev"
                    | "yield"
                    | "dmb"
                    | "dsb"
                    | "isb"
                    | "mrs"
                    | "msr"
                    | "mov"
                    | "add"
                    | "sub"
                    | "and"
                    | "orr"
                    | "eor"
                    | "rev"
                    | "rev16"
                    | "clz"
                    | "rbit"
                    | "svc"
            ) || (arch == "arm" && matches!(op, "cpsie" | "cpsid" | "bkpt"))
        }
        "riscv64" => matches!(
            op,
            "nop"
                | "wfi"
                | "fence"
                | "csrr"
                | "csrw"
                | "csrs"
                | "csrc"
                | "mv"
                | "add"
                | "sub"
                | "and"
                | "or"
                | "xor"
                | "ecall"
                | "ebreak"
        ),
        "x86" | "x86_64" => true,
        _ => false,
    }
}

impl Checker<'_> {
    fn assembly(
        &mut self,
        args: &[(Option<Name>, Expr)],
        expected: Option<Ty>,
        span: Span,
    ) -> DResult<(Ty, SystemOp, Vec<Local>)> {
        let bad = |msg| Diagnostic::new("E0620", span, msg);
        if args.len() < 2 {
            return Err(bad("expected assembly template and constraint string"));
        }
        let target = self.world.config.target;
        let arch = target.arch;
        if arch == "wasm32" {
            return Err(bad("inline assembly is unavailable on WebAssembly"));
        }
        let word = |t: &Ty| {
            matches!(t, Ty::Int(i) if i.width(target.pointer_width) <= target.pointer_width)
                || matches!(t, Ty::Raw(..))
        };
        let template = text_literal(&args[0].1)?;
        for line in template.split([';', '\n', '\r']) {
            if let Some(op) = line.split_whitespace().next()
                && !instruction(arch, &op.to_ascii_lowercase())
            {
                return Err(Diagnostic::new(
                    "E0620",
                    span,
                    format!(
                        "assembly instruction '{op}' is unavailable for {}",
                        target.triple
                    ),
                ));
            }
        }
        let implicit: &[&str] = match arch {
            "x86" | "x86_64" => &["~{memory}", "~{dirflag}", "~{fpsr}", "~{flags}"],
            "arm" | "aarch64" => &["~{memory}", "~{cc}"],
            _ => &["~{memory}"],
        };
        let raw = text_literal(&args[1].1)?;
        let mut constraints = vec![];
        let count_out = raw.split(',').take_while(|c| c.starts_with('=')).count();
        let output = match (count_out, expected) {
            (0, _) => Ty::Unit,
            (1, Some(t)) if word(&t) => t,
            (2..=8, Some(Ty::Tuple(fields)))
                if fields.len() == count_out && fields.iter().all(word) =>
            {
                Ty::Tuple(fields)
            }
            _ => {
                return Err(bad(
                    "give each assembly output an explicit integer or raw pointer type, using a tuple for multiple outputs",
                ));
            }
        };
        let mut tied_inputs = std::collections::BTreeSet::new();
        let mut inputs = vec![];
        let mut clobber = false;
        for c in raw.split(',').filter(|_| !raw.is_empty()) {
            if let Some(reg) = c.strip_prefix('=') {
                if constraints.len() >= count_out
                    || !register(arch, reg.strip_prefix('&').unwrap_or(reg))
                {
                    return Err(bad("expected leading register output constraints"));
                }
            } else if let Some(reg) = c.strip_prefix('~') {
                if !(reg.starts_with('{') && register(arch, reg)
                    || implicit.contains(&c)
                    || (reg == "{cc}" && matches!(arch, "x86" | "x86_64")))
                {
                    return Err(bad("unknown assembly clobber"));
                }
                clobber = true;
            } else {
                let tied = c
                    .parse::<usize>()
                    .ok()
                    .filter(|&i| i < count_out && c.len() == 1);
                if clobber || !(register(arch, c) || tied.is_some()) {
                    return Err(bad("invalid register input or constraint order"));
                }
                let Some((_, expr)) = args.get(2 + inputs.len()) else {
                    return Err(bad("missing assembly operand"));
                };
                if let Some(i) = tied
                    && !tied_inputs.insert(i)
                {
                    return Err(bad("a register output can have only one tied input"));
                }
                let input_type = tied.map(|i| match &output {
                    Ty::Tuple(fields) => &fields[i],
                    _ => &output,
                });
                let id = self.expr(expr, input_type)?;
                if !word(&self.ty(id)) {
                    return Err(bad(
                        "assembly inputs must be explicitly typed integer or raw pointer values",
                    ));
                }
                inputs.push(id);
            }
            constraints.push(c);
        }
        arity(args.len(), 2 + inputs.len(), span)?;
        let count = inputs.len() + count_out;
        let mut chars = template.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '$' || chars.next_if_eq(&'$').is_some() {
                continue;
            }
            let mut n = String::new();
            while let Some(d) = chars.next_if(char::is_ascii_digit) {
                n.push(d);
            }
            if n.parse::<usize>().ok().is_none_or(|i| i >= count) {
                return Err(bad(
                    "assembly operand out of range (use $$ for a literal dollar)",
                ));
            }
        }
        for &implicit in implicit {
            if !constraints.contains(&implicit) {
                constraints.push(implicit);
            }
        }
        Ok((
            output,
            SystemOp::Asm {
                template: template.into(),
                constraints: constraints.join(","),
            },
            inputs,
        ))
    }
    pub(super) fn system_call(
        &mut self,
        module: &str,
        method: &str,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        use SystemOp::*;
        if args.iter().any(|(n, _)| n.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "intrinsic arguments are positional",
            ));
        }
        let expected = expected.map(|t| self.inf.resolve(t));
        let unsafe_depth = self.unsafe_depth;
        let unsafe_op = |help| {
            if unsafe_depth == 0 {
                Err(Diagnostic::new(
                    "E0601",
                    span,
                    format!("{module}.{method} requires an unsafe block"),
                )
                .help(help))
            } else {
                Ok(())
            }
        };
        let bad = |msg| Diagnostic::new("E0620", span, msg);
        let bytes = Ty::Raw(true, Box::new(Ty::U8));
        let (ty, op, ids) = match (module, method) {
            ("core.arch", "asm") => {
                unsafe_op(
                    "verify the target, register constraints, memory access and stack discipline",
                )?;
                self.assembly(args, expected, span)?
            }
            ("core.arch", "compiler_barrier" | "fence") => {
                arity(args.len(), 0, span)?;
                (Ty::Unit, Fence(method == "fence"), vec![])
            }
            ("core.arch", "has") => {
                arity(args.len(), 1, span)?;
                let feature = text_literal(&args[0].1)?;
                let cfg = &self.world.config;
                if !cfg.target.features.contains(&feature)
                    && !["simd128", "rv64gcv", "x86-64-v4"]
                        .iter()
                        .any(|cpu| cfg.target.cpu_feature(cpu, feature))
                {
                    return Err(bad("unknown feature for the selected target"));
                }
                let enabled = cfg.flag(&format!("target_feature={feature}"));
                return Ok(self.constant(Ty::Bool, Constant::Bool(enabled), span));
            }
            ("core.arch.x86_64", "has") => {
                if self.world.config.target.arch != "x86_64" {
                    return Err(bad("CPUID requires the x86_64 target"));
                }
                arity(args.len(), 1, span)?;
                let (edx, bit) = match text_literal(&args[0].1)? {
                    "sse2" => (true, 26),
                    "sse3" => (false, 0),
                    "ssse3" => (false, 9),
                    "sse4.1" => (false, 19),
                    "sse4.2" => (false, 20),
                    "popcnt" => (false, 23),
                    "aes" => (false, 25),
                    "rdrand" => (false, 30),
                    "tsc" => (true, 4),
                    _ => return Err(bad("unknown CPUID feature")),
                };
                (Ty::Bool, Feature { edx, bit }, vec![])
            }
            ("core.bytes", "swap" | "to_be" | "from_be" | "to_le" | "from_le") => {
                arity(args.len(), 1, span)?;
                let id = self.expr(&args[0].1, expected.as_ref())?;
                let ty = self.ty(id);
                let Ty::Int(i) = ty else {
                    return Err(bad("expected an integer with a known width"));
                };
                let native = if self.world.config.target.endian == "little" {
                    "_le"
                } else {
                    "_be"
                };
                if method.ends_with(native) || i.bits == 8 {
                    return Ok(id);
                }
                (ty, ByteSwap, vec![id])
            }
            ("core.ptr", "remaining" | "allocate_in" | "set_allocator" | "reset_allocator") => {
                self.world
                    .require(Layer::Std, span, "hosted aligned storage")?;
                if method == "remaining" {
                    arity(args.len(), 1, span)?;
                    let p = self.expr(&args[0].1, None)?;
                    if !matches!(self.ty(p), Ty::Raw(..)) {
                        return Err(bad("expected a raw pointer"));
                    }
                    (Ty::USIZE, Remaining, vec![p])
                } else if method == "reset_allocator" {
                    arity(args.len(), 0, span)?;
                    (Ty::Unit, ResetAllocator, vec![])
                } else {
                    unsafe_op(
                        "callbacks must provide fresh, aligned storage and a matching thread-safe release operation",
                    )?;
                    let local = method == "allocate_in";
                    let offset = if local { 2 } else { 0 };
                    arity(args.len(), offset + 2, span)?;
                    let mut ids = vec![];
                    for (_, expr) in &args[..offset] {
                        ids.push(self.expr(expr, Some(&Ty::USIZE))?);
                    }
                    let alloc = Ty::Fn(vec![Ty::USIZE, Ty::USIZE], Box::new(bytes.clone()));
                    let release = Ty::Fn(vec![bytes.clone()], Box::new(Ty::I32));
                    ids.push(self.expr(&args[offset].1, Some(&alloc))?);
                    // A release routine has a caller precondition. Resolve it as a
                    // symbol here, without general coercion to a safe function value.
                    let callback = &args[offset + 1].1;
                    let key = callback
                        .path()
                        .map(|s| self.world.canonical(&s, callback.span))
                        .ok_or_else(|| bad("expected an unsafe release function name"))?;
                    let sig = self
                        .world
                        .functions
                        .get(&key)
                        .ok_or_else(|| bad("unknown allocator release function"))?;
                    if !sig.unsafe_
                        || sig.import.is_some()
                        || sig.export.is_some()
                        || !sig.params.is_empty()
                        || Ty::Fn(sig.args.clone(), Box::new(sig.output.clone())) != release
                        || (sig.span.file != span.file && !self.world.items[&key].public)
                    {
                        return Err(bad(
                            "expected an unsafe fn(*mut u8) -> i32 release function",
                        ));
                    }
                    ids.push(self.value(release, Rvalue::Function(key), callback.span));
                    if local {
                        (bytes, AllocateIn, ids)
                    } else {
                        (Ty::Unit, SetAllocator, ids)
                    }
                }
            }
            ("core.ptr", "allocate" | "deallocate") => {
                self.world
                    .require(Layer::Std, span, "hosted aligned storage")?;
                if method == "allocate" {
                    arity(args.len(), 2, span)?;
                    (
                        bytes,
                        Allocate,
                        vec![
                            self.expr(&args[0].1, Some(&Ty::USIZE))?,
                            self.expr(&args[1].1, Some(&Ty::USIZE))?,
                        ],
                    )
                } else {
                    unsafe_op(
                        "release the original allocation once, after all users have finished",
                    )?;
                    arity(args.len(), 1, span)?;
                    (
                        Ty::Unit,
                        Deallocate,
                        vec![self.expr(&args[0].1, Some(&bytes))?],
                    )
                }
            }
            ("core.ptr", "copy" | "move_bytes" | "fill" | "compare") => {
                unsafe_op(
                    "use live byte ranges, initialized sources and exclusive writable destinations. copy requires disjoint ranges",
                )?;
                arity(args.len(), 3, span)?;
                let a = self.expr(&args[0].1, None)?;
                let b = self.expr(&args[1].1, (method == "fill").then_some(&Ty::U8))?;
                let readable = |t: Ty| matches!(t,Ty::Raw(_,ref inner) if **inner==Ty::U8);
                if !readable(self.ty(a))
                    || (method != "compare" && self.ty(a) != bytes)
                    || (method != "fill" && !readable(self.ty(b)))
                {
                    return Err(bad(
                        "expected byte pointers, with a mutable destination first",
                    ));
                }
                let n = self.expr(&args[2].1, Some(&Ty::USIZE))?;
                let (ty, op) = match method {
                    "copy" => (Ty::Unit, Copy),
                    "move_bytes" => (Ty::Unit, Move),
                    "fill" => (Ty::Unit, Fill),
                    _ => (Ty::I32, Compare),
                };
                (ty, op, vec![a, b, n])
            }
            ("core.ptr", _) => {
                let writing = method.starts_with("write_");
                arity(args.len(), 1 + usize::from(writing), span)?;
                let p = self.expr(&args[0].1, None)?;
                let Ty::Raw(m, t) = self.ty(p) else {
                    return Err(bad("expected a raw pointer"));
                };
                if method == "address" {
                    (Ty::USIZE, Address, vec![p])
                } else if method == "cast" {
                    let Some(dst @ Ty::Raw(m2, _)) = expected else {
                        return Err(bad("give the pointer cast an explicit destination type"));
                    };
                    if m2 && !m {
                        return Err(bad("a pointer cast cannot add write permission"));
                    }
                    (dst, Cast, vec![p])
                } else {
                    unsafe_op(
                        "prove the pointer is live and the transfer is permitted for the whole access width",
                    )?;
                    let volatile = method.ends_with("_volatile");
                    if !matches!(&*t,Ty::Int(i) if !volatile || i.bits!=128) {
                        return Err(bad(
                            "expected an integer pointer (volatile widths up to 64 bits)",
                        ));
                    }
                    if writing {
                        if !m {
                            return Err(bad("writing requires a mutable pointer"));
                        }
                        (
                            Ty::Unit,
                            Store { volatile },
                            vec![p, self.expr(&args[1].1, Some(&t))?],
                        )
                    } else {
                        (*t, Load { volatile }, vec![p])
                    }
                }
            }
            _ => return Err(bad("unknown systems intrinsic")),
        };
        Ok(self.value(ty, Rvalue::Builtin(Builtin::System(op), ids), span))
    }
}

impl Checker<'_> {
    pub(super) fn simd_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        use VectorOp::*;
        let bad = |msg| Diagnostic::new("E0621", span, msg);
        if args.iter().any(|(n, _)| n.is_some()) {
            return Err(bad("vector arguments are positional"));
        }
        arity(args.len(), if method == "sum" { 1 } else { 2 }, span)?;
        let a = self.expr(&args[0].1, None)?;
        let ty = self.inf.defaulted(&self.ty(a));
        self.expect(a, &ty, span)?;
        let Ty::Array(elem, n) = &ty else {
            return Err(bad("expected a fixed-width vector"));
        };
        if !matches!(*n, 2 | 4 | 8 | 16)
            || !(matches!(**elem, Ty::Float(_))
                || matches!(&**elem,Ty::Int(i) if !matches!(i.bits,0|128)))
        {
            return Err(bad(
                "expected 2, 4, 8 or 16 lanes of fixed-width numbers up to 64 bits",
            ));
        }
        let mut ids = vec![a];
        let op = match method {
            "saturating_add" if matches!(**elem, Ty::Int(_)) => SaturatingAdd,
            "saturating_sub" if matches!(**elem, Ty::Int(_)) => SaturatingSub,
            "saturating_add" | "saturating_sub" => {
                return Err(bad("saturating operations require integer lanes"));
            }
            "add" => Add,
            "sub" => Sub,
            "mul" => Mul,
            "div" if matches!(**elem, Ty::Float(_)) => Div,
            "eq" => Eq,
            "lt" => Lt,
            "sum" => Sum,
            "shuffle" => {
                let invalid = || bad("shuffle requires one in-range literal index per lane");
                let ExprKind::List(indices) = &args[1].1.kind else {
                    return Err(invalid());
                };
                if indices.len() != *n {
                    return Err(invalid());
                }
                let mut lanes = vec![];
                for index in indices {
                    let ExprKind::Lit(Literal::Int(s)) = &index.kind else {
                        return Err(invalid());
                    };
                    let i = parse_uint(s)
                        .filter(|&i| i < *n as u128)
                        .ok_or_else(invalid)?;
                    lanes.push(i as usize);
                }
                Shuffle(lanes)
            }
            _ => {
                return Err(bad(
                    "unsupported vector operation (division requires floating-point lanes)",
                ));
            }
        };
        if !matches!(op, Sum | Shuffle(_)) {
            ids.push(self.expr(&args[1].1, Some(&ty))?);
        }
        let out = match op {
            Sum => (**elem).clone(),
            Eq | Lt => Ty::Array(Box::new(Ty::Bool), *n),
            _ => ty,
        };
        Ok(self.value(
            out,
            Rvalue::Builtin(Builtin::System(SystemOp::Vector(op)), ids),
            span,
        ))
    }
}
