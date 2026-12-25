//! Checked lowering for `std.channel` host intrinsics (`__chan.*`).
use super::expr::arity;
use super::*;
use crate::concurrency::builtin_concurrency_adt;

fn sibling_adt(current: &str, target: &str) -> String {
    if let Some(rest) = current.strip_prefix("__lib")
        && let Some((id, _)) = rest.split_once('_')
    {
        format!("__lib{id}_{target}")
    } else {
        target.to_owned()
    }
}

impl Checker<'_> {
    fn chan_expect_adt<'b>(
        &self,
        ty: &'b Ty,
        want: &str,
        span: Span,
    ) -> DResult<(&'b str, &'b [Ty])> {
        if let Ty::Adt(name, args) = ty
            && builtin_concurrency_adt(self.world, name) == Some(want)
        {
            return Ok((name.as_str(), args.as_slice()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '{want}', found '{ty}'"),
        ))
    }

    fn chan_expect_ref_adt(
        &self,
        ty: &Ty,
        want: &str,
        need_mut: bool,
        span: Span,
    ) -> DResult<(String, Vec<Ty>)> {
        if let Ty::Ref(mutable, inner) = ty
            && (!need_mut || *mutable)
        {
            let (name, args) = self.chan_expect_adt(inner, want, span)?;
            return Ok((name.to_owned(), args.to_vec()));
        }
        let prefix = if need_mut { "&mut " } else { "&" };
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '{prefix}{want}', found '{ty}'"),
        ))
    }

    fn chan_expect_endpoint_ref(&self, ty: &Ty, span: Span) -> DResult<(String, Vec<Ty>)> {
        if let Ty::Ref(_, inner) = ty
            && let Ty::Adt(name, args) = inner.as_ref()
            && matches!(
                builtin_concurrency_adt(self.world, name),
                Some("Sender" | "Receiver")
            )
        {
            return Ok((name.clone(), args.clone()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '&Sender' or '&Receiver', found '{ty}'"),
        ))
    }

    fn chan_expected_pair(
        &mut self,
        expected: Option<&Ty>,
        tx_kind: &str,
        rx_kind: &str,
        span: Span,
    ) -> DResult<(String, String, Ty)> {
        let Some(t) = expected.map(|t| self.inf.resolve(t)) else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("cannot infer target type '({tx_kind}[T], {rx_kind}[T])'"),
            ));
        };
        let Ty::Tuple(ref parts) = t else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '({tx_kind}[T], {rx_kind}[T])', found '{t}'"),
            ));
        };
        if parts.len() != 2 {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '({tx_kind}[T], {rx_kind}[T])', found '{t}'"),
            ));
        }
        let (tx_name, tx_args) = self.chan_expect_adt(&parts[0], tx_kind, span)?;
        let (rx_name, rx_args) = self.chan_expect_adt(&parts[1], rx_kind, span)?;
        if tx_args.len() != 1 || rx_args.len() != 1 {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("{tx_kind} and {rx_kind} require 1 type argument"),
            ));
        }
        self.inf.unify(&tx_args[0], &rx_args[0], span)?;
        let elem = self.inf.resolve(&tx_args[0]);
        Ok((tx_name.to_owned(), rx_name.to_owned(), elem))
    }

    fn chan_expected_adt(
        &self,
        expected: Option<&Ty>,
        want: &str,
        span: Span,
    ) -> DResult<(String, Vec<Ty>)> {
        if let Some(t) = expected.map(|t| self.inf.resolve(t)) {
            let (name, args) = self.chan_expect_adt(&t, want, span)?;
            return Ok((name.to_owned(), args.to_vec()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("cannot infer target type '{want}'"),
        ))
    }

    fn chan_require_send(&self, ty: &Ty, span: Span) -> DResult<()> {
        if !self.world.is_send(ty) {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("'{ty}' cannot be sent across threads"),
            ));
        }
        Ok(())
    }

    pub(super) fn channel_host_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Std, span, "std.channel")?;
        if args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected positional arguments",
            ));
        }
        let u64_ty = Ty::Int(Int {
            signed: false,
            bits: 64,
        });

        match method {
            // ---------------------------------------------------------------
            // MPMC channel creation and cloning
            // ---------------------------------------------------------------
            "bounded" => {
                arity(args.len(), 1, span)?;
                let cap = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                let (tx_name, rx_name, elem) =
                    self.chan_expected_pair(expected, "Sender", "Receiver", span)?;
                self.chan_require_send(&elem, span)?;
                let out = Ty::Tuple(vec![
                    Ty::adt(&tx_name, vec![elem.clone()]),
                    Ty::adt(&rx_name, vec![elem]),
                ]);
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::Bounded), vec![cap]),
                    span,
                ))
            }
            "unbounded" => {
                arity(args.len(), 0, span)?;
                let (tx_name, rx_name, elem) =
                    self.chan_expected_pair(expected, "Sender", "Receiver", span)?;
                self.chan_require_send(&elem, span)?;
                let out = Ty::Tuple(vec![
                    Ty::adt(&tx_name, vec![elem.clone()]),
                    Ty::adt(&rx_name, vec![elem]),
                ]);
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::Unbounded), vec![]),
                    span,
                ))
            }
            "sender_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.chan_expect_ref_adt(&recv_ty, "Sender", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::SenderClone), vec![recv]),
                    span,
                ))
            }
            "receiver_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.chan_expect_ref_adt(&recv_ty, "Receiver", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::ReceiverClone), vec![recv]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // MPMC send / recv
            // ---------------------------------------------------------------
            "send" | "try_send" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.chan_expect_ref_adt(&recv_ty, "Sender", false, span)?;
                let elem = targs[0].clone();
                self.chan_require_send(&elem, args[1].1.span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let (op, err_name) = if method == "send" {
                    (ChanOp::Send, "SendError")
                } else {
                    (ChanOp::TrySend, "TrySendError")
                };
                let err_ty = Ty::adt(&sibling_adt(&adt, err_name), vec![elem]);
                Ok(self.value(
                    Ty::result(Ty::Unit, err_ty),
                    Rvalue::Builtin(Builtin::Channel(op), vec![recv, val]),
                    span,
                ))
            }
            "send_timeout_ms" => {
                arity(args.len(), 3, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.chan_expect_ref_adt(&recv_ty, "Sender", false, span)?;
                let elem = targs[0].clone();
                self.chan_require_send(&elem, args[1].1.span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let ms = self.expr(&args[2].1, Some(&u64_ty))?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "SendTimeoutError"), vec![elem]);
                Ok(self.value(
                    Ty::result(Ty::Unit, err_ty),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::SendTimeoutMs), vec![recv, val, ms]),
                    span,
                ))
            }
            "recv" | "try_recv" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.chan_expect_ref_adt(&recv_ty, "Receiver", false, span)?;
                let (op, err_name) = if method == "recv" {
                    (ChanOp::Recv, "RecvError")
                } else {
                    (ChanOp::TryRecv, "TryRecvError")
                };
                let err_ty = Ty::adt(&sibling_adt(&adt, err_name), vec![]);
                Ok(self.value(
                    Ty::result(targs[0].clone(), err_ty),
                    Rvalue::Builtin(Builtin::Channel(op), vec![recv]),
                    span,
                ))
            }
            "recv_timeout_ms" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) = self.chan_expect_ref_adt(&recv_ty, "Receiver", false, span)?;
                let ms = self.expr(&args[1].1, Some(&u64_ty))?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "RecvTimeoutError"), vec![]);
                Ok(self.value(
                    Ty::result(targs[0].clone(), err_ty),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::RecvTimeoutMs), vec![recv, ms]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // MPMC inspection and close
            // ---------------------------------------------------------------
            "len" | "capacity" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.chan_expect_endpoint_ref(&recv_ty, span)?;
                let op = if method == "len" {
                    ChanOp::Len
                } else {
                    ChanOp::Capacity
                };
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Channel(op), vec![recv]),
                    span,
                ))
            }
            "is_disconnected" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.chan_expect_endpoint_ref(&recv_ty, span)?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::IsDisconnected), vec![recv]),
                    span,
                ))
            }
            "close_sender" => {
                arity(args.len(), 1, span)?;
                let tx = self.expr(&args[0].1, None)?;
                let tx_ty = self.ty(tx);
                self.chan_expect_adt(&tx_ty, "Sender", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::CloseSender), vec![tx]),
                    span,
                ))
            }
            "close_receiver" => {
                arity(args.len(), 1, span)?;
                let rx = self.expr(&args[0].1, None)?;
                let rx_ty = self.ty(rx);
                self.chan_expect_adt(&rx_ty, "Receiver", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::CloseReceiver), vec![rx]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Oneshot channel
            // ---------------------------------------------------------------
            "oneshot_new" => {
                arity(args.len(), 0, span)?;
                let (tx_name, rx_name, elem) =
                    self.chan_expected_pair(expected, "OneshotSender", "OneshotReceiver", span)?;
                self.chan_require_send(&elem, span)?;
                let out = Ty::Tuple(vec![
                    Ty::adt(&tx_name, vec![elem.clone()]),
                    Ty::adt(&rx_name, vec![elem]),
                ]);
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::OneshotNew), vec![]),
                    span,
                ))
            }
            "oneshot_send" => {
                arity(args.len(), 2, span)?;
                let tx = self.expr(&args[0].1, None)?;
                let tx_ty = self.ty(tx);
                let (adt, targs) = self.chan_expect_adt(&tx_ty, "OneshotSender", span)?;
                let elem = targs[0].clone();
                self.chan_require_send(&elem, args[1].1.span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let err_ty = Ty::adt(&sibling_adt(adt, "SendError"), vec![elem]);
                Ok(self.value(
                    Ty::result(Ty::Unit, err_ty),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::OneshotSend), vec![tx, val]),
                    span,
                ))
            }
            "oneshot_recv" => {
                arity(args.len(), 1, span)?;
                let rx = self.expr(&args[0].1, None)?;
                let rx_ty = self.ty(rx);
                let (adt, targs) = self.chan_expect_adt(&rx_ty, "OneshotReceiver", span)?;
                let err_ty = Ty::adt(&sibling_adt(adt, "RecvError"), vec![]);
                Ok(self.value(
                    Ty::result(targs[0].clone(), err_ty),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::OneshotRecv), vec![rx]),
                    span,
                ))
            }
            "oneshot_try_recv" => {
                arity(args.len(), 1, span)?;
                let rx = self.expr(&args[0].1, None)?;
                let rx_ty = self.ty(rx);
                let (adt, targs) =
                    self.chan_expect_ref_adt(&rx_ty, "OneshotReceiver", true, span)?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "TryRecvError"), vec![]);
                Ok(self.value(
                    Ty::result(targs[0].clone(), err_ty),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::OneshotTryRecv), vec![rx]),
                    span,
                ))
            }
            "oneshot_recv_timeout_ms" => {
                arity(args.len(), 2, span)?;
                let rx = self.expr(&args[0].1, None)?;
                let rx_ty = self.ty(rx);
                let (adt, targs) =
                    self.chan_expect_ref_adt(&rx_ty, "OneshotReceiver", true, span)?;
                let ms = self.expr(&args[1].1, Some(&u64_ty))?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "RecvTimeoutError"), vec![]);
                Ok(self.value(
                    Ty::result(targs[0].clone(), err_ty),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::OneshotRecvTimeoutMs), vec![rx, ms]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Select
            // ---------------------------------------------------------------
            "select_new" => {
                arity(args.len(), 0, span)?;
                let (adt, _) = self.chan_expected_adt(expected, "Select", span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Channel(ChanOp::SelectNew), vec![]),
                    span,
                ))
            }
            "select_add_recv" => {
                arity(args.len(), 2, span)?;
                let sel = self.expr(&args[0].1, None)?;
                let sel_ty = self.ty(sel);
                self.chan_expect_ref_adt(&sel_ty, "Select", true, span)?;
                let rx = self.expr(&args[1].1, None)?;
                let rx_ty = self.ty(rx);
                self.chan_expect_ref_adt(&rx_ty, "Receiver", false, args[1].1.span)?;
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::SelectAddRecv), vec![sel, rx]),
                    span,
                ))
            }
            "select_ready" | "select_try_ready" => {
                arity(args.len(), 1, span)?;
                let sel = self.expr(&args[0].1, None)?;
                let sel_ty = self.ty(sel);
                self.chan_expect_ref_adt(&sel_ty, "Select", false, span)?;
                let op = if method == "select_ready" {
                    ChanOp::SelectReady
                } else {
                    ChanOp::SelectTryReady
                };
                Ok(self.value(
                    Ty::option(Ty::USIZE),
                    Rvalue::Builtin(Builtin::Channel(op), vec![sel]),
                    span,
                ))
            }
            "select_ready_timeout_ms" => {
                arity(args.len(), 2, span)?;
                let sel = self.expr(&args[0].1, None)?;
                let sel_ty = self.ty(sel);
                self.chan_expect_ref_adt(&sel_ty, "Select", false, span)?;
                let ms = self.expr(&args[1].1, Some(&u64_ty))?;
                Ok(self.value(
                    Ty::option(Ty::USIZE),
                    Rvalue::Builtin(
                        Builtin::Channel(ChanOp::SelectReadyTimeoutMs),
                        vec![sel, ms],
                    ),
                    span,
                ))
            }
            "select_drop" => {
                arity(args.len(), 1, span)?;
                let sel = self.expr(&args[0].1, None)?;
                let sel_ty = self.ty(sel);
                self.chan_expect_adt(&sel_ty, "Select", span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Channel(ChanOp::SelectDrop), vec![sel]),
                    span,
                ))
            }
            _ => Err(unknown(method, span)),
        }
    }
}
