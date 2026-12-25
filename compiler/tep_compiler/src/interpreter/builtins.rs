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
        let ptr = self.program.world.config.pointer_width;
        if let Builtin::Host(symbol) = op {
            return Err(Diagnostic::unsupported(
                span,
                format!("interpreting hosted operation {symbol}"),
            ));
        }
        let need_arg = |i: usize| -> DResult<Local> {
            args.get(i)
                .copied()
                .ok_or_else(|| failure(span, "invalid builtin argument count"))
        };
        let arg = |i: usize| f.at(args[i]);
        let ty = if let Some(&first) = args.first() {
            &f.body
                .locals
                .get(first)
                .ok_or_else(|| failure(span, "invalid local index"))?
                .ty
        } else {
            &Ty::Unit
        };
        let value = |vm: &Machine<'_>, i: usize| -> DResult<Constant> {
            Ok(vm.scalar(arg(i), span)?.clone())
        };
        let number = |vm: &Machine<'_>, i: usize| vm.get(&arg(i), span)?.number(span);
        let unsupported = || Diagnostic::unsupported(span, format!("interpreting {op:?}"));
        let unit = V::Scalar(C::Unit);
        Ok(match op {
            Builtin::System(SystemOp::Vector(operation)) => {
                use VectorOp::*;
                let Ty::Array(elem, n) = ty else {
                    return Err(unsupported());
                };
                let lane = |a: usize, i: usize| self.scalar(arg(a).field(i), span).cloned();
                let apply = |a: &C, b: &C| -> DResult<C> {
                    if let (Ty::Int(int), C::Int(x), C::Int(y)) = (&**elem, a, b) {
                        let v = match operation {
                            SaturatingAdd | SaturatingSub => {
                                let op = if *operation == SaturatingAdd {
                                    "+"
                                } else {
                                    "-"
                                };
                                return eval::saturating(*int, ptr, op, *x, *y)
                                    .map_err(|msg| failure(span, msg));
                            }
                            Add | Sum => Some(x.wrapping_add(*y)),
                            Sub => Some(x.wrapping_sub(*y)),
                            Mul => Some(x.wrapping_mul(*y)),
                            _ => None,
                        };
                        if let Some(v) = v {
                            return Ok(C::Int(v & int.mask(ptr)));
                        }
                    }
                    let token = match operation {
                        Add | Sum => "+",
                        Sub => "-",
                        Mul => "*",
                        Div => "/",
                        Eq => "==",
                        Lt => "<",
                        SaturatingAdd | SaturatingSub | Shuffle(_) => return Err(unsupported()),
                    };
                    eval::binary(elem, ptr, token, a, b).map_err(|msg| failure(span, msg))
                };
                if *operation == Sum {
                    let mut acc = lane(0, 0)?;
                    for i in 1..*n {
                        acc = apply(&acc, &lane(0, i)?)?;
                    }
                    V::Scalar(acc)
                } else {
                    let mut result = vec![];
                    for i in 0..*n {
                        result.push(V::Scalar(if let Shuffle(mask) = operation {
                            lane(0, mask[i])?
                        } else {
                            apply(&lane(0, i)?, &lane(1, i)?)?
                        }));
                    }
                    V::Fields(result)
                }
            }
            Builtin::System(SystemOp::ByteSwap) => {
                let (Ty::Int(i), C::Int(v)) = (ty, value(self, 0)?) else {
                    return Err(unsupported());
                };
                V::Scalar(C::Int(v.swap_bytes() >> (128 - i.width(ptr))))
            }
            Builtin::PtrFromAddr => V::Scalar(value(self, 0)?),
            Builtin::RawRead
            | Builtin::RawWrite
            | Builtin::PtrAdd
            | Builtin::System(
                SystemOp::Allocate
                | SystemOp::Deallocate
                | SystemOp::Remaining
                | SystemOp::Address
                | SystemOp::Cast
                | SystemOp::Load { volatile: false }
                | SystemOp::Store { volatile: false }
                | SystemOp::Copy
                | SystemOp::Move
                | SystemOp::Fill
                | SystemOp::Compare,
            ) => {
                let values = self.arguments(f, args, span)?;
                self.raw_builtin(op, ty, &values, span)?
            }
            Builtin::PtrNull => V::Scalar(C::Int(0)),
            Builtin::IsNull => {
                need_arg(0)?;
                match self.get(&arg(0), span)? {
                    V::Scalar(C::Int(0)) => V::Scalar(C::Bool(true)),
                    V::Raw { .. } | V::Scalar(C::Int(_)) => V::Scalar(C::Bool(false)),
                    _ => return Err(unsupported()),
                }
            }
            Builtin::IoErrorCode => {
                need_arg(0)?;
                match value(self, 0)? {
                    C::Int(n) => V::Scalar(C::Int(n as i32 as u32 as u128)),
                    _ => return Err(failure(span, "expected IoError")),
                }
            }
            Builtin::IoErrorIs(kind) => {
                need_arg(0)?;
                let C::Int(n) = value(self, 0)? else {
                    return Err(failure(span, "expected IoError"));
                };
                let code = n as i32;
                let matched = match *kind {
                    "not_found" => code == 2,
                    "timed_out" => code == 110,
                    "would_block" => code == 11,
                    "permission_denied" => code == 13 || code == 1,
                    "already_exists" => code == 17,
                    _ => false,
                };
                V::Scalar(C::Bool(matched))
            }
            Builtin::DecodeUtf8 => {
                need_arg(0)?;
                let V::Owner(id) = self.read(&arg(0), ty, span)? else {
                    return Err(failure(span, "expected byte vector owner"));
                };
                let mut bytes = Vec::new();
                if let Some(V::Fields(xs)) = self.memory.get(&id) {
                    for x in xs {
                        bytes.push(x.number(span)? as u8);
                    }
                } else {
                    return Err(failure(span, "invalid byte vector"));
                }
                self.revoke_root_loans(id, span)?;
                self.free_root(id);
                self.output.frees += 1;
                match String::from_utf8(bytes) {
                    Ok(s) => V::variant(0, vec![self.owned(V::Scalar(C::Text(s)))]),
                    Err(_) => V::variant(
                        1,
                        vec![self.owned(V::Scalar(C::Text("invalid UTF-8".into())))],
                    ),
                }
            }
            Builtin::VecIntoIterNew => {
                need_arg(0)?;
                let V::Owner(id) = self.read(&arg(0), ty, span)? else {
                    return Err(failure(span, "expected vector owner"));
                };
                let len = match self.memory.get(&id) {
                    Some(V::Fields(xs)) => xs.len(),
                    _ => return Err(failure(span, "invalid vector")),
                };
                let cap = *self.capacity.get(&id).unwrap_or(&len);
                V::VecIntoIter(id, 0, len, cap)
            }
            Builtin::VecIntoIterNext | Builtin::VecIntoIterNextBack => {
                need_arg(0)?;
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let V::VecIntoIter(id, start, end, cap) = *self.get(&at, span)? else {
                    return Err(failure(span, "expected VecIntoIter"));
                };
                if start >= end {
                    return Ok(V::variant(0, vec![]));
                }
                let (item_idx, next_start, next_end) = if *op == Builtin::VecIntoIterNext {
                    (start, start + 1, end)
                } else {
                    (end - 1, start, end - 1)
                };
                let Ty::Adt(_, elems) = out else {
                    return Err(failure(span, "expected Option output"));
                };
                let item = self.take_element(&Address::new(id).field(item_idx), &elems[0], span)?;
                *self.slot(&at, span)? = V::VecIntoIter(id, next_start, next_end, cap);
                V::variant(1, vec![item])
            }
            Builtin::VecIntoIterLen => {
                need_arg(0)?;
                let at = self.follow(arg(0), span)?;
                let V::VecIntoIter(_, start, end, _) = *self.get(&at, span)? else {
                    return Err(failure(span, "expected VecIntoIter"));
                };
                V::Scalar(C::Int(end.saturating_sub(start) as u128))
            }
            Builtin::ParseFloat => match self.text(arg(0), span)?.parse::<f64>() {
                Ok(n) if n.is_finite() => V::variant(1, vec![V::Scalar(C::Float(n))]),
                _ => V::variant(0, vec![]),
            },
            Builtin::Math(op) => {
                let C::Float(x) = value(self, 0)? else {
                    return Err(unsupported());
                };
                let y = || match value(self, 1)? {
                    C::Float(y) => Ok(y),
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
                    "sinh" => x.sinh(),
                    "cosh" => x.cosh(),
                    "tanh" => x.tanh(),
                    "asinh" => x.asinh(),
                    "acosh" => x.acosh(),
                    "atanh" => x.atanh(),
                    "exp2" => x.exp2(),
                    "expm1" => x.exp_m1(),
                    "log1p" => x.ln_1p(),
                    "copysign" => x.copysign(y()?),
                    _ => return Err(unsupported()),
                }))
            }
            Builtin::Drop => unit, // drop elaboration emitted the Destroy first
            Builtin::Assert => {
                if value(self, 0)? != C::Bool(true) {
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
            Builtin::FormatAppend(spec) => {
                let mut ty = f.body.ty(args[1]);
                while let Ty::Ref(_, inner) = ty {
                    ty = inner;
                }
                let mut text = match (self.scalar(arg(1), span)?, ty) {
                    (C::Int(v), Ty::Int(n)) if spec.base != 0 => {
                        let (neg, x) = if n.signed {
                            let x = n.as_signed(*v, ptr);
                            (x < 0, x.unsigned_abs())
                        } else {
                            (false, *v)
                        };
                        let digits = match spec.base {
                            b'b' => format!("{x:b}"),
                            b'o' => format!("{x:o}"),
                            b'X' => format!("{x:X}"),
                            _ => format!("{x:x}"),
                        };
                        if neg { format!("-{digits}") } else { digits }
                    }
                    (C::Float(x), _) if spec.precision.is_some() => {
                        if x.is_nan() {
                            "nan".into()
                        } else {
                            format!("{:.*}", usize::from(spec.precision.unwrap()), x)
                        }
                    }
                    _ => self.display(arg(1), ty, span)?,
                };
                let pad = usize::from(spec.width).saturating_sub(text.chars().count());
                if pad > 0 {
                    if spec.align == b'0' {
                        text.insert_str(usize::from(text.starts_with('-')), &"0".repeat(pad));
                    } else {
                        let left = match spec.align {
                            b'<' => 0,
                            b'^' => pad / 2,
                            _ => pad,
                        };
                        text = format!("{}{}{}", " ".repeat(left), text, " ".repeat(pad - left));
                    }
                }
                self.append(arg(0), &text, span)?;
                unit
            }
            Builtin::PushStr | Builtin::PushChar => {
                let text = self.display(arg(1), f.body.ty(args[1]), span)?;
                self.append(arg(0), &text, span)?;
                unit
            }
            Builtin::Replace | Builtin::Swap => {
                need_arg(0)?;
                need_arg(1)?;
                let V::Ref(at) = self.get(&arg(0), span)?.clone() else {
                    return Err(failure(span, "expected a reference"));
                };
                self.access(&at, true, None, span)?;
                if !self.get(&at, span)?.initialized() {
                    return Err(failure(span, "read of moved or uninitialized storage"));
                }
                let (source, other) = if *op == Builtin::Swap {
                    let V::Ref(b) = self.get(&arg(1), span)?.clone() else {
                        return Err(failure(span, "expected a reference"));
                    };
                    self.access(&b, true, None, span)?;
                    if !self.get(&b, span)?.initialized() {
                        return Err(failure(span, "read of moved or uninitialized storage"));
                    }
                    if at.root == b.root
                        && (at.path.starts_with(&b.path) || b.path.starts_with(&at.path))
                    {
                        return Err(failure(span, "access conflicts with an active loan")
                            .label(span, "swap operands alias"));
                    }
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
                let cap = number(self, 0)?;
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
                let ok = self.grow(&at, number(self, 1)?, stride, span)?;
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
                if buffer.is_adt("String") {
                    let V::Scalar(C::Text(text)) = self.slot(&at, span)? else {
                        return Err(failure(span, "expected a string buffer"));
                    };
                    text.clear();
                    return Ok(unit);
                }
                let elem = buffer.sequence_item().unwrap();
                let (_, _, len) = self.sequence(at.clone(), span)?;
                for i in 0..len {
                    self.destroy(at.clone().field(i), elem, f.depth, span)?
                }
                *self.slot(&at, span)? = V::Fields(vec![]);
                unit
            }
            Builtin::StringPop => {
                need_arg(0)?;
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let V::Scalar(C::Text(text)) = self.slot(&at, span)? else {
                    return Err(failure(span, "expected a string buffer"));
                };
                match text.pop() {
                    Some(c) => V::variant(1, vec![V::Scalar(C::Char(c))]),
                    None => V::variant(0, vec![]),
                }
            }
            Builtin::StringTruncate => {
                need_arg(0)?;
                need_arg(1)?;
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let new_len = number(self, 1)?;
                let V::Scalar(C::Text(text)) = self.slot(&at, span)? else {
                    return Err(failure(span, "expected a string buffer"));
                };
                if new_len < text.len() {
                    if !text.is_char_boundary(new_len) {
                        return Err(failure(span, "truncate index is not a UTF-8 boundary"));
                    }
                    text.truncate(new_len);
                }
                unit
            }
            Builtin::SliceIterMutNew => {
                need_arg(0)?;
                let V::Slice(base, start, len) = self.read(&arg(0), ty, span)? else {
                    return Err(failure(span, "expected mutable slice"));
                };
                V::Fields(vec![
                    V::Slice(base, start, len),
                    V::Scalar(C::Int(0)),
                    V::Scalar(C::Int(len as u128)),
                ])
            }
            Builtin::SliceIterMutNext | Builtin::SliceIterMutNextBack => {
                need_arg(0)?;
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let (base, start, index, end) = match self.get(&at, span)? {
                    V::Fields(fs) if fs.len() == 3 => {
                        let V::Slice(b, s, _) = &fs[0] else {
                            return Err(failure(span, "expected SliceIterMut slice"));
                        };
                        (b.clone(), *s, fs[1].number(span)?, fs[2].number(span)?)
                    }
                    _ => return Err(failure(span, "expected SliceIterMut")),
                };
                if index >= end {
                    return Ok(V::variant(0, vec![]));
                }
                let (item_idx, next_idx, next_end) = if *op == Builtin::SliceIterMutNext {
                    (index, index + 1, end)
                } else {
                    (end - 1, index, end - 1)
                };
                let elem_ref = self.loan(base.field(start + item_idx), true, None, span)?;
                *self.slot(&at.clone().field(1), span)? = V::Scalar(C::Int(next_idx as u128));
                *self.slot(&at.field(2), span)? = V::Scalar(C::Int(next_end as u128));
                V::variant(1, vec![V::Ref(elem_ref)])
            }
            Builtin::TryPush | Builtin::Insert => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let len = self.sequence(at.clone(), span)?.2;
                let index = if *op == Builtin::Insert {
                    number(self, 1)?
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
                let item = self.take_element(&at.clone().field(index), out, span)?;
                self.cursors.insert(at.root, index + 1);
                item
            }
            Builtin::Remove(_) | Builtin::Pop => {
                let at = self.follow(arg(0), span)?;
                self.access(&at, true, None, span)?;
                let index = if args.len() > 1 { number(self, 1)? } else { 0 };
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
                let pivot = number(self, 1)?;
                let (base, start, len) = self.sequence(arg(0), span)?;
                if pivot > len {
                    return Err(failure(span, "slice split out of bounds"));
                }
                let left = self.loan(base.clone(), true, Some(start..start + pivot), span)?;
                let right = self.loan(base, true, Some(start + pivot..start + len), span)?;
                V::Fields(vec![
                    V::Slice(left, start, pivot),
                    V::Slice(right, start + pivot, len - pivot),
                ])
            }
            Builtin::Get | Builtin::GetRange => {
                let lo = number(self, 1)?;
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
                    let hi = number(self, 2)?;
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
                let lhs = value(self, 0)?;
                let rhs = value(self, 1)?;
                match eval::binary(ty, ptr, operator, &lhs, &rhs) {
                    Ok(v) => V::variant(1, vec![V::Scalar(v)]),
                    Err("integer overflow" | "division by zero") => V::variant(0, vec![]),
                    Err(msg) => return Err(failure(span, msg)),
                }
            }
            Builtin::Wrapping(operation) | Builtin::Saturating(operation) => {
                let (Ty::Int(n), C::Int(a), C::Int(b)) = (ty, value(self, 0)?, value(self, 1)?)
                else {
                    return Err(unsupported());
                };
                let (sign, raw) = match operation.as_str() {
                    "add" => ("+", a.wrapping_add(b)),
                    "sub" => ("-", a.wrapping_sub(b)),
                    "mul" => ("*", a.wrapping_mul(b)),
                    _ => return Err(unsupported()),
                };
                if matches!(op, Builtin::Saturating(_)) {
                    V::Scalar(
                        eval::saturating(*n, ptr, sign, a, b).map_err(|msg| failure(span, msg))?,
                    )
                } else {
                    V::Scalar(C::Int(raw & n.mask(ptr)))
                }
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
                let pos = number(self, 1)?;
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
                let (Ty::Int(a), Ty::Adt(_, ts), C::Int(x)) = (ty, out, value(self, 0)?) else {
                    return Err(unsupported());
                };
                let Ty::Int(b) = ts[0] else {
                    return Err(unsupported());
                };
                let negative = a.signed && a.as_signed(x, ptr) < 0;
                let bits = if negative {
                    a.as_signed(x, ptr) as u128
                } else {
                    x
                };
                let fits = if negative {
                    b.signed && (bits as i128).unsigned_abs() <= b.min_bits(ptr)
                } else {
                    bits <= b.max(ptr)
                };
                if fits {
                    V::variant(0, vec![V::Scalar(C::Int(bits & b.mask(ptr)))])
                } else {
                    V::variant(1, vec![V::variant(0, vec![])])
                }
            }
            Builtin::TruncI32 | Builtin::ScalarFromU32 => {
                let converted = match value(self, 0)? {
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
            Builtin::Bits => V::Scalar(match (ty, out, value(self, 0)?) {
                (Ty::Float(32), _, C::Float(x)) => C::Int((x as f32).to_bits() as u128),
                (Ty::Float(64), _, C::Float(x)) => C::Int(x.to_bits() as u128),
                (_, Ty::Float(32), C::Int(x)) => C::Float(f32::from_bits(x as u32) as f64),
                (_, Ty::Float(64), C::Int(x)) => C::Float(f64::from_bits(x as u64)),
                _ => return Err(unsupported()),
            }),
            Builtin::Convert => match (ty, out, value(self, 0)?) {
                (Ty::Int(a), Ty::Int(b), C::Int(n)) => {
                    let x = if a.signed {
                        a.as_signed(n, ptr) as u128
                    } else {
                        n
                    };
                    V::Scalar(C::Int(x & b.mask(ptr)))
                }
                (Ty::Int(a), Ty::Float(64), C::Int(n)) => V::Scalar(C::Float(if a.signed {
                    a.as_signed(n, ptr) as f64
                } else {
                    n as f64
                })),
                (Ty::Float(_), Ty::Float(64), C::Float(n)) => V::Scalar(C::Float(n)),
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        })
    }
}
