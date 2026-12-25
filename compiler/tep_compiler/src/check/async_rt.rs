//! Checked lowering for `std.task` host intrinsics (`__task.*`).
use super::expr::arity;
use super::*;
use crate::concurrency::builtin_concurrency_adt;

pub(super) fn sibling_adt(current: &str, target: &str) -> String {
    if let Some(rest) = current.strip_prefix("__lib")
        && let Some((id, _)) = rest.split_once('_')
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
    {
        format!("__lib{id}_{target}")
    } else {
        target.to_owned()
    }
}

impl Checker<'_> {
    fn async_expect_adt<'b>(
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

    fn async_expect_ref_adt(
        &self,
        ty: &Ty,
        want: &str,
        need_mut: bool,
        span: Span,
    ) -> DResult<(String, Vec<Ty>)> {
        if let Ty::Ref(mutable, inner) = ty
            && (!need_mut || *mutable)
        {
            let (name, args) = self.async_expect_adt(inner, want, span)?;
            return Ok((name.to_owned(), args.to_vec()));
        }
        let prefix = if need_mut { "&mut " } else { "&" };
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '{prefix}{want}', found '{ty}'"),
        ))
    }

    fn async_expect_future(&self, ty: &Ty, span: Span) -> DResult<(String, Ty, bool)> {
        match ty {
            Ty::Future(info) => Ok(("Future".to_owned(), info.output.clone(), info.send)),
            Ty::Adt(name, args) if args.len() == 1 => {
                match builtin_concurrency_adt(self.world, name) {
                    Some("Future") => Ok((name.clone(), args[0].clone(), true)),
                    Some("LocalFuture") => Ok((name.clone(), args[0].clone(), false)),
                    _ => Err(Diagnostic::new(
                        "E0301",
                        span,
                        format!("expected a Future, found '{ty}'"),
                    )),
                }
            }
            _ => Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected a Future, found '{ty}'"),
            )),
        }
    }

    fn async_expected_adt(
        &self,
        expected: Option<&Ty>,
        want: &str,
        span: Span,
    ) -> DResult<(String, Vec<Ty>)> {
        if let Some(t) = expected.map(|t| self.inf.resolve(t)) {
            let (name, args) = self.async_expect_adt(&t, want, span)?;
            return Ok((name.to_owned(), args.to_vec()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("cannot infer target type '{want}'"),
        ))
    }

    fn async_expected_future_adt(
        &self,
        expected: Option<&Ty>,
        want_send: bool,
        span: Span,
    ) -> DResult<(String, Ty)> {
        if let Some(t) = expected.map(|t| self.inf.resolve(t))
            && let Ty::Adt(name, args) = &t
            && args.len() == 1
        {
            match builtin_concurrency_adt(self.world, name) {
                Some("Future") => return Ok((name.clone(), args[0].clone())),
                Some("LocalFuture") if !want_send => return Ok((name.clone(), args[0].clone())),
                _ => {}
            }
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            if want_send {
                "cannot infer target type 'Future[T]'"
            } else {
                "cannot infer target type 'Future[T]' or 'LocalFuture[T]'"
            },
        ))
    }

    fn async_expected_pair(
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
        let (tx_name, tx_args) = self.async_expect_adt(&parts[0], tx_kind, span)?;
        let (rx_name, rx_args) = self.async_expect_adt(&parts[1], rx_kind, span)?;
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

    fn async_expect_chan_endpoint_ref(&self, ty: &Ty, span: Span) -> DResult<(String, Vec<Ty>)> {
        if let Ty::Ref(_, inner) = ty
            && let Ty::Adt(name, args) = inner.as_ref()
            && matches!(
                builtin_concurrency_adt(self.world, name),
                Some("AsyncSender" | "AsyncReceiver")
            )
        {
            return Ok((name.clone(), args.clone()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            format!("expected '&AsyncSender' or '&AsyncReceiver', found '{ty}'"),
        ))
    }

    fn async_require_send(&self, ty: &Ty, span: Span) -> DResult<()> {
        if !self.world.is_send(ty) {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("'{ty}' cannot be sent across threads"),
            ));
        }
        Ok(())
    }

    fn async_require_static(&self, ty: &Ty, span: Span) -> DResult<()> {
        if !self.world.is_static_ty(ty) || self.world.has_ref(ty) {
            return Err(Diagnostic::new(
                "E0411",
                span,
                format!("'{ty}' does not satisfy the 'static bound"),
            ));
        }
        Ok(())
    }

    /// Zero-cost coercion from an `async fn` future (`Ty::Future`) to `Future[T]` or
    /// `LocalFuture[T]`. Keeps the source local intact with its `Ty::Future` metadata so
    /// `async_lower::lower_async_functions` can enforce propagated `Send` / `'static` bounds.
    pub(super) fn async_coerce_future(
        &mut self,
        val: Local,
        expected: &Ty,
        span: Span,
    ) -> DResult<Local> {
        let actual = self.ty(val);
        let want = self.inf.resolve(expected);
        let Ty::Future(info) = actual else {
            return Ok(val);
        };
        let Ty::Adt(name, args) = want else {
            return Ok(val);
        };
        if args.len() != 1 {
            return Ok(val);
        }
        let kind = match builtin_concurrency_adt(self.world, &name) {
            Some(k @ ("Future" | "LocalFuture")) => k,
            _ => return Ok(val),
        };
        if kind == "Future" && !info.send {
            return Err(Diagnostic::new(
                "E0505",
                span,
                format!("future '{}' cannot be sent across threads", info.symbol),
            ));
        }
        self.inf.unify(&args[0], &info.output, span)?;
        let out_ty = Ty::adt(&name, vec![self.inf.resolve(&args[0])]);
        Ok(self.value(
            out_ty,
            Rvalue::Builtin(Builtin::Async(AsyncOp::BoxFuture), vec![val]),
            span,
        ))
    }

    pub(super) fn async_host_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Std, span, "std.task")?;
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
            // Runtime lifecycle
            // ---------------------------------------------------------------
            "rt_current_thread" => {
                arity(args.len(), 0, span)?;
                let (adt, _) = self.async_expected_adt(expected, "Runtime", span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::RuntimeCurrentThread), vec![]),
                    span,
                ))
            }
            "rt_multi_thread" => {
                arity(args.len(), 1, span)?;
                let workers = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                let (adt, _) = self.async_expected_adt(expected, "Runtime", span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::RuntimeMultiThread), vec![workers]),
                    span,
                ))
            }
            "rt_block_on" => {
                arity(args.len(), 2, span)?;
                let rt = self.expr(&args[0].1, None)?;
                let rt_ty = self.ty(rt);
                self.async_expect_ref_adt(&rt_ty, "Runtime", false, args[0].1.span)?;
                let fut = self.expr(&args[1].1, None)?;
                let fut_ty = self.ty(fut);
                let (_, out_ty, _) = self.async_expect_future(&fut_ty, args[1].1.span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::RuntimeBlockOn), vec![rt, fut]),
                    span,
                ))
            }
            "rt_shutdown" => {
                arity(args.len(), 1, span)?;
                let rt = self.expr(&args[0].1, None)?;
                let rt_ty = self.ty(rt);
                self.async_expect_ref_adt(&rt_ty, "Runtime", false, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::RuntimeShutdown), vec![rt]),
                    span,
                ))
            }
            "block_on" | "block_on_local" => {
                arity(args.len(), 1, span)?;
                let fut = self.expr(&args[0].1, None)?;
                let fut_ty = self.ty(fut);
                let (_, out_ty, _) = self.async_expect_future(&fut_ty, args[0].1.span)?;
                let op = if method == "block_on" {
                    AsyncOp::BlockOn
                } else {
                    AsyncOp::BlockOnLocal
                };
                Ok(self.value(out_ty, Rvalue::Builtin(Builtin::Async(op), vec![fut]), span))
            }

            // ---------------------------------------------------------------
            // Task spawning and handle operations
            // ---------------------------------------------------------------
            "spawn" | "spawn_local" => {
                let is_local = method == "spawn_local";
                let (call_args, fut) = match args.len() {
                    1 => {
                        let f = self.expr(&args[0].1, None)?;
                        (vec![f], f)
                    }
                    2 => {
                        let rt = self.expr(&args[0].1, None)?;
                        let rt_ty = self.ty(rt);
                        self.async_expect_ref_adt(&rt_ty, "Runtime", false, args[0].1.span)?;
                        let f = self.expr(&args[1].1, None)?;
                        (vec![rt, f], f)
                    }
                    _ => return Err(Diagnostic::new("E0301", span, "expected 1 or 2 arguments")),
                };
                let fut_span = args[args.len() - 1].1.span;
                let fut_ty = self.ty(fut);
                let (_, elem, fut_send) = self.async_expect_future(&fut_ty, fut_span)?;
                self.async_require_static(&fut_ty, fut_span)?;
                self.async_require_static(&elem, fut_span)?;
                if !is_local {
                    if !fut_send {
                        return Err(Diagnostic::new(
                            "E0505",
                            fut_span,
                            format!("'{fut_ty}' cannot be sent across threads"),
                        ));
                    }
                    self.async_require_send(&fut_ty, fut_span)?;
                    self.async_require_send(&elem, fut_span)?;
                }
                let (task_adt, task_args) = self.async_expected_adt(expected, "Task", span)?;
                if task_args.len() != 1 {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        "Task requires 1 type argument",
                    ));
                }
                self.inf.unify(&task_args[0], &elem, span)?;
                let resolved_elem = self.inf.resolve(&task_args[0]);
                let op = if is_local {
                    AsyncOp::SpawnLocal
                } else {
                    AsyncOp::Spawn
                };
                Ok(self.value(
                    Ty::adt(&task_adt, vec![resolved_elem]),
                    Rvalue::Builtin(Builtin::Async(op), call_args),
                    span,
                ))
            }
            "task_join" => {
                arity(args.len(), 1, span)?;
                let task = self.expr(&args[0].1, None)?;
                let task_ty = self.ty(task);
                let (adt, targs) = self.async_expect_adt(&task_ty, "Task", span)?;
                let elem = targs[0].clone();
                let fut_adt = sibling_adt(adt, "Future");
                Ok(self.value(
                    Ty::adt(&fut_adt, vec![elem]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::TaskJoin), vec![task]),
                    span,
                ))
            }
            "task_cancel" => {
                arity(args.len(), 1, span)?;
                let task = self.expr(&args[0].1, None)?;
                let task_ty = self.ty(task);
                self.async_expect_ref_adt(&task_ty, "Task", false, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::TaskCancel), vec![task]),
                    span,
                ))
            }
            "task_is_finished" => {
                arity(args.len(), 1, span)?;
                let task = self.expr(&args[0].1, None)?;
                let task_ty = self.ty(task);
                self.async_expect_ref_adt(&task_ty, "Task", false, span)?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::TaskIsFinished), vec![task]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Timers & combinators
            // ---------------------------------------------------------------
            "yield_now" => {
                arity(args.len(), 0, span)?;
                let (adt, elem) = self.async_expected_future_adt(expected, true, span)?;
                self.inf.unify(&elem, &Ty::Unit, span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![Ty::Unit]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::YieldNow), vec![]),
                    span,
                ))
            }
            "sleep_ms" | "sleep_ns" => {
                arity(args.len(), 1, span)?;
                let dur = self.expr(&args[0].1, Some(&u64_ty))?;
                let (adt, elem) = self.async_expected_future_adt(expected, true, span)?;
                self.inf.unify(&elem, &Ty::Unit, span)?;
                let op = if method == "sleep_ms" {
                    AsyncOp::SleepMs
                } else {
                    AsyncOp::SleepNs
                };
                Ok(self.value(
                    Ty::adt(&adt, vec![Ty::Unit]),
                    Rvalue::Builtin(Builtin::Async(op), vec![dur]),
                    span,
                ))
            }
            "timeout_ms" => {
                arity(args.len(), 2, span)?;
                let ms = self.expr(&args[0].1, Some(&u64_ty))?;
                let fut = self.expr(&args[1].1, None)?;
                let fut_ty = self.ty(fut);
                let (fut_adt, elem, is_send) = self.async_expect_future(&fut_ty, args[1].1.span)?;
                let (out_adt, out_arg) = self.async_expected_future_adt(expected, is_send, span)?;
                let err_name = if out_adt == "Future" {
                    sibling_adt(&fut_adt, "TimeoutError")
                } else {
                    sibling_adt(&out_adt, "TimeoutError")
                };
                let res_ty = Ty::result(elem, Ty::adt(&err_name, vec![]));
                self.inf.unify(&out_arg, &res_ty, span)?;
                Ok(self.value(
                    Ty::adt(&out_adt, vec![res_ty]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::Timeout), vec![ms, fut]),
                    span,
                ))
            }
            "join2" => {
                arity(args.len(), 2, span)?;
                let a = self.expr(&args[0].1, None)?;
                let a_ty = self.ty(a);
                let (_, a_out, a_send) = self.async_expect_future(&a_ty, args[0].1.span)?;
                let b = self.expr(&args[1].1, None)?;
                let b_ty = self.ty(b);
                let (_, b_out, b_send) = self.async_expect_future(&b_ty, args[1].1.span)?;
                let (out_adt, out_arg) =
                    self.async_expected_future_adt(expected, a_send && b_send, span)?;
                let tup = Ty::Tuple(vec![a_out, b_out]);
                self.inf.unify(&out_arg, &tup, span)?;
                Ok(self.value(
                    Ty::adt(&out_adt, vec![tup]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::Join2), vec![a, b]),
                    span,
                ))
            }
            "join_all" => {
                arity(args.len(), 1, span)?;
                let vec_id = self.expr(&args[0].1, None)?;
                let vec_ty = self.ty(vec_id);
                let Ty::Adt(vn, vargs) = &vec_ty else {
                    return Err(Diagnostic::new(
                        "E0301",
                        args[0].1.span,
                        format!("expected 'Vec[Future[T]]', found '{vec_ty}'"),
                    ));
                };
                if vn != "Vec" || vargs.len() != 1 {
                    return Err(Diagnostic::new(
                        "E0301",
                        args[0].1.span,
                        format!("expected 'Vec[Future[T]]', found '{vec_ty}'"),
                    ));
                }
                let (_, elem, is_send) = self.async_expect_future(&vargs[0], args[0].1.span)?;
                let (out_adt, out_arg) = self.async_expected_future_adt(expected, is_send, span)?;
                let res_vec = Ty::adt("Vec", vec![elem]);
                self.inf.unify(&out_arg, &res_vec, span)?;
                Ok(self.value(
                    Ty::adt(&out_adt, vec![res_vec]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::JoinAll), vec![vec_id]),
                    span,
                ))
            }
            "select2" => {
                arity(args.len(), 2, span)?;
                let a = self.expr(&args[0].1, None)?;
                let a_ty = self.ty(a);
                let (_, a_out, a_send) = self.async_expect_future(&a_ty, args[0].1.span)?;
                let b = self.expr(&args[1].1, None)?;
                let b_ty = self.ty(b);
                let (_, b_out, b_send) = self.async_expect_future(&b_ty, args[1].1.span)?;
                let (out_adt, out_arg) =
                    self.async_expected_future_adt(expected, a_send && b_send, span)?;
                let either = Ty::adt(&sibling_adt(&out_adt, "Either"), vec![a_out, b_out]);
                self.inf.unify(&out_arg, &either, span)?;
                Ok(self.value(
                    Ty::adt(&out_adt, vec![either]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::Select2), vec![a, b]),
                    span,
                ))
            }
            "box_future" => {
                arity(args.len(), 1, span)?;
                let f = self.expr(&args[0].1, None)?;
                let f_ty = self.ty(f);
                let (_, elem, is_send) = self.async_expect_future(&f_ty, args[0].1.span)?;
                let (out_adt, out_arg) = self.async_expected_future_adt(expected, is_send, span)?;
                self.inf.unify(&out_arg, &elem, span)?;
                Ok(self.value(
                    Ty::adt(&out_adt, vec![self.inf.resolve(&out_arg)]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::BoxFuture), vec![f]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // CancellationToken
            // ---------------------------------------------------------------
            "cancel_new" => {
                arity(args.len(), 0, span)?;
                let (adt, _) = self.async_expected_adt(expected, "CancellationToken", span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::CancelTokenNew), vec![]),
                    span,
                ))
            }
            "cancel_child" => {
                arity(args.len(), 1, span)?;
                let tok = self.expr(&args[0].1, None)?;
                let tok_ty = self.ty(tok);
                let (adt, _) =
                    self.async_expect_ref_adt(&tok_ty, "CancellationToken", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, vec![]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::CancelTokenChild), vec![tok]),
                    span,
                ))
            }
            "cancel_cancel" => {
                arity(args.len(), 1, span)?;
                let tok = self.expr(&args[0].1, None)?;
                let tok_ty = self.ty(tok);
                self.async_expect_ref_adt(&tok_ty, "CancellationToken", false, span)?;
                Ok(self.value(
                    Ty::Unit,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::CancelTokenCancel), vec![tok]),
                    span,
                ))
            }
            "cancel_is_cancelled" => {
                arity(args.len(), 1, span)?;
                let tok = self.expr(&args[0].1, None)?;
                let tok_ty = self.ty(tok);
                self.async_expect_ref_adt(&tok_ty, "CancellationToken", false, span)?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::CancelTokenIsCancelled), vec![tok]),
                    span,
                ))
            }
            "cancel_cancelled" => {
                arity(args.len(), 1, span)?;
                let tok = self.expr(&args[0].1, None)?;
                let tok_ty = self.ty(tok);
                let (adt, _) =
                    self.async_expect_ref_adt(&tok_ty, "CancellationToken", false, span)?;
                let fut_adt = sibling_adt(&adt, "Future");
                Ok(self.value(
                    Ty::adt(&fut_adt, vec![Ty::Unit]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::CancelTokenCancelled), vec![tok]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // AsyncMutex
            // ---------------------------------------------------------------
            "mutex_new" => {
                arity(args.len(), 1, span)?;
                let (adt, targs) = self.async_expected_adt(expected, "AsyncMutex", span)?;
                if targs.len() != 1 {
                    return Err(Diagnostic::new(
                        "E0301",
                        span,
                        "AsyncMutex requires 1 type argument",
                    ));
                }
                let val = self.expr(&args[0].1, Some(&targs[0]))?;
                let elem = self.inf.resolve(&targs[0]);
                Ok(self.value(
                    Ty::adt(&adt, vec![elem]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncMutexNew), vec![val]),
                    span,
                ))
            }
            "mutex_lock" => {
                arity(args.len(), 1, span)?;
                let m = self.expr(&args[0].1, None)?;
                let m_ty = self.ty(m);
                let (adt, targs) = self.async_expect_ref_adt(&m_ty, "AsyncMutex", false, span)?;
                let guard_ty = Ty::adt(&sibling_adt(&adt, "AsyncMutexGuard"), targs);
                let fut_adt = sibling_adt(&adt, "Future");
                Ok(self.value(
                    Ty::adt(&fut_adt, vec![guard_ty]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncMutexLock), vec![m]),
                    span,
                ))
            }
            "mutex_try_lock" => {
                arity(args.len(), 1, span)?;
                let m = self.expr(&args[0].1, None)?;
                let m_ty = self.ty(m);
                let (adt, targs) = self.async_expect_ref_adt(&m_ty, "AsyncMutex", false, span)?;
                let guard_ty = Ty::adt(&sibling_adt(&adt, "AsyncMutexGuard"), targs);
                Ok(self.value(
                    Ty::option(guard_ty),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncMutexTryLock), vec![m]),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // AsyncChannel
            // ---------------------------------------------------------------
            "chan_bounded" => {
                arity(args.len(), 1, span)?;
                let cap = self.expr(&args[0].1, Some(&Ty::USIZE))?;
                let (tx_name, rx_name, elem) =
                    self.async_expected_pair(expected, "AsyncSender", "AsyncReceiver", span)?;
                self.async_require_send(&elem, span)?;
                let out = Ty::Tuple(vec![
                    Ty::adt(&tx_name, vec![elem.clone()]),
                    Ty::adt(&rx_name, vec![elem]),
                ]);
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanBounded), vec![cap]),
                    span,
                ))
            }
            "chan_unbounded" => {
                arity(args.len(), 0, span)?;
                let (tx_name, rx_name, elem) =
                    self.async_expected_pair(expected, "AsyncSender", "AsyncReceiver", span)?;
                self.async_require_send(&elem, span)?;
                let out = Ty::Tuple(vec![
                    Ty::adt(&tx_name, vec![elem.clone()]),
                    Ty::adt(&rx_name, vec![elem]),
                ]);
                Ok(self.value(
                    out,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanUnbounded), vec![]),
                    span,
                ))
            }
            "chan_sender_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) =
                    self.async_expect_ref_adt(&recv_ty, "AsyncSender", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanSenderClone), vec![recv]),
                    span,
                ))
            }
            "chan_receiver_clone" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) =
                    self.async_expect_ref_adt(&recv_ty, "AsyncReceiver", false, span)?;
                Ok(self.value(
                    Ty::adt(&adt, targs),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanReceiverClone), vec![recv]),
                    span,
                ))
            }
            "chan_send" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) =
                    self.async_expect_ref_adt(&recv_ty, "AsyncSender", false, span)?;
                let elem = targs[0].clone();
                self.async_require_send(&elem, args[1].1.span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "SendError"), vec![elem]);
                let fut_adt = sibling_adt(&adt, "Future");
                Ok(self.value(
                    Ty::adt(&fut_adt, vec![Ty::result(Ty::Unit, err_ty)]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanSend), vec![recv, val]),
                    span,
                ))
            }
            "chan_try_send" => {
                arity(args.len(), 2, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) =
                    self.async_expect_ref_adt(&recv_ty, "AsyncSender", false, span)?;
                let elem = targs[0].clone();
                self.async_require_send(&elem, args[1].1.span)?;
                let val = self.expr(&args[1].1, Some(&elem))?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "TrySendError"), vec![elem]);
                Ok(self.value(
                    Ty::result(Ty::Unit, err_ty),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanTrySend), vec![recv, val]),
                    span,
                ))
            }
            "chan_recv" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) =
                    self.async_expect_ref_adt(&recv_ty, "AsyncReceiver", false, span)?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "RecvError"), vec![]);
                let fut_adt = sibling_adt(&adt, "Future");
                Ok(self.value(
                    Ty::adt(&fut_adt, vec![Ty::result(targs[0].clone(), err_ty)]),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanRecv), vec![recv]),
                    span,
                ))
            }
            "chan_try_recv" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                let (adt, targs) =
                    self.async_expect_ref_adt(&recv_ty, "AsyncReceiver", false, span)?;
                let err_ty = Ty::adt(&sibling_adt(&adt, "TryRecvError"), vec![]);
                Ok(self.value(
                    Ty::result(targs[0].clone(), err_ty),
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanTryRecv), vec![recv]),
                    span,
                ))
            }
            "chan_len" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.async_expect_chan_endpoint_ref(&recv_ty, span)?;
                Ok(self.value(
                    Ty::USIZE,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanLen), vec![recv]),
                    span,
                ))
            }
            "chan_is_closed" => {
                arity(args.len(), 1, span)?;
                let recv = self.expr(&args[0].1, None)?;
                let recv_ty = self.ty(recv);
                self.async_expect_chan_endpoint_ref(&recv_ty, span)?;
                Ok(self.value(
                    Ty::Bool,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncChanIsClosed), vec![recv]),
                    span,
                ))
            }
            _ => Err(unknown(method, span)),
        }
    }
}
