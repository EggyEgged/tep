//! Target-width evaluation shared by the checked oracle and constant evaluation.
use crate::{
    mir::Constant as C,
    types::{Int, Ty},
};

pub type Eval<T> = Result<T, &'static str>;
const OVERFLOW: &str = "integer overflow";

fn compare<T: PartialOrd>(op: &str, a: T, b: T) -> Eval<C> {
    Ok(C::Bool(match op {
        "==" => a == b,
        "!=" => a != b,
        "<" => a < b,
        ">" => a > b,
        "<=" => a <= b,
        ">=" => a >= b,
        _ => return Err("invalid comparison"),
    }))
}
pub fn integer(n: Int, ptr: u8, op: &str, a: u128, b: u128) -> Eval<C> {
    let mask = n.mask(ptr);
    let width = n.width(ptr);
    let x = n.as_signed(a, ptr);
    let y = n.as_signed(b, ptr);
    let bits = match op {
        "==" | "!=" | "<" | ">" | "<=" | ">=" => {
            return if n.signed {
                compare(op, x, y)
            } else {
                compare(op, a, b)
            };
        }
        "&" => a & b,
        "|" => a | b,
        "^" => a ^ b,
        "<<" | ">>" => {
            if b >= u128::from(width) {
                return Err("shift count out of range");
            }
            if op == "<<" {
                a << b
            } else if n.signed {
                (x >> b) as u128
            } else {
                a >> b
            }
        }
        "/" | "%" if b == 0 => return Err("division by zero"),
        "/" | "%" if n.signed && a == n.min_bits(ptr) && y == -1 => return Err(OVERFLOW),
        _ if n.signed => {
            let result = match op {
                "+" => x.checked_add(y),
                "-" => x.checked_sub(y),
                "*" => x.checked_mul(y),
                "/" => x.checked_div(y),
                "%" => x.checked_rem(y),
                _ => return Err("invalid signed operation"),
            }
            .ok_or(OVERFLOW)?;
            if n.as_signed(result as u128, ptr) != result {
                return Err(OVERFLOW);
            }
            result as u128
        }
        _ => {
            let result = match op {
                "+" => a.checked_add(b),
                "-" => a.checked_sub(b),
                "*" => a.checked_mul(b),
                "/" => a.checked_div(b),
                "%" => a.checked_rem(b),
                _ => return Err("invalid unsigned operation"),
            }
            .ok_or(OVERFLOW)?;
            if result > mask {
                return Err(OVERFLOW);
            }
            result
        }
    };
    Ok(C::Int(bits & mask))
}
/// Saturation is defined in terms of the *target* signed range, including
/// when the host type has no wider integer available.
pub(crate) fn saturating(n: Int, ptr: u8, op: &str, a: u128, b: u128) -> Eval<C> {
    match integer(n, ptr, op, a, b) {
        Err(OVERFLOW) => {
            let low = if !n.signed {
                op == "-"
            } else if op == "*" {
                (a ^ b) & n.min_bits(ptr) != 0
            } else {
                a & n.min_bits(ptr) != 0
            };
            Ok(C::Int(if low { n.min_bits(ptr) } else { n.max(ptr) }))
        }
        result => result,
    }
}

pub fn unary(t: &Ty, ptr: u8, op: &str, value: &C) -> Eval<C> {
    match (t, op, value) {
        (Ty::Bool, "not", C::Bool(b)) => Ok(C::Bool(!b)),
        (Ty::Int(n), "~", C::Int(v)) => Ok(C::Int(!v & n.mask(ptr))),
        (Ty::Int(n), "-", C::Int(v)) => integer(*n, ptr, "-", 0, *v),
        (Ty::Float(_), "-", C::Float(v)) => Ok(C::Float(-v)),
        _ => Err("invalid unary operation"),
    }
}
pub fn binary(t: &Ty, ptr: u8, op: &str, a: &C, b: &C) -> Eval<C> {
    match (t, a, b) {
        (Ty::Int(n), C::Int(x), C::Int(y)) => integer(*n, ptr, op, *x, *y),
        (Ty::Bool, C::Bool(x), C::Bool(y)) => match op {
            "and" => Ok(C::Bool(*x && *y)),
            "or" => Ok(C::Bool(*x || *y)),
            _ => compare(op, x, y),
        },
        (Ty::Char, C::Char(x), C::Char(y)) => compare(op, x, y),
        (Ty::Ref(..), C::Text(x), C::Text(y)) => compare(op, x, y),
        (Ty::Float(bits), C::Float(x), C::Float(y)) => {
            macro_rules! float_eval {
                ($a:expr,$b:expr) => {
                    match op {
                        "+" => $a + $b,
                        "-" => $a - $b,
                        "*" => $a * $b,
                        "/" => $a / $b,
                        _ => return compare(op, x, y),
                    }
                };
            }
            Ok(C::Float(if *bits == 32 {
                f64::from(float_eval!(*x as f32, *y as f32))
            } else {
                float_eval!(*x, *y)
            }))
        }
        _ => Err("invalid binary operation"),
    }
}
pub fn display(t: &Ty, ptr: u8, value: &C) -> Eval<String> {
    Ok(match value {
        C::Bool(v) => v.to_string(),
        C::Char(v) => v.to_string(),
        C::Text(v) => v.clone(),
        C::Int(v) => {
            if let Ty::Int(n) = t
                && n.signed
            {
                n.as_signed(*v, ptr).to_string()
            } else {
                v.to_string()
            }
        }
        C::Float(v) => {
            if *t == Ty::Float(32) {
                (*v as f32).to_string()
            } else {
                v.to_string()
            }
        }
        _ => return Err("value has no scalar display"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exhaustive_small_add_sub_mul() {
        for signed in [false, true] {
            let n = Int { bits: 8, signed };
            let range = if signed { -128..=127 } else { 0..=255 };
            for x in range.clone() {
                for y in range.clone() {
                    for (op, result) in [("+", x + y), ("-", x - y), ("*", x * y)] {
                        let expected = if range.contains(&result) {
                            Ok(C::Int(result as u128 & 255))
                        } else {
                            Err(OVERFLOW)
                        };
                        assert_eq!(
                            integer(n, 64, op, x as u128 & 255, y as u128 & 255),
                            expected
                        )
                    }
                }
            }
        }
    }
}
