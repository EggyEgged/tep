use super::*;
use Constant as C;
use Value as V;

impl Machine<'_> {
    fn display(&self, at: Address, mut ty: &Ty, span: Span) -> DResult<String> {
        while let Ty::Ref(_, inner) = ty {
            ty = inner
        }
        let c = self.scalar(at, span)?;
        eval::display(ty, self.program.world.config.pointer_width, c)
            .map_err(|msg| failure(span, msg))
    }
    pub(super) fn text(&self, at: Address, span: Span) -> DResult<&str> {
        match self.scalar(at, span)? {
            C::Text(text) => Ok(text),
            _ => Err(failure(span, "expected a string")),
        }
    }
    fn append(&mut self, at: Address, s: &str, span: Span) -> DResult<()> {
        let addr = self.follow(at, span)?;
        self.access(&addr, true, None, span)?;
        if !self.grow(&addr, s.len(), 1, span)? {
            return Err(failure(span, "allocation failed"));
        }
        let V::Scalar(C::Text(target)) = self.slot(&addr, span)? else {
            return Err(failure(span, "expected a string buffer"));
        };
        target.push_str(s);
        Ok(())
    }
    pub(super) fn builtin(
        &mut self,
        f: Frame<'_>,
        out: &Ty,
        op: &Builtin,
        args: &[Local],
        span: Span,
    ) -> DResult<V> {
        if let Builtin::Host(symbol) = op {
            return Err(Diagnostic::unsupported(
                span,
                format!("interpreting hosted operation {symbol}"),
            ));
        }
        let arg = |i: usize| f.at(args[i]);
        let ty = f.body.ty(args[0]);
        let value = |i| self.scalar(arg(i), span);
        let number = |i| self.get(&arg(i), span)?.number(span);
        let unsupported = || Diagnostic::unsupported(span, format!("interpreting {op:?}"));
        let unit = V::Scalar(C::Unit);
        Ok(match op {
            Builtin::ParseFloat => match self.text(arg(0), span)?.parse::<f64>() {
                Ok(n) if n.is_finite() => V::variant(1, vec![V::Scalar(C::Float(n))]),
                _ => V::variant(0, vec![]),
            },
            Builtin::Math(op) => {
                let C::Float(x) = *value(0)? else {
                    return Err(unsupported());
                };
                let y = || match value(1)? {
                    C::Float(y) => Ok(*y),
                    _ => Err(unsupported()),
                };
                V::Scalar(C::Float(match op.as_str() {
                    "fabs" => x.abs(),
                    "fmin" => x.min(y()?),
                    "fmax" => x.max(y()?),
                    "pow" => x.powf(y()?),
                    "atan2" => x.atan2(y()?),
                    "hypot" => x.hypot(y()?),
                    "log" => x.ln(),
                    "floor" => x.floor(),
                    "ceil" => x.ceil(),
                    "round" => x.round(),
                    "trunc" => x.trunc(),
                    "sqrt" => x.sqrt(),
                    "cbrt" => x.cbrt(),
                    "exp" => x.exp(),
                    "log2" => x.log2(),
                    "log10" => x.log10(),
                    "sin" => x.sin(),
                    "cos" => x.cos(),
                    "tan" => x.tan(),
                    "asin" => x.asin(),
                    "acos" => x.acos(),
                    "atan" => x.atan(),
                    _ => return Err(unsupported()),
                }))
            }
            Builtin::Drop => unit, // drop elaboration emitted the Destroy first
            Builtin::Assert => {
                if value(0)? != &C::Bool(true) {
                    return Err(failure(span, "assertion failed"));
                }
                unit
            }
            Builtin::Panic => return Err(failure(span, self.text(arg(0), span)?)),
            Builtin::Print(stderr) => {
                let text = self.display(arg(0), ty, span)?;
                let stream = if *stderr {
                    &mut self.output.stderr
                } else {
                    &mut self.output.stdout
                };
                stream.push_str(&text);
                stream.push('\n');
                unit
            }
            Builtin::FormatAppend | Builtin::PushStr | Builtin::PushChar => {
                let text = self.display(arg(1), f.body.ty(args[1]), span)?;
                self.append(arg(0), &text, span)?;
                unit
            }
            Builtin::Replace | Builtin::Swap => {
                let V::Ref(at) = self.get(&arg(0), span)?.clone() else {
                    return Err(failure(span, "expected a reference"));
                };
                self.access(&at, true, None, span)?;
                let (source, other) = if *op == Builtin::Swap {
                    let V::Ref(b) = self.get(&arg(1), span)?.clone() else {
                        return Err(failure(span, "expected a reference"));
                    };
                    self.access(&b, true, None, span)?;
                    (std::mem::replace(self.slot(&b, span)?, V::Empty), Some(b))
                } else {
                    (self.read(&arg(1), f.body.ty(args[1]), span)?, None)
                };
                let old = std::mem::replace(self.slot(&at, span)?, source);
                if let Some(b) = other {
                    *self.slot(&b, span)? = old;
                    unit
                } else {
                    old
                }
            }
            Builtin::BoxNew => {
                let value = self.read(&arg(0), ty, span)?;
                self.owned(value)
            }
            Builtin::BufferNew => {
                let contents = if out.is_adt("String") {
                    V::Scalar(C::Text(String::new()))
                } else {
                    V::Fields(vec![])
                };
                let cap = number(0)?;
                let stride = self
                    .program
                    .world
                    .layout(out.sequence_item().unwrap_or(&Ty::U8), span)?
                    .size as usize;
                let owner = self.owned(contents);
                let V::Owner(id) = owner else { unreachable!() };
                if !self.grow(&Address::new(id), cap, stride, span)? {
                    return Err(failure(span, "allocation failed"));
                }
                owner
            }
            Builtin::BufferClone => {
                let at = self.follow(arg(0), span)?;
                self.owned(self.get(&at, span)?.clone())
            }
            Builtin::Capacity => {
                let at = self.follow(arg(0), span)?;
                V::Scalar(C::Int(self.capacity[&at.root] as u128))
            }
            Builtin::Reserve(fallible) => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let Ty::Ref(_, buffer) = ty else {
                    return Err(unsupported());
                };
                let stride = self
                    .program
                    .world
                    .layout(buffer.sequence_item().unwrap_or(&Ty::U8), span)?
                    .size as usize;
                let ok = self.grow(&at, number(1)?, stride, span)?;
                if !*fallible && !ok {
                    return Err(failure(span, "allocation failed"));
                }
                if !*fallible {
                    unit
                } else if ok {
                    V::variant(0, vec![unit])
                } else {
                    V::variant(1, vec![V::variant(0, vec![])])
                }
            }
            Builtin::Clear => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let Ty::Ref(_, buffer) = ty else {
                    return Err(unsupported());
                };
                let elem = buffer.sequence_item().unwrap();
                let (_, _, len) = self.sequence(at.clone(), span)?;
                for i in 0..len {
                    self.destroy(at.clone().field(i), elem, f.depth, span)?
                }
                *self.slot(&at, span)? = V::Fields(vec![]);
                unit
            }
            Builtin::TryPush | Builtin::Insert => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let len = self.sequence(at.clone(), span)?.2;
                let index = if *op == Builtin::Insert {
                    number(1)?
                } else {
                    len
                };
                if index > len {
                    return Err(failure(span, "index out of bounds"));
                }
                let id = *args.last().unwrap();
                let item = f.body.ty(id);
                let stride = self.program.world.layout(item, span)?.size as usize;
                let value = self.read(&f.at(id), item, span)?;
                if !self.grow(&at, 1, stride, span)? {
                    if *op == Builtin::Insert {
                        return Err(failure(span, "allocation failed"));
                    }
                    return Ok(V::variant(
                        1,
                        vec![V::Fields(vec![V::variant(0, vec![]), value])],
                    ));
                }
                let V::Fields(values) = self.slot(&at, span)? else {
                    return Err(unsupported());
                };
                values.insert(index, value);
                if *op == Builtin::TryPush {
                    V::variant(0, vec![unit])
                } else {
                    unit
                }
            }
            Builtin::Push => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let stride = self.program.world.layout(f.body.ty(args[1]), span)?.size as usize;
                if !self.grow(&at, 1, stride, span)? {
                    return Err(failure(span, "allocation failed"));
                }
                let v = self.read(&arg(1), f.body.ty(args[1]), span)?;
                let V::Fields(values) = self.slot(&at, span)? else {
                    return Err(failure(span, "invalid vector"));
                };
                values.push(v);
                unit
            }
            Builtin::IntoCursor => {
                let V::Owner(id) = self.read(&arg(0), ty, span)? else {
                    return Err(failure(span, "expected vector owner"));
                };
                if self.cursors.insert(id, 0).is_some() {
                    return Err(failure(span, "duplicate cursor"));
                }
                V::Owner(id)
            }
            Builtin::CursorNext => {
                let at = self.follow(arg(0), span)?;
                let index = *self
                    .cursors
                    .get(&at.root)
                    .ok_or_else(|| failure(span, "expected vector cursor"))?;
                let item = self.read(&at.clone().field(index), out, span)?;
                self.cursors.insert(at.root, index + 1);
                item
            }
            Builtin::Remove(_) | Builtin::Pop => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let index = if args.len() > 1 { number(1)? } else { 0 };
                let V::Fields(values) = self.slot(&at, span)? else {
                    return Err(failure(span, "invalid vector"));
                };
                if *op == Builtin::Pop {
                    match values.pop() {
                        Some(v) => V::variant(1, vec![v]),
                        None => V::variant(0, vec![]),
                    }
                } else if index >= values.len() {
                    return Err(failure(span, "index out of bounds"));
                } else if *op == Builtin::Remove(true) {
                    values.swap_remove(index)
                } else {
                    values.remove(index)
                }
            }
            Builtin::Split => {
                let pivot = number(1)?;
                let (base, start, len) = self.sequence(arg(0), span)?;
                if pivot > len {
                    return Err(failure(span, "slice split out of bounds"));
                }
                V::Fields(vec![
                    V::Slice(
                        self.loan(base.clone(), true, Some(start..start + pivot), span)?,
                        start,
                        pivot,
                    ),
                    V::Slice(
                        self.loan(base, true, Some(start + pivot..start + len), span)?,
                        start + pivot,
                        len - pivot,
                    ),
                ])
            }
            Builtin::Get | Builtin::GetRange => {
                let lo = number(1)?;
                let (base, start, n) = self.sequence(arg(0), span)?;
                let exclusive = matches!(ty, Ty::Ref(true, _));
                let result = if *op == Builtin::Get {
                    if !matches!(self.get(&base, span)?, V::Fields(_)) {
                        return Err(unsupported());
                    }
                    if lo < n {
                        Some(V::Ref(self.loan(
                            base.field(start + lo),
                            exclusive,
                            None,
                            span,
                        )?))
                    } else {
                        None
                    }
                } else {
                    let hi = number(2)?;
                    if *ty == Ty::text() {
                        let text = self.text(arg(0), span)?.get(lo..hi).map(str::to_owned);
                        text.map(|s| self.text_view(arg(0), s, span)).transpose()?
                    } else if lo <= hi && hi <= n {
                        let bounds = start + lo..start + hi;
                        let child = self.loan(base, exclusive, Some(bounds), span)?;
                        Some(V::Slice(child, start + lo, hi - lo))
                    } else {
                        None
                    }
                };
                if let Some(v) = result {
                    V::variant(1, vec![v])
                } else {
                    V::variant(0, vec![])
                }
            }
            Builtin::Checked(op) => {
                let operator = match op.as_str() {
                    "add" => "+",
                    "sub" => "-",
                    "mul" => "*",
                    "div" => "/",
                    "rem" => "%",
                    _ => return Err(unsupported()),
                };
                match eval::binary(ty, 64, operator, value(0)?, value(1)?) {
                    Ok(v) => V::variant(1, vec![V::Scalar(v)]),
                    Err("integer overflow" | "division by zero") => V::variant(0, vec![]),
                    Err(msg) => return Err(failure(span, msg)),
                }
            }
            Builtin::Wrapping(operation) | Builtin::Saturating(operation) => {
                let (Ty::Int(n), C::Int(a), C::Int(b)) = (ty, value(0)?, value(1)?) else {
                    return Err(unsupported());
                };
                let (sign, raw) = match operation.as_str() {
                    "add" => ("+", a.wrapping_add(*b)),
                    "sub" => ("-", a.wrapping_sub(*b)),
                    "mul" => ("*", a.wrapping_mul(*b)),
                    _ => return Err(unsupported()),
                };
                let bits = raw & n.mask(64);
                let negative = if !n.signed {
                    sign == "-"
                } else if sign == "*" {
                    (a ^ b) & n.min_bits(64) != 0
                } else {
                    a & n.min_bits(64) != 0
                };
                let limit = if negative {
                    n.min_bits(64)
                } else {
                    (*n).max(64)
                };
                let saturate = matches!(op, Builtin::Saturating(_))
                    && eval::integer(*n, 64, sign, *a, *b).is_err();
                V::Scalar(C::Int(if saturate { limit } else { bits }))
            }
            Builtin::Trim => {
                let text = self.text(arg(0), span)?;
                let trimmed = text
                    .trim_matches(|c| matches!(c, ' ' | '\t'..='\r'))
                    .to_string();
                self.text_view(arg(0), trimmed, span)?
            }
            Builtin::NextChar | Builtin::NextLine => {
                let text = self.text(arg(0), span)?;
                let pos = number(1)?;
                let rest = text
                    .get(pos..)
                    .ok_or_else(|| failure(span, "invalid UTF-8 position"))?;
                let (result, next) = if *op == Builtin::NextChar {
                    let c = rest
                        .chars()
                        .next()
                        .ok_or_else(|| failure(span, "iteration past end"))?;
                    (C::Char(c), pos + c.len_utf8())
                } else if let Some((line, _)) = rest.split_once('\n') {
                    (
                        C::Text(line.strip_suffix('\r').unwrap_or(line).to_string()),
                        pos + line.len() + 1,
                    )
                } else {
                    (C::Text(rest.to_string()), text.len())
                };
                *self.slot(&arg(1), span)? = V::Scalar(C::Int(next as u128));
                if let C::Text(line) = result {
                    self.text_view(arg(0), line, span)?
                } else {
                    V::Scalar(result)
                }
            }
            Builtin::TryFrom => {
                let (Ty::Int(a), Ty::Adt(_, ts), C::Int(x)) = (ty, out, value(0)?) else {
                    return Err(unsupported());
                };
                let Ty::Int(b) = ts[0] else {
                    return Err(unsupported());
                };
                let negative = a.signed && a.as_signed(*x, 64) < 0;
                let bits = if negative {
                    a.as_signed(*x, 64) as u128
                } else {
                    *x
                };
                let fits = if negative {
                    b.signed && (bits as i128).unsigned_abs() <= b.min_bits(64)
                } else {
                    bits <= b.max(64)
                };
                if fits {
                    V::variant(0, vec![V::Scalar(C::Int(bits & b.mask(64)))])
                } else {
                    V::variant(1, vec![V::variant(0, vec![])])
                }
            }
            Builtin::TruncI32 | Builtin::ScalarFromU32 => {
                let converted = match *value(0)? {
                    C::Float(n) if n.trunc() >= i32::MIN as f64 && n.trunc() <= i32::MAX as f64 => {
                        Some(C::Int(n as i32 as u32 as u128))
                    }
                    C::Float(_) => None,
                    C::Int(n) => char::from_u32(n as u32).map(C::Char),
                    _ => return Err(unsupported()),
                };
                match converted {
                    Some(c) => V::variant(1, vec![V::Scalar(c)]),
                    None => V::variant(0, vec![]),
                }
            }
            Builtin::Bits => V::Scalar(match (ty, out, value(0)?.clone()) {
                (Ty::Float(32), _, C::Float(x)) => C::Int((x as f32).to_bits() as u128),
                (Ty::Float(64), _, C::Float(x)) => C::Int(x.to_bits() as u128),
                (_, Ty::Float(32), C::Int(x)) => C::Float(f32::from_bits(x as u32) as f64),
                (_, Ty::Float(64), C::Int(x)) => C::Float(f64::from_bits(x as u64)),
                _ => return Err(unsupported()),
            }),
            Builtin::Convert => match (ty, out, value(0)?) {
                (Ty::Int(a), Ty::Int(b), C::Int(n)) => {
                    let x = if a.signed {
                        a.as_signed(*n, 64) as u128
                    } else {
                        *n
                    };
                    V::Scalar(C::Int(x & b.mask(64)))
                }
                (Ty::Int(a), Ty::Float(64), C::Int(n)) => V::Scalar(C::Float(if a.signed {
                    a.as_signed(*n, 64) as f64
                } else {
                    *n as f64
                })),
                (Ty::Float(_), Ty::Float(64), C::Float(n)) => V::Scalar(C::Float(*n)),
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        })
    }
}
