//! A separate virtual address space for explicit storage. A numeric address
//! can be inspected but never turned back into an allocation identity.
use super::*;
use Constant as C;
use Value as V;

#[derive(Default)]
pub(super) struct Heap {
    next: usize,
    blocks: BTreeMap<usize, Vec<Option<u8>>>,
}

impl Heap {
    fn range(
        &self,
        p: &V,
        len: usize,
        align: usize,
        span: Span,
    ) -> DResult<(usize, std::ops::Range<usize>)> {
        let V::Raw { base, offset } = *p else {
            return Err(failure(span, "pointer has no allocation provenance"));
        };
        let bytes = self
            .blocks
            .get(&base)
            .ok_or_else(|| failure(span, "access to released allocation"))?;
        if offset > bytes.len() || len > bytes.len() - offset {
            return Err(failure(span, "raw access outside allocation"));
        }
        if !(base + offset).is_multiple_of(align) {
            return Err(failure(span, "misaligned raw access"));
        }
        Ok((base, offset..offset + len))
    }
}

impl Machine<'_> {
    pub(super) fn raw_builtin(
        &mut self,
        op: &Builtin,
        ty: &Ty,
        values: &[V],
        span: Span,
    ) -> DResult<V> {
        use SystemOp::*;
        let p = values
            .first()
            .ok_or_else(|| failure(span, "missing pointer operand"))?;
        let arg = |i: usize| {
            values
                .get(i)
                .ok_or_else(|| failure(span, "missing storage operand"))
        };
        let number = |i| arg(i)?.number(span);
        let int = |n: usize| V::Scalar(C::Int(n as u128));
        let uninit = || failure(span, "uninitialized byte in raw storage");
        match op {
            Builtin::System(Allocate) => {
                let target = self.program.world.config.target;
                let (n, align) = (number(0)?, number(1)?);
                if !align.is_power_of_two()
                    || align > target.max_object_size() as usize
                    || n == 0
                    || n > target.max_object_size() as usize
                    || n > self.buffer_limit
                {
                    return Ok(int(0));
                }
                // Bound host storage even for a caller with an unlimited step budget.
                if n > 16 * 1024 * 1024 {
                    return Err(failure(span, "oracle raw allocation limit exceeded"));
                }
                self.charge(n, span)?;
                let Some(base) = self.raw.next.max(1).checked_next_multiple_of(align) else {
                    return Ok(int(0));
                };
                let Some(next) = base.checked_add(n + 1) else {
                    return Ok(int(0));
                };
                if next as u64 > (target.max_object_size() * 2 + 1) {
                    return Ok(int(0));
                }
                self.raw.next = next;
                self.raw.blocks.insert(base, vec![None; n]);
                self.output.allocations += 1;
                return Ok(V::Raw { base, offset: 0 });
            }
            Builtin::System(Deallocate) => {
                if matches!(p, V::Scalar(C::Int(0))) {
                    return Ok(V::Scalar(C::Unit));
                }
                let V::Raw { base, offset: 0 } = p else {
                    return Err(failure(span, "expected original allocation base"));
                };
                self.raw
                    .blocks
                    .remove(base)
                    .ok_or_else(|| failure(span, "allocation already released"))?;
                self.output.frees += 1;
            }
            Builtin::System(Remaining) => {
                let V::Raw { base, offset } = p else {
                    return Ok(int(0));
                };
                return Ok(int(self
                    .raw
                    .blocks
                    .get(base)
                    .map_or(0, |b| b.len().saturating_sub(*offset))));
            }
            Builtin::System(Address) => {
                return Ok(match p {
                    V::Raw { base, offset } => int(base + offset),
                    _ => p.clone(),
                });
            }
            Builtin::System(Cast) => return Ok(p.clone()),
            Builtin::System(Copy | Move | Compare | Fill) => {
                let n = number(2)?;
                let (a, x) = self.raw.range(p, n, 1, span)?;
                self.charge(n, span)?;
                if matches!(op, Builtin::System(Fill)) {
                    self.raw.blocks.get_mut(&a).unwrap()[x].fill(Some(number(1)? as u8));
                } else {
                    let (b, y) = self.raw.range(arg(1)?, n, 1, span)?;
                    let src = &self.raw.blocks[&b][y.clone()];
                    if src.contains(&None) {
                        return Err(uninit());
                    }
                    if matches!(op, Builtin::System(Compare)) {
                        let dst = &self.raw.blocks[&a][x];
                        if dst.contains(&None) {
                            return Err(uninit());
                        }
                        return Ok(int(dst.cmp(src) as i32 as u32 as usize));
                    }
                    if matches!(op, Builtin::System(Copy))
                        && a == b
                        && x.start < y.end
                        && y.start < x.end
                    {
                        return Err(failure(span, "overlapping copy requires move_bytes"));
                    }
                    let src = src.to_vec();
                    self.raw.blocks.get_mut(&a).unwrap()[x].copy_from_slice(&src);
                }
            }
            _ => {
                let Ty::Raw(_, elem) = ty else {
                    return Err(failure(span, "expected a raw pointer"));
                };
                let layout = self.program.world.layout(elem, span)?;
                let size = layout.size as usize;
                if *op == Builtin::PtrAdd {
                    let n = size
                        .checked_mul(number(1)?)
                        .ok_or_else(|| failure(span, "raw offset overflow"))?;
                    let (base, r) = self.raw.range(p, n, 1, span)?;
                    return Ok(V::Raw {
                        base,
                        offset: r.end,
                    });
                }
                if !matches!(**elem, Ty::Int(_)) {
                    return Err(Diagnostic::unsupported(
                        span,
                        "oracle raw access to a non-integer",
                    ));
                }
                let align = if matches!(op, Builtin::RawRead | Builtin::RawWrite) {
                    layout.align as usize
                } else {
                    1
                };
                let (base, r) = self.raw.range(p, size, align, span)?;
                let bytes = &mut self.raw.blocks.get_mut(&base).unwrap()[r];
                if matches!(op, Builtin::RawRead | Builtin::System(Load { .. })) {
                    let mut value = [0u8; 16];
                    for (to, from) in value.iter_mut().zip(bytes) {
                        *to = from.ok_or_else(uninit)?;
                    }
                    return Ok(V::Scalar(C::Int(u128::from_le_bytes(value))));
                }
                let V::Scalar(C::Int(v)) = arg(1)? else {
                    return Err(failure(span, "expected an integer for raw storage"));
                };
                for (to, b) in bytes.iter_mut().zip(v.to_le_bytes()) {
                    *to = Some(b);
                }
            }
        }
        Ok(V::Scalar(C::Unit))
    }
}
