use super::*;
fn extension(t: &Ty) -> &'static str {
    if let Ty::Int(i) = t
        && matches!(i.bits, 8 | 16)
    {
        if i.signed { "signext " } else { "zeroext " }
    } else {
        ""
    }
}
impl Emitter<'_> {
    // Use tiny thunks so the native convention inside the graph stays independent
    // of System V integer argument extension and C's void result.
    pub(super) fn bridges(&mut self) {
        for (name, sig) in &self.program.world.functions {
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
                self.line(format!("define {ret} @{symbol}({cargs}) {{"));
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
