use super::*;
pub(super) fn extension(t: &Ty) -> &'static str {
    if let Ty::Int(i) = t
        && matches!(i.bits, 8 | 16)
    {
        if i.signed { "signext " } else { "zeroext " }
    } else {
        ""
    }
}
impl Emitter<'_> {
    // Function pointers share a uniform ABI even when stored in an aggregate,
    // passed through a generic helper, or returned by an imported function.
    // Adapt address-taken tep functions with ABI-sensitive signatures.
    pub(super) fn function_pointer(&mut self, name: &str, ty: &Ty) -> String {
        let Ty::Fn(args, out) = ty else {
            unreachable!("function pointer type")
        };
        if **out != Ty::Unit
            && extension(out).is_empty()
            && args.iter().all(|t| extension(t).is_empty())
        {
            return format!("@tep.{name}");
        }
        let target = format!("@tep.callback.{name}");
        let params = args
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} {}%a{i}", self.ty(t), extension(t)))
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
            (format!("{}{ret}", extension(out)), format!("ret {ret} %r"))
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
                extension(out),
                self.ty(out)
            ))
        }
    }

    // Use tiny thunks so the native convention inside the graph stays independent
    // of System V integer argument extension and C's void result.
    pub(super) fn bridges(&mut self) {
        for (name, sig) in &self.program.world.functions {
            if let Some(symbol) = self
                .program
                .world
                .items
                .get(name)
                .and_then(|i| i.attr("interrupt"))
            {
                // The no-error-code x86 interrupt frame is consumed by iretq.
                self.line(format!(
                    "define x86_intrcc void @{symbol}(ptr byval([5 x i64]) %frame){} {{",
                    self.section(name)
                ));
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
                .map(|(i, t)| format!("{} {}%arg{i}", self.ty(t), extension(t)))
                .collect::<Vec<_>>()
                .join(", ");
            let native = self.ty(&sig.output);
            let unit = sig.output == Ty::Unit;
            let ret = if unit {
                "void".into()
            } else {
                format!("{}{native}", extension(&sig.output))
            };
            if sig.import.is_some() {
                if self.program.world.items[name].attr("variadic").is_some() {
                    self.declare(format!("{ret} @{symbol}({cargs}, ...)"));
                    continue;
                }
                self.declare(format!("{ret} @{symbol}({cargs})"));
                self.line(format!("define internal {native} @tep.{name}({args}) {{"));
                if unit {
                    self.line(format!("  call void @{symbol}({cargs})"));
                    self.line("  ret {} zeroinitializer")
                } else {
                    self.line(format!("  %result = call {ret} @{symbol}({cargs})"));
                    self.line(format!("  ret {native} %result"))
                }
            } else {
                self.line(format!(
                    "define {ret} @{symbol}({cargs}){} {{",
                    self.section(name)
                ));
                self.line(format!("  %result = call {native} @tep.{name}({args})"));
                if unit {
                    self.line("  ret void")
                } else {
                    self.line(format!("  ret {native} %result"))
                }
            }
            self.line("}")
        }
    }
}
