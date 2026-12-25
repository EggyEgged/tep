//! A union or bitfield record lives in one integer word in the oracle. Derive
//! each view on demand so writing a small member preserves the remaining bits.
use super::*;
use crate::data::Definition;

fn range(ptr: u8, def: &Definition, index: usize, span: Span) -> DResult<(u8, u128)> {
    let Some(member) = def.fields.get(index) else {
        return Err(failure(span, "invalid overlapping field"));
    };
    let (shift, width) = if let Some(range) = def.storage.bits.get(index) {
        *range
    } else {
        let width = match member.ty {
            Ty::Int(i) => i.width(ptr),
            Ty::Float(w) => w,
            _ => return Err(failure(span, "invalid union member")),
        };
        (0, width)
    };
    Ok((shift, (1u128 << width) - 1))
}

pub(super) fn write(
    ptr: u8,
    dst: &mut Value,
    def: &Definition,
    index: usize,
    value: Value,
    span: Span,
) -> DResult<()> {
    let (shift, mask) = range(ptr, def, index, span)?;
    let Value::Scalar(Constant::Int(word)) = dst else {
        return Err(failure(span, "uninitialized overlapping storage"));
    };
    let bits = match (value, &def.fields[index].ty) {
        (Value::Scalar(Constant::Int(n)), Ty::Int(_)) => n,
        (Value::Scalar(Constant::Float(f)), Ty::Float(32)) => u128::from((f as f32).to_bits()),
        (Value::Scalar(Constant::Float(f)), Ty::Float(64)) => u128::from(f.to_bits()),
        _ => return Err(failure(span, "invalid overlapping field value")),
    };
    *word = (*word & !(mask << shift)) | ((bits & mask) << shift);
    Ok(())
}

pub(super) fn read(
    ptr: u8,
    storage: Value,
    def: &Definition,
    index: usize,
    span: Span,
) -> DResult<Value> {
    let (shift, mask) = range(ptr, def, index, span)?;
    let Value::Scalar(Constant::Int(word)) = storage else {
        return Err(failure(span, "uninitialized overlapping storage"));
    };
    let bits = (word >> shift) & mask;
    Ok(Value::Scalar(match def.fields[index].ty {
        Ty::Int(_) => Constant::Int(bits),
        Ty::Float(32) => Constant::Float(f64::from(f32::from_bits(bits as u32))),
        Ty::Float(64) => Constant::Float(f64::from_bits(bits as u64)),
        _ => return Err(failure(span, "invalid overlapping field type")),
    }))
}
