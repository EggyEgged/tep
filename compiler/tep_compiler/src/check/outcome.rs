//! Lower the eager outcome helpers to the same tagged branches and transfers as
//! pattern matching. Fallback arguments are evaluated before testing the tag.
use super::expr::arity;
use super::place::Storage;
use super::*;

impl Checker<'_> {
    pub(super) fn outcome_method(
        &mut self,
        obj: &Storage,
        name: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Option<Local>> {
        let Ty::Adt(adt, fields) = self.inf.resolve(&obj.ty) else {
            return Ok(None);
        };
        let option = adt == "Option";
        let success = usize::from(option);
        let test = match (option, name) {
            (true, "is_some") | (false, "is_ok") => Some(success),
            (true, "is_none") | (false, "is_err") => Some(1 - success),
            _ => None,
        };
        if let Some(tag) = test {
            arity(args.len(), 0, span)?;
            return Ok(Some(self.has_tag(&obj.place, tag, span)));
        }
        let item = &fields[0];
        let want = match name {
            "unwrap_or" => Some(item.clone()),
            "expect" => Some(Ty::text()),
            "ok_or" if option => None,
            _ => return Ok(None),
        };
        arity(args.len(), 1, span)?;
        let receiver = self.read_storage(obj.clone(), span, None)?;
        let arg = self.expr(&args[0].1, want.as_ref())?;
        let output = if name == "ok_or" {
            Ty::result(item.clone(), self.ty(arg))
        } else {
            item.clone()
        };
        let result = self.local(output, span);
        let good = self.has_tag(&Place::new(receiver), success, span);
        let yes = self.new_block();
        let no = self.new_block();
        let done = self.new_block();
        self.end(Term::If(good, yes, no));

        self.current = yes;
        let payload = self.take_payload(receiver, success, span);
        let value = if name == "ok_or" {
            Rvalue::Aggregate(Some(0), vec![payload])
        } else {
            Rvalue::Read(Place::new(payload))
        };
        self.set(result, value, span);
        self.emit(Op::End(arg), span);
        self.jump(done);

        self.current = no;
        if name == "expect" {
            self.value(Ty::Never, Rvalue::Builtin(Builtin::Panic, vec![arg]), span);
        } else {
            let fallback = if name == "ok_or" {
                Rvalue::Aggregate(Some(1), vec![arg])
            } else {
                Rvalue::Read(Place::new(arg))
            };
            self.set(result, fallback, span);
            self.emit(Op::End(receiver), span);
            self.jump(done);
        }
        self.current = done;
        Ok(Some(result))
    }
}
