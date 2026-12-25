use super::*;
impl Emitter<'_> {
    pub(super) fn extension(&self, t: &Ty) -> &'static str {
        if let Ty::Int(i) = t {
            self.program
                .world
                .config
                .target
                .c_extension(i.width(self.ptr_width()), i.signed)
        } else {
            ""
        }
    }
    // Private runtime signatures use uint8_t, signed/unsigned 32-bit
    // words, larger scalars and pointers. Only the first two may need
    // ABI extension. Keep declaration and call site attributes identical.
    pub(super) fn runtime_arg<'t>(&self, ty: &'t str) -> &'t str {
        match ty {
            "i8" if self.extension(&Ty::U8) == "zeroext " => "i8 zeroext",
            "i32" if self.extension(&Ty::I32) == "signext " => "i32 signext",
            _ => ty,
        }
    }

    pub(super) fn runtime_result<'t>(&self, ty: &'t str) -> &'t str {
        match ty {
            "i8" if self.extension(&Ty::U8) == "zeroext " => "zeroext i8",
            "i32" if self.extension(&Ty::I32) == "signext " => "signext i32",
            _ => ty,
        }
    }
    // Function pointers share a uniform ABI even when stored in an aggregate,
    // passed through a generic helper, or returned by an imported function.
    // Adapt address-taken tep functions with ABI-sensitive signatures.
    pub(super) fn function_pointer(&mut self, name: &str, ty: &Ty) -> String {
        let Ty::Fn(args, out) = ty else {
            unreachable!("function pointer type")
        };
        if **out != Ty::Unit
            && self.extension(out).is_empty()
            && args.iter().all(|t| self.extension(t).is_empty())
        {
            return format!("@tep.{name}");
        }
        let target = format!("@tep.callback.{name}");
        let params = args
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} {}%a{i}", self.ty(t), self.extension(t)))
            .collect::<Vec<_>>()
            .join(", ");
        let native = args
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} %a{i}", self.ty(t)))
            .collect::<Vec<_>>()
            .join(", ");
        let ret = self.ty(out);
        let (result, finish) = if **out == Ty::Unit {
            ("void".to_owned(), "ret void".to_owned())
        } else {
            (
                format!("{}{ret}", self.extension(out)),
                format!("ret {ret} %r"),
            )
        };
        self.decls.insert(format!("define internal {result} {target}({params}){} {{\n  %r = call {ret} @tep.{name}({native})\n  {finish}\n}}",self.attributes));
        target
    }

    pub(super) fn pointer_call(&mut self, target: &str, params: &str, out: &Ty) -> String {
        if *out == Ty::Unit {
            self.line(format!("  call void {target}({params})"));
            "zeroinitializer".to_owned()
        } else {
            self.reg(format!(
                "call {}{} {target}({params})",
                self.extension(out),
                self.ty(out)
            ))
        }
    }

    // Use tiny thunks so the native convention inside the graph stays independent
    // of target-specific integer extension and C's void result.
    pub(super) fn bridges(&mut self) -> Result<()> {
        let target = self.program.world.config.target;
        for (name, sig) in &self.program.world.functions {
            if let Some(symbol) = self
                .program
                .world
                .items
                .get(name)
                .and_then(|i| i.attr("interrupt"))
            {
                // The x86 gate pushes a no-error-code frame. Cortex-M uses
                // exception return via LR. RISC-V uses a machine-mode trap.
                let header = match (target.os, target.arch) {
                    ("none", "x86_64") => {
                        format!("x86_intrcc void @{symbol}(ptr byval([5 x i64]) %frame)")
                    }
                    ("none", "arm") => {
                        format!(r#"void @{symbol}() alignstack(8) "interrupt"="IRQ""#)
                    }
                    ("none", "riscv64") => format!(r#"void @{symbol}() "interrupt"="machine""#),
                    _ => bail!("unsupported interrupt convention for {}", target.triple),
                };
                self.line(format!("define {header}{} {{", self.section(name)));
                self.line(format!("  call {{}} @tep.{name}()"));
                self.line("  ret void");
                self.line("}");
                continue;
            }
            let Some(symbol) = sig.export.as_ref().or(sig.import.as_ref()) else {
                continue;
            };
            let args = sig
                .args
                .iter()
                .enumerate()
                .map(|(i, t)| format!("{} %arg{i}", self.ty(t)))
                .collect::<Vec<_>>()
                .join(", ");
            let cargs = sig
                .args
                .iter()
                .enumerate()
                .map(|(i, t)| format!("{} {}%arg{i}", self.ty(t), self.extension(t)))
                .collect::<Vec<_>>()
                .join(", ");
            let native = self.ty(&sig.output);
            let unit = sig.output == Ty::Unit;
            let ret = if unit {
                "void".into()
            } else {
                format!("{}{native}", self.extension(&sig.output))
            };
            if sig.import.is_some() {
                if self.program.world.items[name].attr("variadic").is_some() {
                    self.declare(format!("{ret} @{symbol}({cargs}, ...)"));
                    continue;
                }
                // Explicit browser imports may remain unresolved at link time.
                // Missing runtime capabilities must still be link errors.
                let import = if target.os == "unknown" && target.arch == "wasm32" {
                    format!(r#" "wasm-import-module"="env" "wasm-import-name"="{symbol}""#)
                } else {
                    String::new()
                };
                self.declare(format!("{ret} @{symbol}({cargs}){import}"));
                self.line(format!("define internal {native} @tep.{name}({args}) {{"));
                if unit {
                    self.line(format!("  call void @{symbol}({cargs})"));
                    self.line("  ret {} zeroinitializer")
                } else {
                    self.line(format!("  %result = call {ret} @{symbol}({cargs})"));
                    self.line(format!("  ret {native} %result"))
                }
            } else {
                let visibility = if target.os == "windows" {
                    "dllexport "
                } else {
                    ""
                };
                let debug = self.debug_bridge(name, symbol);
                self.line(format!(
                    "define {visibility}{ret} @{symbol}({cargs}){}{debug} {{",
                    self.section(name)
                ));
                self.line(format!("  %result = call {native} @tep.{name}({args})"));
                if unit {
                    self.line("  ret void")
                } else {
                    self.line(format!("  ret {native} %result"))
                }
            }
            self.line("}");
            self.debug_instructions();
        }
        Ok(())
    }
}
