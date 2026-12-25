use super::*;
impl Emitter<'_> {
    pub(super) fn arithmetic(
        &mut self,
        t: &Ty,
        op: &str,
        a: &str,
        b: &str,
        span: Span,
    ) -> Result<String> {
        let int_result = self.runtime_result("i32");
        let word = self.word();
        let ty = self.ty(t);
        if matches!(t, Ty::Float(_)) {
            let code = match op {
                "+" => "fadd",
                "-" => "fsub",
                "*" => "fmul",
                "/" => "fdiv",
                "==" => "fcmp oeq",
                "!=" => "fcmp une",
                "<" => "fcmp olt",
                ">" => "fcmp ogt",
                "<=" => "fcmp ole",
                ">=" => "fcmp oge",
                _ => bail!("invalid float operation {op}"),
            };
            return Ok(self.reg(format!("{code} {ty} {a}, {b}")));
        }
        if *t == Ty::text() {
            let (ap, an) = self.view(a);
            let (bp, bn) = self.view(b);
            self.declare(format!(
                "{int_result} @tep_rt_equal(ptr, {word}, ptr, {word})"
            ));
            let eq = self.reg(format!(
                "call {int_result} @tep_rt_equal(ptr {ap}, {word} {an}, ptr {bp}, {word} {bn})"
            ));
            let pred = if op == "==" { "ne" } else { "eq" };
            return Ok(self.reg(format!("icmp {pred} i32 {eq}, 0")));
        }
        let signed = matches!(t,Ty::Int(n) if n.signed);
        let sign = if signed { "s" } else { "u" };
        match op {
            "+" | "-" | "*" => {
                let instr = match op {
                    "+" => "add",
                    "-" => "sub",
                    _ => "mul",
                };
                let (result, bad) = self.overflow(&ty, sign, instr, a, b);
                self.guard(&bad, span, "integer overflow");
                Ok(result)
            }
            "/" | "%" => {
                let zero = self.reg(format!("icmp eq {ty} {b}, 0"));
                self.guard(&zero, span, "division by zero");
                if let Ty::Int(i) = t
                    && i.signed
                {
                    let min = i.min_bits(self.ptr_width());
                    let x = self.reg(format!("icmp eq {ty} {a}, {min}"));
                    let y = self.reg(format!("icmp eq {ty} {b}, -1"));
                    let bad = self.reg(format!("and i1 {x}, {y}"));
                    self.guard(&bad, span, "integer overflow");
                }
                let instr = if op == "/" { "div" } else { "rem" };
                Ok(self.reg(format!("{sign}{instr} {ty} {a}, {b}")))
            }
            "<<" | ">>" => {
                let Ty::Int(i) = t else {
                    bail!("invalid shift type")
                };
                let width = i.width(self.ptr_width());
                let bad = self.reg(format!("icmp uge i32 {b}, {width}"));
                self.guard(&bad, span, "shift count out of range");
                let n = if width == 32 {
                    b.to_owned()
                } else {
                    let cast = if width < 32 { "trunc" } else { "zext" };
                    self.reg(format!("{cast} i32 {b} to {ty}"))
                };
                let instr = if op == "<<" {
                    "shl"
                } else if signed {
                    "ashr"
                } else {
                    "lshr"
                };
                Ok(self.reg(format!("{instr} {ty} {a}, {n}")))
            }
            _ => {
                let instr = match op {
                    "&" => "and".into(),
                    "|" => "or".into(),
                    "^" => "xor".into(),
                    "==" => "icmp eq".into(),
                    "!=" => "icmp ne".into(),
                    "<" => format!("icmp {sign}lt"),
                    ">" => format!("icmp {sign}gt"),
                    "<=" => format!("icmp {sign}le"),
                    ">=" => format!("icmp {sign}ge"),
                    _ => bail!("invalid integer operation {op}"),
                };
                Ok(self.reg(format!("{instr} {ty} {a}, {b}")))
            }
        }
    }
}
impl Emitter<'_> {
    pub(super) fn convert(&mut self, from: &Ty, to: &Ty, value: &str) -> Result<String> {
        let src = self.ty(from);
        let dst = self.ty(to);
        if src == dst {
            return Ok(value.into());
        }
        let op = match (from, to) {
            (Ty::Int(a), Ty::Int(b)) => {
                if a.width(self.ptr_width()) > b.width(self.ptr_width()) {
                    "trunc"
                } else if a.signed {
                    "sext"
                } else {
                    "zext"
                }
            }
            (Ty::Int(a), Ty::Float(_)) => {
                if a.signed {
                    "sitofp"
                } else {
                    "uitofp"
                }
            }
            (Ty::Float(_), Ty::Float(_)) => "fpext",
            _ => bail!("unsupported conversion from {from} to {to}"),
        };
        Ok(self.reg(format!("{op} {src} {value} to {dst}")))
    }
    pub(super) fn saturating(&mut self, t: &Ty, op: &str, a: &str, b: &str) -> Result<String> {
        let Ty::Int(n) = t else {
            bail!("saturation on non-integer")
        };
        let ty = self.ty(t);
        let sign = if n.signed { "s" } else { "u" };
        let (result, bad) = self.overflow(&ty, sign, op, a, b);
        let max = (*n).max(self.ptr_width());
        let min = n.min_bits(self.ptr_width());
        let fallback = if n.signed {
            let sign_source = if op == "mul" {
                self.reg(format!("xor {ty} {a}, {b}"))
            } else {
                a.into()
            };
            let negative = self.reg(format!("icmp slt {ty} {sign_source}, 0"));
            self.reg(format!("select i1 {negative}, {ty} {min}, {ty} {max}"))
        } else if op == "sub" {
            "0".into()
        } else {
            max.to_string()
        };
        Ok(self.reg(format!("select i1 {bad}, {ty} {fallback}, {ty} {result}")))
    }
}
