use super::{expr::arity, place::Storage, *};
impl Checker<'_> {
    pub(super) fn call_signature(&self, t: &Ty, span: Span) -> DResult<(String, Ty)> {
        match t {
            Ty::Closure(env) => Ok((env.capability().into(), env.signature.clone())),
            Ty::Fn(..) => Ok(("Fn".into(), t.clone())),
            Ty::Param(id) if self.world.traits.callables.contains_key(id) => {
                Ok(self.world.traits.callables[id].clone())
            }
            _ => Err(Diagnostic::new(
                "E0303",
                span,
                format!("value of type '{t}' is not callable"),
            )),
        }
    }
    pub(super) fn call_value(
        &mut self,
        obj: Storage,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        let obj = obj.auto(span)?;
        let (mode, sig) = self.call_signature(&obj.ty, span)?;
        let Ty::Fn(inputs, output) = sig else {
            unreachable!()
        };
        arity(args.len(), inputs.len(), span)?;
        if let Ty::Closure(env) = obj.ty.clone() {
            let mut values = self.environment_args(obj, &env, span)?;
            for ((_, e), ty) in args.iter().zip(inputs) {
                values.push(self.expr(e, Some(&ty))?)
            }
            return Ok(self.value(*output, Rvalue::InvokeEnv(env.symbol, values), span));
        }
        let target = if matches!(obj.ty, Ty::Param(_)) && mode != "FnOnce" {
            self.borrow_storage(obj, mode == "FnMut", None, span)?
        } else {
            self.read_storage(obj, span, None)?
        };
        let args = args
            .iter()
            .zip(inputs)
            .map(|((_, e), ty)| self.expr(e, Some(&ty)))
            .collect::<DResult<Vec<_>>>()?;
        Ok(self.value(*output, Rvalue::Indirect(target, args), span))
    }
}
