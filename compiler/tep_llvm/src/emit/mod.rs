mod alloc;
mod arithmetic;
mod checked;
mod cleanup;
mod data;
mod ffi;
mod runtime;
use crate::HOST;
use anyhow::{Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use tep_compiler::{mir::*, types::*};
use tep_frontend::{Sources, Span};

pub fn llvm_ir(program: &Program, sources: &Sources) -> Result<String> {
    emit_entry(
        program,
        sources,
        program.world.config.executable.then_some("main"),
    )
}
pub fn emit_entry(program: &Program, sources: &Sources, entry: Option<&str>) -> Result<String> {
    let mut emitter = Emitter {
        program,
        sources,
        strings: BTreeMap::new(),
        decls: BTreeSet::new(),
        code: String::new(),
        scratch: String::new(),
        next: 0,
        drops: BTreeMap::new(),
    };
    for body in program.functions.values() {
        emitter.function(body)?;
    }
    emitter.emit_drops();
    emitter.bridges();
    if let Some(entry) = entry {
        emitter.line("define i32 @main(i32 %argc, ptr %argv) {");
        if emitter.decls.contains("declare i32 @tep_rt_args(ptr)") {
            emitter.declare("void @tep_rt_set_args(i32, ptr)");
            emitter.line("  call void @tep_rt_set_args(i32 %argc, ptr %argv)");
        }
        let output = &program.world.functions[entry].output;
        if output.is_adt("Result") {
            let ty = emitter.ty(output);
            emitter.declare("void @tep_rt_io_error(i32, i32)");
            emitter.line(format!("  %result = call {ty} @tep.{entry}()"));
            emitter.line(format!("  %tag = extractvalue {ty} %result, 0"));
            emitter.line("  %ok = icmp eq i8 %tag, 0");
            emitter.line("  br i1 %ok, label %success, label %failure");
            emitter.line("success:\n  ret i32 0\nfailure:");
            emitter.line(format!("  %err = extractvalue {ty} %result, 2, 0"));
            emitter.line("  call void @tep_rt_io_error(i32 1, i32 %err)");
            emitter.line("  ret i32 1");
        } else if *output == Ty::Unit {
            emitter.line(format!("  call {{}} @tep.{entry}()"));
            emitter.line("  ret i32 0");
        } else {
            emitter.line(format!("  %status = call i32 @tep.{entry}()"));
            emitter.line("  ret i32 %status");
        }
        emitter.line("}");
    }
    let mut ir = format!("; tep native module\ntarget triple = \"{HOST}\"\n");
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
    Ok(ir)
}

struct Emitter<'a> {
    program: &'a Program,
    sources: &'a Sources,
    strings: BTreeMap<String, usize>,
    decls: BTreeSet<String>,
    code: String,
    scratch: String,
    next: usize,
    drops: BTreeMap<Ty, usize>,
}
impl Emitter<'_> {
    fn line(&mut self, s: impl AsRef<str>) {
        self.code.push_str(s.as_ref());
        self.code.push('\n');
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
    fn ty(&self, t: &Ty) -> String {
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
            Ty::Adt(n, _) if n == "Box" => "ptr".into(),
            Ty::Adt(..) if t.is_buffer() => "{ ptr, i64, i64 }".into(),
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
        self.line(format!(
            "define {linkage} {output} @tep.{}({params}) {{",
            body.name
        ));
        self.line("entry:");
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
        let stack = self.code.len();
        self.line("  br label %bb0");
        let reachable = body.reachable();
        for (id, block) in body.blocks.iter().enumerate() {
            if !reachable[id] {
                continue;
            }
            self.line(format!("bb{id}:"));
            for inst in &block.stmts {
                match &inst.kind {
                    Op::Set(dst, value) => {
                        let ty = self.program.world.place_ty(body, dst);
                        let rhs = self.rvalue(body, &ty, value, inst.span)?;
                        let address = self.address(body, dst);
                        self.line(format!("  store {} {rhs}, ptr {address}", self.ty(&ty)));
                    }
                    Op::Bounds(p, i) => {
                        let (_, len) = self.sequence(body, p);
                        let index = self.load(body, *i);
                        let size = self.ty(&Ty::USIZE);
                        let bad = self.reg(format!("icmp uge {size} {index}, {len}"));
                        self.guard(&bad, inst.span, "index out of bounds");
                    }
                    Op::Flag(flag, value) => {
                        self.line(format!("  store i1 {value}, ptr %flag{flag}"))
                    }
                    Op::Destroy(p, flag) => self.destroy(body, p, *flag),
                    Op::End(_) | Op::Reserve(_) | Op::Release(_) => {}
                }
            }
            match block.term {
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
        self.code.insert_str(stack, &self.scratch);
        self.scratch.clear();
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
                let table = format!("@tep.vtable.{name}.{owner}");
                let entries = methods
                    .iter()
                    .map(|n| format!("ptr @tep.{n}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.decls.insert(format!(
                    "{table} = private constant [{} x ptr] [{entries}]",
                    methods.len()
                ));
                let ptr = self.address(body, p);
                let first = self.reg(format!("insertvalue {ty} zeroinitializer, ptr {ptr}, 0"));
                self.reg(format!("insertvalue {ty} {first}, ptr {table}, 1"))
            }
            Rvalue::Virtual(index, args) => {
                let pair = self.load(body, args[0]);
                let data = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 0"));
                let table = self.reg(format!("extractvalue {{ ptr, ptr }} {pair}, 1"));
                let slot = self.reg(format!("getelementptr ptr, ptr {table}, i64 {index}"));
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
            Rvalue::Function(name) => format!("@tep.{name}"),
            Rvalue::InvokeEnv(_, args) | Rvalue::Call(_, args) | Rvalue::Indirect(_, args) => {
                let target = match value {
                    Rvalue::InvokeEnv(name, _) | Rvalue::Call(name, _) => format!("@tep.{name}"),
                    Rvalue::Indirect(id, _) => self.load(body, *id),
                    _ => unreachable!(),
                };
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
}
