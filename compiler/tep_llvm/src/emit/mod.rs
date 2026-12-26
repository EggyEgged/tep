mod alloc;
mod arithmetic;
mod async_io;
mod async_rt;
mod async_sm;
mod channel;
mod checked;
mod cleanup;
mod data;
mod debug;
mod ffi;
mod format;
mod par;
mod ranges;
mod runtime;
mod sync;
mod systems;
mod thread;
use anyhow::{Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use tep_compiler::{mir::*, types::*};
use tep_frontend::{Sources, Span};

/// Debug metadata and release transformations are independent. Host
/// release builds retain source locations on the optimized path.
#[derive(Clone, Copy)]
pub struct EmitOptions {
    pub debug: bool,
    pub optimize: bool,
}

pub fn llvm_ir(program: &Program, sources: &Sources) -> Result<String> {
    emit_entry(
        program,
        sources,
        program.world.config.executable.then_some("main"),
    )
}
pub fn emit_entry(program: &Program, sources: &Sources, entry: Option<&str>) -> Result<String> {
    emit_target(
        program,
        sources,
        entry,
        None,
        None,
        EmitOptions {
            debug: false,
            optimize: true,
        },
    )
}
pub fn llvm_ir_for(
    program: &Program,
    sources: &Sources,
    cpu: Option<&str>,
    panic: Option<&str>,
) -> Result<String> {
    llvm_ir_with_debug(program, sources, cpu, panic, false)
}
pub fn llvm_ir_with_debug(
    program: &Program,
    sources: &Sources,
    cpu: Option<&str>,
    panic: Option<&str>,
    debug: bool,
) -> Result<String> {
    llvm_ir_with_options(
        program,
        sources,
        cpu,
        panic,
        EmitOptions {
            debug,
            optimize: !debug,
        },
    )
}
pub fn llvm_ir_with_options(
    program: &Program,
    sources: &Sources,
    cpu: Option<&str>,
    panic: Option<&str>,
    options: EmitOptions,
) -> Result<String> {
    emit_target(
        program,
        sources,
        program.world.config.executable.then_some("main"),
        cpu,
        panic,
        options,
    )
}
fn emit_target(
    program: &Program,
    sources: &Sources,
    entry: Option<&str>,
    cpu: Option<&str>,
    panic: Option<&str>,
    options: EmitOptions,
) -> Result<String> {
    let _phase = tep_frontend::profile::scope("llvm_ir");
    let target = program.world.config.target;
    let bare = program.world.config.freestanding;
    if target.pointer_width != program.world.config.pointer_width || bare != (target.os == "none") {
        bail!("inconsistent compiler configuration for {}", target.triple);
    }
    let mut attributes = String::new();
    let mut features = Vec::new();
    if bare {
        // Panic aborts. Bare images have no exception unwinder (in
        // particular no ARM EHABI personality functions).
        attributes.push_str(" nounwind");
        if target.arch == "x86_64" {
            attributes.push_str(" noredzone");
        } else if target.arch == "aarch64" {
            // Early boot can run with the MMU off. In that case even plain
            // RAM can fault on unaligned loads introduced by store merging.
            features.push("+strict-align");
        }
    }
    if let Some(cpu) = cpu.or(program.world.config.cpu.as_deref()) {
        if !target.supports_cpu(cpu) {
            bail!("unsupported target CPU '{cpu}' for {}", target.triple);
        }
        // Features select the instructions LLVM may use on the same array
        // representation as scalar lowering. Never infer them from the host.
        match cpu {
            "baseline" => (),
            "simd128" => features.push("+simd128"),
            "neon" => features.push("+neon"),
            "rv64gcv" => features.push("+v"),
            _ => attributes.push_str(&format!(r#" "target-cpu"="{cpu}""#)),
        }
    }
    if !features.is_empty() {
        attributes.push_str(&format!(r#" "target-features"="{}""#, features.join(",")));
    }
    let mut emitter = Emitter {
        optimize: options.optimize,
        debug: (options.debug && !sources.0.is_empty())
            .then(|| debug::DebugInfo::new(&program.world, sources, options.optimize)),
        attributes,
        program,
        sources,
        strings: BTreeMap::new(),
        decls: BTreeSet::new(),
        code: String::new(),
        scratch: String::new(),
        local_buffers: BTreeSet::new(),
        next: 0,
        drops: BTreeMap::new(),
    };
    for body in program.functions.values() {
        if program
            .world
            .functions
            .get(&body.name)
            .is_some_and(|sig| sig.async_)
        {
            emitter.emit_async_function(body)?;
        } else {
            emitter.function(body)?;
        }
    }
    emitter.emit_drops();
    emitter.bridges()?;
    if let Some(symbol) = panic {
        let valid = program.world.functions.values().any(|sig| {
            sig.export.as_deref() == Some(symbol) && sig.args.is_empty() && sig.output == Ty::Unit
        });
        if !bare || !valid {
            bail!("panic_handler must name an exported void function with no parameters");
        }
        let word = emitter.word();
        emitter.decls.remove(&format!(
            "declare void @tep_rt_panic(ptr, ptr, {word}) noreturn"
        ));
        emitter.declare("void @llvm.trap()");
        emitter.line(format!(
            "define void @tep_rt_panic(ptr, ptr, {word}) noreturn {{"
        ));
        emitter.line(format!("  call void @{symbol}()"));
        emitter.line("  call void @llvm.trap()");
        emitter.line("  unreachable");
        emitter.line("}");
    }
    if let Some(entry) = entry {
        // wasi-libc's command CRT dispatches argc/argv mains via this symbol.
        let main = if target.os == "wasi" {
            "__main_argc_argv"
        } else {
            "main"
        };
        let int_arg = emitter.runtime_arg("i32");
        let int_result = emitter.runtime_result("i32");
        let debug = emitter.debug_bridge(entry, main);
        emitter.line(format!(
            "define {int_result} @{main}({int_arg} %argc, ptr %argv){debug} {{"
        ));
        if emitter
            .decls
            .contains(&format!("declare {int_result} @tep_rt_args(ptr)"))
        {
            emitter.declare(format!("void @tep_rt_set_args({int_arg}, ptr)"));
            emitter.line(format!(
                "  call void @tep_rt_set_args({int_arg} %argc, ptr %argv)"
            ));
        }
        let output = &program.world.functions[entry].output;
        if program.world.functions[entry].async_ {
            emitter.emit_async_main(entry, output);
        } else if output.is_adt("Result") {
            let ty = emitter.ty(output);
            emitter.declare(format!("void @tep_rt_io_error({int_arg}, {int_arg})"));
            emitter.line(format!("  %result = call {ty} @tep.{entry}()"));
            emitter.line(format!("  %tag = extractvalue {ty} %result, 0"));
            emitter.line("  %ok = icmp eq i8 %tag, 0");
            emitter.line("  br i1 %ok, label %success, label %failure");
            emitter.line("success:\n  ret i32 0\nfailure:");
            emitter.line(format!("  %err = extractvalue {ty} %result, 2, 0"));
            emitter.line(format!(
                "  call void @tep_rt_io_error({int_arg} 1, {int_arg} %err)"
            ));
            emitter.line("  ret i32 1");
        } else if *output == Ty::Unit {
            emitter.line(format!("  call {{}} @tep.{entry}()"));
            emitter.line("  ret i32 0");
        } else {
            emitter.line(format!("  %status = call i32 @tep.{entry}()"));
            emitter.line("  ret i32 %status");
        }
        emitter.line("}");
        emitter.debug_instructions();
    }
    let mut ir = format!(
        "; tep native module\ntarget datalayout = \"{}\"\ntarget triple = \"{}\"\n",
        target.data_layout, target.llvm_triple
    );
    for (bytes, id) in &emitter.strings {
        let _ = write!(
            ir,
            "@s{id} = private unnamed_addr constant [{} x i8] c\"",
            bytes.len() + 1
        );
        for b in bytes.as_bytes() {
            let _ = write!(ir, "\\{b:02X}");
        }
        ir.push_str("\\00\", align 1\n");
    }
    for decl in &emitter.decls {
        let _ = writeln!(ir, "{decl}");
    }
    ir.push_str(&emitter.code);
    if let Some(info) = emitter.debug {
        info.finish(&mut ir);
    }
    Ok(ir)
}

struct Emitter<'a> {
    optimize: bool,
    debug: Option<debug::DebugInfo<'a>>,
    attributes: String,
    program: &'a Program,
    sources: &'a Sources,
    strings: BTreeMap<String, usize>,
    decls: BTreeSet<String>,
    code: String,
    scratch: String,
    local_buffers: BTreeSet<Local>,
    next: usize,
    drops: BTreeMap<Ty, usize>,
}
impl Emitter<'_> {
    fn line(&mut self, s: impl AsRef<str>) {
        let s = s.as_ref();
        if s.starts_with("define ") && !self.attributes.is_empty() {
            // Attributes precede the optional section on all function definitions.
            let pos = s
                .find(" section ")
                .or_else(|| s.find(" !dbg "))
                .or_else(|| s.find(" {\n"))
                .or_else(|| s.rfind(" {"))
                .expect("function body");
            self.code.push_str(&s[..pos]);
            self.code.push_str(&self.attributes);
            self.code.push_str(&s[pos..]);
        } else {
            self.code.push_str(s);
        }
        self.code.push('\n');
    }
    fn section(&self, name: &str) -> String {
        self.program
            .world
            .items
            .get(name)
            .and_then(|i| i.attr("section"))
            .map(|section| format!(r#" section "{section}""#))
            .unwrap_or_default()
    }
    fn id(&mut self) -> usize {
        self.next += 1;
        self.next
    }
    fn reg(&mut self, op: impl AsRef<str>) -> String {
        let name = format!("%r{}", self.id());
        self.line(format!("  {name} = {}", op.as_ref()));
        name
    }
    fn string(&mut self, text: &str) -> String {
        let id = self.strings.len();
        let i = self.strings.entry(text.to_owned()).or_insert(id);
        format!("@s{i}")
    }
    fn declare(&mut self, s: impl Into<String>) {
        self.decls.insert(format!("declare {}", s.into()));
    }
    fn ptr_width(&self) -> u8 {
        self.program.world.config.pointer_width
    }
    /// LLVM integer type for target addresses, lengths, offsets and size_t.
    /// Fixed-width integers in the runtime ABI (e.g. durations) stay fixed.
    fn word(&self) -> &'static str {
        match self.ptr_width() {
            32 => "i32",
            64 => "i64",
            _ => unreachable!("unsupported target pointer width"),
        }
    }
    fn max_offset(&self) -> u64 {
        self.program.world.config.target.max_object_size()
    }
    fn ty(&self, t: &Ty) -> String {
        let word = self.word();
        match t {
            Ty::Unit | Ty::Never => "{}".into(),
            Ty::Bool => "i1".into(),
            Ty::Char => "i32".into(),
            Ty::Int(i) => format!("i{}", i.width(self.ptr_width())),
            Ty::Float(32) => "float".into(),
            Ty::Float(_) => "double".into(),
            Ty::Ref(_, inner) if matches!(**inner, Ty::Dyn(_)) => "{ ptr, ptr }".into(),
            Ty::Ref(_, inner) if !inner.sized() => format!("{{ ptr, i{} }}", self.ptr_width()),
            Ty::Ref(..) | Ty::Raw(..) | Ty::Fn(..) => "ptr".into(),
            Ty::Future(_) => "{ ptr, ptr }".into(),
            Ty::Array(t, n) => format!("[{n} x {}]", self.ty(t)),
            Ty::Closure(env) => self.ty(&Ty::Tuple(env.fields.clone())),
            Ty::Tuple(fields) => format!(
                "{{ {} }}",
                fields
                    .iter()
                    .map(|x| self.ty(x))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Ty::Adt(n, _) if n == "IoError" => "i32".into(),
            Ty::Adt(n, args) if n == "Box" && matches!(args.first(), Some(Ty::Dyn(_))) => {
                "{ ptr, ptr }".into()
            }
            Ty::Adt(n, _)
                if matches!(
                    tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n),
                    Some(
                        "Future"
                            | "LocalFuture"
                            | "MutexGuard"
                            | "RwLockReadGuard"
                            | "RwLockWriteGuard"
                            | "AsyncMutexGuard"
                    )
                ) =>
            {
                "{ ptr, ptr }".into()
            }
            Ty::Adt(n, _) if n == "Box" => "ptr".into(),
            Ty::Adt(n, _)
                if matches!(
                    tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n),
                    Some(
                        "Arc"
                            | "Weak"
                            | "Rc"
                            | "Mutex"
                            | "RwLock"
                            | "Condvar"
                            | "Barrier"
                            | "Semaphore"
                            | "SemaphorePermit"
                            | "Once"
                            | "OnceLock"
                            | "JoinHandle"
                            | "ScopedJoinHandle"
                            | "Scope"
                            | "ThreadPool"
                            | "LocalKey"
                            | "Sender"
                            | "Receiver"
                            | "OneshotSender"
                            | "OneshotReceiver"
                            | "Select"
                            | "Runtime"
                            | "Task"
                            | "CancellationToken"
                            | "AsyncMutex"
                            | "AsyncSender"
                            | "AsyncReceiver"
                            | "ParPool"
                    )
                ) =>
            {
                "ptr".into()
            }
            Ty::Adt(n, _)
                if tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n)
                    == Some("AtomicBool") =>
            {
                "i1".into()
            }
            Ty::Adt(n, _)
                if matches!(
                    tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n),
                    Some("AtomicI32" | "AtomicU32")
                ) =>
            {
                "i32".into()
            }
            Ty::Adt(n, _)
                if matches!(
                    tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n),
                    Some("AtomicI64" | "AtomicU64")
                ) =>
            {
                // The i386 C ABI gives 64-bit atomics stricter alignment than
                // ordinary i64. A one-lane vector imposes eight-byte alignment.
                if self.program.world.config.target.arch == "x86" {
                    "<1 x i64>".into()
                } else {
                    "i64".into()
                }
            }
            Ty::Adt(n, _)
                if matches!(
                    tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n),
                    Some("AtomicIsize" | "AtomicUsize")
                ) =>
            {
                word.into()
            }
            Ty::Adt(n, _)
                if tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n)
                    == Some("AtomicPtr") =>
            {
                "ptr".into()
            }
            Ty::Adt(n, args)
                if tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n)
                    == Some("Cell")
                    && args.len() == 1 =>
            {
                self.ty(&args[0])
            }
            Ty::Adt(n, args)
                if tep_compiler::concurrency::builtin_concurrency_adt(&self.program.world, n)
                    == Some("RefCell")
                    && args.len() == 1 =>
            {
                format!("{{ {word}, {} }}", self.ty(&args[0]))
            }
            Ty::Adt(n, _) if n == "SliceIterMut" => format!("{{ ptr, {word}, {word} }}"),
            Ty::Adt(n, _) if n == "VecIntoIter" => format!("{{ ptr, {word}, {word}, {word} }}"),
            Ty::Adt(..) if t.is_buffer() => format!("{{ ptr, {word}, {word} }}"),
            Ty::Adt(..) => self.nominal(t),
            _ => unreachable!("unlowered type {t}"),
        }
    }
    fn load(&mut self, body: &Body, id: Local) -> String {
        let ty = self.ty(body.ty(id));
        self.reg(format!("load {ty}, ptr %l{id}"))
    }
    fn function(&mut self, body: &Body) -> Result<()> {
        self.next = 0;
        let sig = &self.program.world.functions[&body.name];
        let output = self.ty(&sig.output);
        let params = sig
            .args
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
            && sig.export.is_none()
        {
            "hidden"
        } else {
            "internal"
        };
        let debug = self.debug_function(body, &format!("tep.{}", body.name));
        self.line(format!(
            "define {linkage} {output} @tep.{}({params}){}{debug} {{",
            body.name,
            self.section(&body.name)
        ));
        self.line("entry:");
        // The resolver installs this private prelude identity before user
        // declarations and rejects duplicates. Other targets keep the body.
        if self.optimize
            && self.program.world.config.target.os == "linux"
            && body.name == "__core.find"
            && sig.args == [Ty::text(), Ty::text()]
            && sig.output == Ty::option(Ty::USIZE)
        {
            self.debug_span(sig.span);
            let word = self.word();
            let (text, n) = self.view("%a0");
            let (pattern, k) = self.view("%a1");
            self.declare(format!("{word} @tep_rt_find(ptr, {word}, ptr, {word})"));
            let pos = self.reg(format!(
                "call {word} @tep_rt_find(ptr {text}, {word} {n}, ptr {pattern}, {word} {k})"
            ));
            let found = self.reg(format!("icmp ne {word} {pos}, -1"));
            let tag = self.reg(format!("zext i1 {found} to i8"));
            let index = self.reg(format!("select i1 {found}, {word} {pos}, {word} 0"));
            let value = self.reg(format!("insertvalue {output} zeroinitializer, i8 {tag}, 0"));
            let result = self.reg(format!(
                "insertvalue {output} {value}, {word} {index}, 2, 0"
            ));
            self.line(format!("  ret {output} {result}"));
            self.line("}");
            self.debug_instructions();
            return Ok(());
        }
        if self.optimize
            && !self.program.world.config.freestanding
            && self.program.world.config.target.arch != "wasm32"
            && let Some((op, int)) = self.program.world.integer_vectors.get(&body.name)
        {
            self.debug_span(sig.span);
            let arg = self.runtime_arg("i32");
            let symbol = format!("@tep_rt_{op}{}", int.width(self.ptr_width()));
            self.declare(format!("void {symbol}(ptr, {arg})"));
            self.line(format!(
                "  call void {symbol}(ptr %a0, {arg} {})",
                u8::from(int.signed)
            ));
            self.line("  ret {} zeroinitializer");
            self.line("}");
            self.debug_instructions();
            return Ok(());
        }
        if self.optimize
            && let Some((item, span)) = ranges::reserved_copy(body)
        {
            self.debug_span(span);
            let (src, count) = self.view("%a1");
            self.extend_reserved("%a0", &src, &count, item, span);
            self.line("  ret {} zeroinitializer");
            self.line("}");
            self.debug_instructions();
            return Ok(());
        }
        for flag in 0..body.drop_flags {
            self.line(format!("  %flag{flag} = alloca i1"));
        }
        for (i, local) in body.locals.iter().enumerate() {
            let ty = self.ty(&local.ty);
            self.line(format!("  %l{i} = alloca {ty}"));
            if i < body.args {
                self.line(format!("  store {ty} %a{i}, ptr %l{i}"))
            }
        }
        self.debug_locals(body);
        let stack = self.code.len();
        self.line("  br label %bb0");
        let formats = if self.optimize && !self.program.world.config.freestanding {
            format::Formats::find(body, self.ptr_width())
        } else {
            format::Formats::default()
        };
        let reachable = body.reachable();
        let mut fallback_latches = BTreeSet::new();
        for (id, block) in body.blocks.iter().enumerate() {
            if !reachable[id] {
                continue;
            }
            self.line(format!("bb{id}:"));
            for inst in &block.stmts {
                if !formats.emit(self, body, inst) {
                    self.instruction(body, inst)?;
                }
            }
            if self.optimize && self.version_loop(body, id, &mut fallback_latches)? {
                continue;
            }
            match block.term {
                // Enter the preflight only once. The original latch goes
                // straight back to the original test on the checked path.
                Term::Goto(to) if fallback_latches.contains(&id) => {
                    self.line(format!("  br label %slow{to}"));
                }
                Term::Goto(to) => self.line(format!("  br label %bb{to}")),
                Term::If(test, yes, no) => {
                    let value = self.load(body, test);
                    self.line(format!("  br i1 {value}, label %bb{yes}, label %bb{no}"))
                }
                Term::Return(id) => {
                    let value = self.load(body, id);
                    self.line(format!("  ret {output} {value}"));
                }
                Term::Unreachable => self.line("  unreachable"),
                Term::Open => bail!("unterminated block in {}", body.name),
            }
        }
        self.line("}");
        self.debug_instructions();
        self.code.insert_str(stack, &self.scratch);
        self.scratch.clear();
        self.local_buffers.clear();
        Ok(())
    }
    fn instruction(&mut self, body: &Body, inst: &Instruction) -> Result<()> {
        self.debug_location(inst);
        self.lower_instruction(body, inst)
    }
    fn lower_instruction(&mut self, body: &Body, inst: &Instruction) -> Result<()> {
        match &inst.kind {
            Op::Set(dst, value) => {
                // Profitability hint only. A local Vec header can be promoted
                // if reserve sees a temporary instead of its address.
                if let Rvalue::Borrow(true, p) = value
                    && self.optimize
                    && p.path.is_empty()
                    && body.ty(p.base).is_adt("Vec")
                {
                    self.local_buffers.insert(dst.base);
                }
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
            Op::Flag(flag, value) => self.line(format!("  store i1 {value}, ptr %flag{flag}")),
            Op::Destroy(p, flag) => self.destroy(body, p, *flag),
            Op::End(_) | Op::Reserve(_) | Op::Release(_) => {}
        }
        Ok(())
    }
    fn rvalue(&mut self, body: &Body, out: &Ty, value: &Rvalue, span: Span) -> Result<String> {
        let ty = self.ty(out);
        Ok(match value {
            Rvalue::Constant(c) => match c {
                Constant::Unit => "zeroinitializer".into(),
                Constant::Bool(b) => b.to_string(),
                Constant::Char(c) => (*c as u32).to_string(),
                Constant::Int(n) => n.to_string(),
                Constant::Float(f) => format!("0x{:016X}", f.to_bits()),
                Constant::Text(s) => format!(
                    "{{ ptr {}, i{} {} }}",
                    self.string(s),
                    self.ptr_width(),
                    s.len()
                ),
            },
            Rvalue::Read(p) => self.load_place(body, p),
            Rvalue::Aggregate(None, args) if out.is_adt("Vec") => self.vec_literal(out, args, span),
            Rvalue::Aggregate(variant, args) => self.aggregate(body, out, *variant, args),
            Rvalue::Tag(p) => self.get_tag(body, p),
            Rvalue::Unpack(p, v) => {
                self.load_place(body, &p.clone().project(Projection::Variant(*v)))
            }
            Rvalue::Object(_, p, methods) => {
                let Ty::Ref(_, inner) = out else {
                    unreachable!()
                };
                let Ty::Dyn(name) = inner.as_ref() else {
                    unreachable!()
                };
                let owner = self.program.world.place_ty(body, p);
                let table = self.emit_vtable(name, &owner, methods);
                let ptr = self.address(body, p);
                let first = self.reg(format!("insertvalue {ty} zeroinitializer, ptr {ptr}, 0"));
                self.reg(format!("insertvalue {ty} {first}, ptr {table}, 1"))
            }
            Rvalue::BoxObject(src, methods) => {
                let Ty::Adt(_, out_args) = out else {
                    unreachable!()
                };
                let Ty::Dyn(name) = &out_args[0] else {
                    unreachable!()
                };
                let Ty::Adt(_, src_args) = body.ty(*src) else {
                    unreachable!()
                };
                let owner = src_args[0].clone();
                let table = self.emit_vtable(name, &owner, methods);
                let data = self.load(body, *src);
                let first = self.reg(format!("insertvalue {ty} zeroinitializer, ptr {data}, 0"));
                self.reg(format!("insertvalue {ty} {first}, ptr {table}, 1"))
            }
            Rvalue::Virtual(index, args) => {
                let pair = self.load(body, args[0]);
                let data = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 0"));
                let table = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 1"));
                let vslot = index + 1;
                let slot = self.reg(format!("getelementptr ptr, ptr {table}, i32 {vslot}"));
                let callee = self.reg(format!("load ptr, ptr {slot}"));
                let mut params = vec![format!("ptr {data}")];
                for &id in &args[1..] {
                    params.push(format!("{} {}", self.ty(body.ty(id)), self.load(body, id)))
                }
                self.reg(format!("call {ty} {callee}({})", params.join(", ")))
            }
            Rvalue::Borrow(_, p) => {
                let ptr = self.address(body, p);
                if self.program.world.place_ty(body, p).sized() {
                    ptr
                } else {
                    self.reg(format!("load {ty}, ptr {ptr}"))
                }
            }
            Rvalue::Len(p) => self.sequence(body, p).1,
            Rvalue::Slice(_, p, range) => self.slice(body, p, *range, span),
            Rvalue::View(p) => self.slice(body, p, None, span),
            Rvalue::Unary(op, id) => {
                let arg = self.load(body, *id);
                match op.as_str() {
                    "not" => self.reg(format!("xor i1 {arg}, true")),
                    "~" => self.reg(format!("xor {ty} {arg}, -1")),
                    "-" if matches!(out, Ty::Float(_)) => self.reg(format!("fneg {ty} {arg}")),
                    "-" => self.arithmetic(out, "-", "0", &arg, span)?,
                    _ => bail!("unlowered unary operation '{op}'"),
                }
            }
            Rvalue::Binary(op, a, b) => {
                let left = self.load(body, *a);
                let right = self.load(body, *b);
                self.arithmetic(body.ty(*a), op, &left, &right, span)?
            }
            Rvalue::Function(name) => self.function_pointer(name, out),
            Rvalue::Indirect(id, args) => {
                let target = self.load(body, *id);
                let params = args
                    .iter()
                    .map(|&id| {
                        let ty = body.ty(id);
                        format!(
                            "{} {}{}",
                            self.ty(ty),
                            self.extension(ty),
                            self.load(body, id)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                self.pointer_call(&target, &params, out)
            }
            Rvalue::InvokeEnv(name, args) | Rvalue::Call(name, args) => {
                let target = format!("@tep.{name}");
                let args = args
                    .iter()
                    .map(|id| format!("{} {}", self.ty(body.ty(*id)), self.load(body, *id)))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.reg(format!("call {ty} {target}({args})"))
            }
            Rvalue::Builtin(builtin, args) => self.builtin(body, out, builtin, args, span)?,
            _ => bail!("unlowered operation {value:?}"),
        })
    }
    fn emit_vtable(&mut self, trait_name: &str, owner: &Ty, methods: &[String]) -> String {
        let label = match owner {
            Ty::Adt(n, args) if args.is_empty() => n.clone(),
            _ => owner
                .to_string()
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect(),
        };
        let table = format!("@tep.vtable.{trait_name}.{label}");
        let drop_fn = self.drop_name(owner);
        let mut entries = vec![format!("ptr {drop_fn}")];
        entries.extend(methods.iter().map(|n| format!("ptr @tep.{n}")));
        self.decls.insert(format!(
            "{table} = private constant [{} x ptr] [{}]",
            entries.len(),
            entries.join(", ")
        ));
        table
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Artifact, compile};
    use std::process::Command;
    use tep_compiler::{Config, check, interpreter::interpret};
    use tep_frontend::parser::frontend;

    fn run_native(src: &str, expect: &str, check_oracle: bool) {
        let mut sources = Sources::default();
        sources.add("wave1.tep", src);
        let (module, errors) = frontend(&sources[0]);
        assert!(errors.is_empty(), "{errors:?}");
        let program = check(module, Config::default()).unwrap();
        if check_oracle {
            let out = interpret(&program, 200_000).unwrap();
            assert_eq!(out.stdout, expect, "{src}");
            assert_eq!(out.allocations, out.frees, "oracle leak in {src}");
        }
        let ir = llvm_ir(&program, &sources).unwrap();
        for profile in ["dev", "release"] {
            let dir = tempfile::tempdir().unwrap();
            let bin = dir.path().join("wave1");
            compile(&ir, &bin, Artifact::Executable, profile).unwrap();
            let child = Command::new(bin).env_clear().output().unwrap();
            assert!(
                child.status.success(),
                "{profile} failed: {}\n{ir}",
                String::from_utf8_lossy(&child.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&child.stdout),
                expect,
                "{profile} {src}"
            );
        }
    }

    #[test]
    fn wave1_native_features() {
        run_native(
            r#"trait Shape:
    fn area(&self) -> f64
trait Sink:
    fn write_bytes(&mut self, data: &[u8]) -> usize
    fn label(&self, tag: &str) -> usize
struct Rect:
    w: f64
    h: f64
impl Drop for Rect:
    fn drop(&mut self):
        print("drop-rect")
impl Shape for Rect:
    fn area(&self) -> f64:
        return self.w * self.h
struct Unit:
    n: f64
impl Shape for Unit:
    fn area(&self) -> f64:
        return self.n
struct Counting:
    total: usize
impl Sink for Counting:
    fn write_bytes(&mut self, data: &[u8]) -> usize:
        self.total += data.len()
        return data.len()
    fn label(&self, tag: &str) -> usize:
        return tag.len() + self.total
fn show(s: &dyn Shape):
    print(s.area())
fn feed(s: &mut dyn Sink, buf: &[u8]) -> usize:
    return s.write_bytes(buf) + s.label("ok")
fn main():
    let b: Box[dyn Shape] = Box.new(Rect(w=3.0, h=4.0))
    show(&b)
    let u = Box.new(Unit(n=5.0))
    let ub: Box[dyn Shape] = u
    var items: Vec[Box[dyn Shape]] = []
    items.push(b)
    items.push(ub)
    for item in items.iter():
        print(item.area())
    var c = Counting(total=0)
    let buf: [u8; 3] = [1, 2, 3]
    print(feed(&mut c, &buf))
    var cur = VecIntoIter.new([String.from("a"), String.from("b"), String.from("c")])
    print(cur.len())
    print(cur.next().expect("first"))
    print(cur.next_back().expect("last"))
    print(cur.len())
    drop(cur)
    print(String.from_utf8([240, 159, 144, 141]).expect("snake"))
    print(String.from_utf8([0xC0, 0xAF]).is_err())
    print(String.from_utf8([0xED, 0xA0, 0x80]).is_err())
    print(String.from_utf8([0xE2, 0x82]).is_err())
"#,
            "12\n12\n5\n8\n3\na\nc\n1\n🐍\ntrue\ntrue\ntrue\ndrop-rect\n",
            true,
        );

        run_native(
            r#"import core.ptr
import std.fs
fn main():
    var v: Vec[i32] = [10, 20, 30]
    let p = v.as_mut_ptr()
    unsafe:
        let second = ptr.add(p, 1)
        print(ptr.read(second))
        ptr.write(second, 99)
        print(v[1])
    let n: *const i32 = ptr.null()
    let nm: *mut i32 = ptr.null_mut()
    let x = 7
    let rx = ptr.from_ref(&x)
    unsafe:
        print(ptr.read(rx))
    var y = 11
    let ry = ptr.from_mut(&mut y)
    unsafe:
        ptr.write(ry, 22)
    print(y)
    let z: *const i32 = ptr.from_addr(0)
    print(n.is_null() and nm.is_null() and z.is_null())
    match fs.read_text("/__tep_wave1_missing_file__"):
        case Ok(_):
            print("unexpected")
        case Err(err):
            print(err.is_not_found())
            print(err.code())
            print(err.is_already_exists())
            print(err.is_timed_out())
            print(err.is_would_block())
            print(err.is_permission_denied())
"#,
            "20\n99\n7\n22\ntrue\ntrue\n2\nfalse\nfalse\nfalse\nfalse\n",
            false,
        );

        // Verify multi-level raw pointer C header generation.
        let mut sources = Sources::default();
        sources.add(
            "hdr.tep",
            r#"@repr(C)
struct Handle:
    id: i32
@export("open_handle")
pub extern "C" fn open_handle(out: *mut *mut Handle, flags: *const *const i32) -> i32:
    return 0
"#,
        );
        let (module, errors) = frontend(&sources[0]);
        assert!(errors.is_empty(), "{errors:?}");
        let program = check(
            module,
            Config {
                executable: false,
                ..Config::default()
            },
        )
        .unwrap();
        let hdr = program.world.header();
        assert!(hdr.contains("struct Handle ** out"), "{hdr}");
        assert!(hdr.contains("const int32_t * const * flags"), "{hdr}");
        let ir = llvm_ir(&program, &sources).unwrap();
        assert!(
            ir.contains("define i32 @open_handle(ptr %arg0, ptr %arg1)"),
            "{ir}"
        );
    }
}
