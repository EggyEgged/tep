use crate::types::*;
use tep_frontend::{DResult, Diagnostic, Span};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Class {
    Any,
    Integer,
    Float,
}

#[derive(Default)]
pub struct Inference {
    vars: Vec<(Class, Option<Ty>, Span)>,
}
impl Inference {
    pub fn fresh(&mut self, class: Class, span: Span) -> Ty {
        let id = self.vars.len();
        self.vars.push((class, None, span));
        Ty::Var(id)
    }
    pub fn resolve(&self, t: &Ty) -> Ty {
        let mut t = t;
        while let Ty::Var(id) = t {
            match &self.vars[*id].1 {
                None => return t.clone(),
                Some(target) => t = target,
            }
        }
        t.map(|sub| self.resolve(sub))
    }
    pub fn defaulted(&self, t: &Ty) -> Ty {
        let ty = self.resolve(t);
        if let Ty::Var(id) = ty {
            return match self.vars[id].0 {
                Class::Integer => Ty::I32,
                Class::Float => Ty::Float(64),
                Class::Any => ty,
            };
        }
        ty.map(|x| self.defaulted(x))
    }
    fn occurs(id: usize, t: &Ty) -> bool {
        t == &Ty::Var(id) || t.children().iter().any(|x| Self::occurs(id, x))
    }
    pub fn unify(&mut self, expected: &Ty, actual: &Ty, span: Span) -> DResult<()> {
        let _phase = tep_frontend::profile::scope("unify");
        let a = self.resolve(expected);
        let b = self.resolve(actual);
        if a == b {
            return Ok(());
        }
        let error = || {
            Diagnostic::new(
                "E0301",
                span,
                format!(
                    "expected {}, found {}",
                    self.defaulted(&a),
                    self.defaulted(&b)
                ),
            )
        };
        match (&a, &b) {
            (Ty::BoundArray(item, length), Ty::Array(elem, n))
            | (Ty::Array(elem, n), Ty::BoundArray(item, length)) => {
                self.unify(length, &Ty::Const(*n), span)?;
                self.unify(item, elem, span)
            }
            (Ty::Var(i), other) | (other, Ty::Var(i)) => {
                if Self::occurs(*i, other) {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        "infinitely recursive inferred type",
                    ));
                }
                let class = self.vars[*i].0;
                if let Ty::Var(j) = other {
                    let rhs = self.vars[*j].0;
                    if rhs == Class::Any {
                        self.vars[*j].0 = class
                    } else if class != Class::Any && class != rhs {
                        return Err(error());
                    }
                } else if !matches!(
                    (class, other),
                    (Class::Any, _) | (Class::Integer, Ty::Int(_)) | (Class::Float, Ty::Float(_))
                ) {
                    return Err(error());
                }
                self.vars[*i].1 = Some(other.clone());
                Ok(())
            }
            _ => {
                if a.map(|_| Ty::Unit) != b.map(|_| Ty::Unit) {
                    return Err(error());
                }
                for (x, y) in a.children().into_iter().zip(b.children()) {
                    self.unify(x, y, span)?;
                }
                Ok(())
            }
        }
    }
    pub fn finish(&mut self) -> DResult<()> {
        let _phase = tep_frontend::profile::scope("inference_finish");
        for (class, binding, span) in &mut self.vars {
            if binding.is_none() {
                *binding = Some(match class {
                    Class::Integer => Ty::I32,
                    Class::Float => Ty::Float(64),
                    Class::Any => {
                        return Err(Diagnostic::new("E0302", *span, "cannot infer this type")
                            .help("add a type annotation to the binding"));
                    }
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constraints_and_occurs_check() {
        let mut i = Inference::default();
        let s = Span::default();
        let a = i.fresh(Class::Any, s);
        let b = i.fresh(Class::Integer, s);
        i.unify(&b, &a, s).unwrap();
        i.unify(&a, &Ty::U8, s).unwrap();
        assert_eq!(i.resolve(&b), Ty::U8);
        assert!(i.unify(&a, &Ty::I32, s).is_err());
        let x = i.fresh(Class::Any, s);
        assert!(i.unify(&x, &x.clone().reference(false), s).is_err());
    }
}
