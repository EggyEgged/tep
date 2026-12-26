//! Fallible intrinsics produce ordinary core Option values. Invalid operands must
//! never reach an LLVM divide or an out-of-bounds load, even on the None path.
use super::*;
use anyhow::Context;

impl Emitter<'_> {
    pub(super) fn optional(&mut self, item: &Ty, present: &str, payload: &str) -> String {
        let option = self.ty(&Ty::option(item.clone()));
        let ty = self.ty(item);
        let tag = self.reg(format!("zext i1 {present} to i8"));
        let value = self.reg(format!("insertvalue {option} zeroinitializer, i8 {tag}, 0"));
        self.reg(format!(
            "insertvalue {option} {value}, {ty} {payload}, 2, 0"
        ))
    }
    pub(super) fn overflow(
        &mut self,
        ty: &str,
        sign: &str,
        op: &str,
        a: &str,
        b: &str,
    ) -> (String, String) {
        let intr = format!("@llvm.{sign}{op}.with.overflow.{ty}");
        let pair = format!("{{ {ty}, i1 }}");
        self.declare(format!("{pair} {intr}({ty}, {ty})"));
        let both = self.reg(format!("call {pair} {intr}({ty} {a}, {ty} {b})"));
        (
            self.reg(format!("extractvalue {pair} {both}, 0")),
            self.reg(format!("extractvalue {pair} {both}, 1")),
        )
    }
    pub(super) fn checked(&mut self, t: &Ty, op: &str, a: &str, b: &str) -> Result<String> {
        let Ty::Int(n) = t else {
            bail!("checked arithmetic requires an integer")
        };
        let sign = if n.signed { "s" } else { "u" };
        let ty = self.ty(t);
        let (result, bad) = if matches!(op, "div" | "rem") {
            let mut bad = self.reg(format!("icmp eq {ty} {b}, 0"));
            if n.signed {
                let min = n.min_bits(self.ptr_width());
                let x = self.reg(format!("icmp eq {ty} {a}, {min}"));
                let y = self.reg(format!("icmp eq {ty} {b}, -1"));
                let extreme = self.reg(format!("and i1 {x}, {y}"));
                bad = self.reg(format!("or i1 {bad}, {extreme}"));
            }
            let divisor = self.reg(format!("select i1 {bad}, {ty} 1, {ty} {b}"));
            (self.reg(format!("{sign}{op} {ty} {a}, {divisor}")), bad)
        } else {
            self.overflow(&ty, sign, op, a, b)
        };
        let ok = self.reg(format!("xor i1 {bad}, true"));
        Ok(self.optional(t, &ok, &result))
    }
    // The caller has checked the extent separately. Never dereference the
    // one-past-the-end pointer, even for a zero-length string.
    fn boundary(&mut self, ptr: &str, len: &str, pos: &str) -> String {
        let word = self.word();
        let id = self.id();
        let inside = self.reg(format!("icmp ult {word} {pos}, {len}"));
        self.line(format!(
            "  br i1 {inside}, label %byte{id}, label %skip{id}"
        ));
        self.line(format!("byte{id}:"));
        let at = self.reg(format!("getelementptr i8, ptr {ptr}, {word} {pos}"));
        let byte = self.reg(format!("load i8, ptr {at}"));
        let top = self.reg(format!("and i8 {byte}, 192"));
        let start = self.reg(format!("icmp ne i8 {top}, 128"));
        self.line(format!("  br label %tested{id}"));
        self.line(format!("skip{id}:"));
        self.line(format!("  br label %tested{id}"));
        self.line(format!("tested{id}:"));
        self.reg(format!(
            "phi i1 [ true, %skip{id} ], [ {start}, %byte{id} ]"
        ))
    }
    pub(super) fn get(
        &mut self,
        body: &Body,
        out: &Ty,
        args: &[Local],
        view: &str,
    ) -> Result<String> {
        let word = self.word();
        let Ty::Adt(_, fields) = out else {
            bail!("expected Option output")
        };
        let Ty::Ref(_, seq) = body.ty(args[0]) else {
            bail!("expected a borrowed view")
        };
        let elem = if **seq == Ty::Str {
            "i8".into()
        } else {
            self.ty(seq.sequence_item().context("expected a slice")?)
        };
        let (ptr, len) = self.view(view);
        let lo = self.load(body, args[1]);
        let (ok, count) = if let Some(&end) = args.get(2) {
            let hi = self.load(body, end);
            let ordered = self.reg(format!("icmp ule {word} {lo}, {hi}"));
            let fits = self.reg(format!("icmp ule {word} {hi}, {len}"));
            let mut ok = self.reg(format!("and i1 {ordered}, {fits}"));
            if **seq == Ty::Str {
                for pos in [&lo, &hi] {
                    let valid = self.boundary(&ptr, &len, pos);
                    ok = self.reg(format!("and i1 {ok}, {valid}"));
                }
            }
            let extent = self.reg(format!("sub {word} {hi}, {lo}"));
            (ok, Some(extent))
        } else {
            (self.reg(format!("icmp ult {word} {lo}, {len}")), None)
        };
        let offset = self.reg(format!("select i1 {ok}, {word} {lo}, {word} 0"));
        let at = self.reg(format!("getelementptr {elem}, ptr {ptr}, {word} {offset}"));
        let value = if let Some(count) = count {
            let size = self.reg(format!("select i1 {ok}, {word} {count}, {word} 0"));
            self.pair(&at, &size)
        } else {
            at
        };
        Ok(self.optional(&fields[0], &ok, &value))
    }
}

impl Emitter<'_> {
    pub(super) fn fallible_conversion(
        &mut self,
        from: &Ty,
        out: &Ty,
        value: &str,
    ) -> Result<String> {
        let Ty::Adt(result, fields) = out else {
            bail!("expected an outcome")
        };
        let target = &fields[0];
        let src = self.ty(from);
        if *target == Ty::Char {
            let in_range = self.reg(format!("icmp ule i32 {value}, 1114111"));
            let shifted = self.reg(format!("sub i32 {value}, 55296"));
            let scalar = self.reg(format!("icmp uge i32 {shifted}, 2048"));
            let ok = self.reg(format!("and i1 {in_range}, {scalar}"));
            return Ok(self.optional(target, &ok, value));
        }
        if let Ty::Float(_) = from {
            // fptosi already truncates toward zero. In f64 the exact input
            // interval is (-2^31 - 1, 2^31). In f32 there is no representable
            // number between -2^31 - 1 and -2^31, so include -2^31 directly.
            let low = if src == "float" {
                self.reg(format!("fcmp oge float {value}, -2147483648.0"))
            } else {
                self.reg(format!("fcmp ogt double {value}, -2147483649.0"))
            };
            let high = self.reg(format!("fcmp olt {src} {value}, 2147483648.0"));
            let ok = self.reg(format!("and i1 {low}, {high}"));
            // Ordered comparisons exclude NaNs, infinities and unrepresentable
            // values. LLVM fptosi must only see a representable input.
            let safe = self.reg(format!("select i1 {ok}, {src} {value}, {src} 0.0"));
            let n = self.reg(format!("fptosi {src} {safe} to i32"));
            return Ok(self.optional(target, &ok, &n));
        }
        let (Ty::Int(a), Ty::Int(b), "Result") = (from, target, result.as_str()) else {
            bail!("invalid checked conversion");
        };
        // One extra sign bit represents the union of i128 and u128 exactly.
        let extension = if a.signed { "sext" } else { "zext" };
        let wide = self.reg(format!("{extension} {src} {value} to i129"));
        let min = if b.signed {
            format!("-{}", b.min_bits(self.ptr_width()))
        } else {
            "0".into()
        };
        let max = (*b).max(self.ptr_width());
        let low = self.reg(format!("icmp slt i129 {wide}, {min}"));
        let high = self.reg(format!("icmp sgt i129 {wide}, {max}"));
        let bad = self.reg(format!("or i1 {low}, {high}"));
        let tag = self.reg(format!("zext i1 {bad} to i8"));
        let ty = self.ty(out);
        let dst = self.ty(target);
        let converted = self.convert(from, target, value)?;
        // Err(RangeError.OutsideRange) has the zero-initialized error payload.
        let tagged = self.reg(format!("insertvalue {ty} zeroinitializer, i8 {tag}, 0"));
        Ok(self.reg(format!(
            "insertvalue {ty} {tagged}, {dst} {converted}, 1, 0"
        )))
    }
}
