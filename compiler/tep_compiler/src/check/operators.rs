//! Resolve the trait explicitly. An inherent method with a matching spelling
//! never makes an operator available. Calls use ordinary lifetime checking.
use super::{place::Storage, *};

impl Checker<'_> {
    pub(super) fn arithmetic(
        &mut self,
        op: &str,
        left: Storage,
        right: Option<&Expr>,
        span: Span,
    ) -> DResult<Local> {
        let assign = op.ends_with('=');
        let (interface, method) = match op.trim_end_matches('=') {
            "+" => ("Add", "add"),
            "-" if right.is_none() => ("Neg", "neg"),
            "-" => ("Sub", "sub"),
            "*" => ("Mul", "mul"),
            "/" => ("Div", "div"),
            "%" => ("Rem", "rem"),
            "~" => ("BitNot", "bitnot"),
            "&" => ("BitAnd", "bitand"),
            "|" => ("BitOr", "bitor"),
            "^" => ("BitXor", "bitxor"),
            "<<" => ("Shl", "shl"),
            ">>" => ("Shr", "shr"),
            _ => return Err(bad_op(op, &left.ty, span)),
        };
        if matches!(left.ty, Ty::Param(_)) && !assign && !self.world.satisfies(&left.ty, interface)
        {
            return Err(bad_op(op, &left.ty, span).help(format!(
                "declare a {interface} bound on this type parameter"
            )));
        }
        let key = if assign {
            self.resolve_method_for_ty(
                &self.inf.defaulted(&left.ty),
                &format!("{method}_assign"),
                Some(&format!("{interface}Assign")),
                span,
            )?
        } else {
            self.resolve_method_for_ty(
                &self.inf.defaulted(&left.ty),
                method,
                Some(interface),
                span,
            )?
        };
        let arg = right.map(|v| (None, v.clone()));
        self.invoke(&key, Some(left), arg.as_slice(), span)
    }

    pub(super) fn compare(&mut self, op: &str, a: &Expr, b: &Expr, span: Span) -> DResult<Local> {
        let left = self.storage(a, true)?;
        let ty = left.ty.clone();
        if !matches!(ty, Ty::Adt(..) | Ty::Param(_)) {
            let l = self.read_storage(left, a.span, None)?;
            let r = self.expr(b, Some(&ty))?;
            return Ok(self.value(Ty::Bool, Rvalue::Binary(op.into(), l, r), span));
        }
        let (interface, method) = if matches!(op, "==" | "!=") {
            ("Eq", "equals")
        } else {
            ("Ord", "less")
        };
        let key =
            self.resolve_method_for_ty(&self.inf.defaulted(&ty), method, Some(interface), span)?;
        // Borrow each operand before reversing a comparison, never reverse evaluation.
        let l = self.borrow_storage(left, false, None, a.span)?;
        let r = self.borrow_expr(b, false, Some(&ty.clone().reference(false)), b.span)?;
        self.expect(r, &ty.reference(false), b.span)?;
        let (receiver, arg) = if matches!(op, ">" | "<=") {
            (r, l)
        } else {
            (l, r)
        };
        let obj = Storage::temp(receiver, self.ty(receiver)).deref(span, false)?;
        self.scopes.push(Scope::default());
        self.scopes
            .last_mut()
            .unwrap()
            .names
            .insert("__rhs".into(), arg);
        let result = self.invoke(
            &key,
            Some(obj),
            &[(None, Expr::new(ExprKind::Name("__rhs".into()), b.span))],
            span,
        );
        let temps = self.scopes.pop().unwrap();
        self.scopes.last_mut().unwrap().locals.extend(temps.locals);
        let result = result?;
        self.expect(result, &Ty::Bool, span)?;
        Ok(if matches!(op, "!=" | ">=" | "<=") {
            self.value(Ty::Bool, Rvalue::Unary("not".into(), result), span)
        } else {
            result
        })
    }
}
