//! Checked lowering for async I/O host intrinsics (`__async_io.*`).
use super::expr::arity;
use super::*;
use crate::concurrency::{builtin_concurrency_adt, canonical_adt_name};

impl Checker<'_> {
    fn aio_expected_future(&mut self, expected: Option<&Ty>, span: Span) -> DResult<(String, Ty)> {
        if let Some(t) = expected.map(|t| self.inf.resolve(t))
            && let Ty::Adt(name, args) = &t
            && args.len() == 1
            && builtin_concurrency_adt(self.world, name) == Some("Future")
        {
            return Ok((name.clone(), args[0].clone()));
        }
        Err(Diagnostic::new(
            "E0301",
            span,
            "cannot infer target type 'Future[Result[T, IoError]]'",
        ))
    }

    fn aio_expected_future_result(
        &mut self,
        expected: Option<&Ty>,
        ok_ty: Ty,
        span: Span,
    ) -> DResult<Ty> {
        let (fut_adt, out_arg) = self.aio_expected_future(expected, span)?;
        let res_ty = Ty::result(ok_ty, Ty::adt("IoError", vec![]));
        self.inf.unify(&out_arg, &res_ty, span)?;
        Ok(Ty::adt(&fut_adt, vec![self.inf.resolve(&out_arg)]))
    }

    fn aio_expected_future_handle(
        &mut self,
        expected: Option<&Ty>,
        want_handle: &str,
        span: Span,
    ) -> DResult<Ty> {
        let (fut_adt, out_arg) = self.aio_expected_future(expected, span)?;
        let resolved = self.inf.resolve(&out_arg);
        let Ty::Adt(res_name, rargs) = &resolved else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected 'Future[Result[{want_handle}, IoError]]', found '{resolved}'"),
            ));
        };
        if res_name != "Result" || rargs.len() != 2 || !rargs[1].is_adt("IoError") {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected 'Future[Result[{want_handle}, IoError]]', found '{resolved}'"),
            ));
        }
        let ok_ty = self.inf.resolve(&rargs[0]);
        let Ty::Adt(hname, hargs) = &ok_ty else {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '{want_handle}', found '{ok_ty}'"),
            ));
        };
        let from_lib = !hname.starts_with("__m")
            && self.world.defs.get(hname).is_none_or(|d| {
                !hname.starts_with("__lib")
                    || self.world.config.library_files.contains(&d.span.file)
            });
        if !from_lib || !hargs.is_empty() || canonical_adt_name(hname) != want_handle {
            return Err(Diagnostic::new(
                "E0301",
                span,
                format!("expected '{want_handle}', found '{ok_ty}'"),
            ));
        }
        Ok(Ty::adt(&fut_adt, vec![resolved]))
    }

    fn aio_host_sync(
        &mut self,
        symbol: &'static str,
        inputs: Vec<Ty>,
        output: Ty,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        arity(args.len(), inputs.len(), span)?;
        let values = args
            .iter()
            .zip(inputs)
            .map(|((_, e), t)| self.expr(e, Some(&t)))
            .collect::<DResult<_>>()?;
        Ok(self.value(
            Ty::result(output, Ty::adt("IoError", vec![])),
            Rvalue::Builtin(Builtin::Host(symbol), values),
            span,
        ))
    }

    fn aio_async_args(
        &mut self,
        inputs: Vec<Ty>,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Vec<Local>> {
        arity(args.len(), inputs.len(), span)?;
        args.iter()
            .zip(inputs)
            .map(|((_, e), t)| self.expr(e, Some(&t)))
            .collect::<DResult<_>>()
    }

    pub(super) fn async_io_host_call(
        &mut self,
        method: &str,
        args: &[(Option<Name>, Expr)],
        expected: Option<&Ty>,
        span: Span,
    ) -> DResult<Local> {
        self.world.require(Layer::Std, span, "std.async_io")?;
        if args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected positional arguments",
            ));
        }
        let text = Ty::text();
        let bytes = Ty::Slice(Box::new(Ty::U8)).reference(false);
        let strings = Ty::Slice(Box::new(Ty::string())).reference(false);
        let u64_ty = Ty::Int(Int {
            signed: false,
            bits: 64,
        });
        let u32_ty = Ty::Int(Int {
            signed: false,
            bits: 32,
        });
        let dgram_ty = Ty::Tuple(vec![Ty::vector(Ty::U8), Ty::string(), u64_ty.clone()]);
        let output_ty = Ty::Tuple(vec![u64_ty.clone(), Ty::vector(Ty::U8), Ty::vector(Ty::U8)]);

        match method {
            // ---------------------------------------------------------------
            // TCP
            // ---------------------------------------------------------------
            "tcp_listen" => {
                let vals = self.aio_async_args(vec![text, u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncTcpListener", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpListen), vals),
                    span,
                ))
            }
            "tcp_accept" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncTcpStream", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpAccept), vals),
                    span,
                ))
            }
            "tcp_connect" => {
                let vals = self.aio_async_args(vec![text, u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncTcpStream", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpConnect), vals),
                    span,
                ))
            }
            "tcp_read" => {
                let vals = self.aio_async_args(vec![u64_ty, Ty::USIZE], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::vector(Ty::U8), span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpRead), vals),
                    span,
                ))
            }
            "tcp_write_all" | "tcp_write_pair" => {
                let mut inputs = vec![u64_ty, bytes.clone()];
                if method == "tcp_write_pair" {
                    inputs.push(bytes);
                }
                let vals = self.aio_async_args(inputs, args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpWriteAll), vals),
                    span,
                ))
            }
            "tcp_read_headers" => {
                let vals = self.aio_async_args(vec![u64_ty, Ty::USIZE], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::string(), span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpReadHeaders), vals),
                    span,
                ))
            }
            "tcp_shutdown" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTcpShutdown), vals),
                    span,
                ))
            }
            "fd_close" => self.aio_host_sync("async_fd_close", vec![u64_ty], Ty::Unit, args, span),

            // ---------------------------------------------------------------
            // UDP
            // ---------------------------------------------------------------
            "udp_bind" => {
                let vals = self.aio_async_args(vec![text, u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncUdpSocket", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncUdpBind), vals),
                    span,
                ))
            }
            "udp_send_to" => {
                let vals =
                    self.aio_async_args(vec![u64_ty.clone(), bytes, text, u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncUdpSendTo), vals),
                    span,
                ))
            }
            "udp_recv_from" => {
                let vals = self.aio_async_args(vec![u64_ty, Ty::USIZE], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, dgram_ty, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncUdpRecvFrom), vals),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // TLS
            // ---------------------------------------------------------------
            "tls_connect" => {
                let vals = self.aio_async_args(
                    vec![text.clone(), u64_ty.clone(), u64_ty, text],
                    args,
                    span,
                )?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncTlsStream", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTlsConnect), vals),
                    span,
                ))
            }
            "tls_bind" => self.aio_host_sync(
                "async_tls_bind",
                vec![text.clone(), u64_ty.clone(), text.clone(), text],
                u64_ty,
                args,
                span,
            ),
            "tls_accept" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncTlsStream", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTlsAccept), vals),
                    span,
                ))
            }
            "tls_read" => {
                let vals = self.aio_async_args(vec![u64_ty, Ty::USIZE], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::vector(Ty::U8), span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTlsRead), vals),
                    span,
                ))
            }
            "tls_write_all" => {
                let vals = self.aio_async_args(vec![u64_ty, bytes], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTlsWriteAll), vals),
                    span,
                ))
            }
            "tls_shutdown" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncTlsShutdown), vals),
                    span,
                ))
            }
            "tls_port" => {
                self.aio_host_sync("async_tls_port", vec![u64_ty.clone()], u64_ty, args, span)
            }
            "tls_local_addr" => self.aio_host_sync(
                "async_tls_local_addr",
                vec![u64_ty],
                Ty::string(),
                args,
                span,
            ),
            "tls_peer_addr" => self.aio_host_sync(
                "async_tls_peer_addr",
                vec![u64_ty],
                Ty::string(),
                args,
                span,
            ),
            "tls_close" => {
                self.aio_host_sync("async_tls_close", vec![u64_ty], Ty::Unit, args, span)
            }

            // ---------------------------------------------------------------
            // Filesystem
            // ---------------------------------------------------------------
            "fs_read_bytes" => {
                let vals = self.aio_async_args(vec![text], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::vector(Ty::U8), span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsReadBytes), vals),
                    span,
                ))
            }
            "fs_write_bytes" => {
                let vals = self.aio_async_args(vec![text, bytes], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsWriteBytes), vals),
                    span,
                ))
            }
            "fs_read_text" => {
                let vals = self.aio_async_args(vec![text], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::string(), span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsReadText), vals),
                    span,
                ))
            }
            "fs_write_text" => {
                let vals = self.aio_async_args(vec![text.clone(), text], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsWriteText), vals),
                    span,
                ))
            }
            "fs_open" => {
                let vals = self.aio_async_args(vec![text, u32_ty], args, span)?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncFile", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsOpen), vals),
                    span,
                ))
            }
            "fs_read" => {
                let vals = self.aio_async_args(vec![u64_ty, Ty::USIZE], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::vector(Ty::U8), span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsRead), vals),
                    span,
                ))
            }
            "fs_write" => {
                let vals = self.aio_async_args(vec![u64_ty, bytes], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::USIZE, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsWrite), vals),
                    span,
                ))
            }
            "fs_flush" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsFlush), vals),
                    span,
                ))
            }
            "fs_close" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncFsClose), vals),
                    span,
                ))
            }

            // ---------------------------------------------------------------
            // Process
            // ---------------------------------------------------------------
            "process_spawn" => {
                let vals = self.aio_async_args(
                    vec![
                        text.clone(),
                        strings.clone(),
                        text,
                        u32_ty.clone(),
                        strings.clone(),
                        strings,
                        u32_ty,
                        bytes,
                    ],
                    args,
                    span,
                )?;
                let out_ty = self.aio_expected_future_handle(expected, "AsyncChild", span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncProcessSpawn), vals),
                    span,
                ))
            }
            "process_output" => {
                let vals = self.aio_async_args(
                    vec![
                        text.clone(),
                        strings.clone(),
                        text,
                        u32_ty.clone(),
                        strings.clone(),
                        strings,
                        u32_ty,
                        bytes,
                        Ty::USIZE,
                        u64_ty,
                    ],
                    args,
                    span,
                )?;
                let out_ty = self.aio_expected_future_result(expected, output_ty, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncProcessOutput), vals),
                    span,
                ))
            }
            "process_status" => {
                let vals = self.aio_async_args(
                    vec![
                        text.clone(),
                        strings.clone(),
                        text,
                        u32_ty.clone(),
                        strings.clone(),
                        strings,
                        u32_ty,
                        bytes,
                        u64_ty.clone(),
                    ],
                    args,
                    span,
                )?;
                let out_ty = self.aio_expected_future_result(expected, u64_ty, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncProcessStatus), vals),
                    span,
                ))
            }
            "process_wait" => {
                let vals = self.aio_async_args(vec![u64_ty.clone()], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, u64_ty, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncProcessWait), vals),
                    span,
                ))
            }
            "process_kill" => {
                let vals = self.aio_async_args(vec![u64_ty], args, span)?;
                let out_ty = self.aio_expected_future_result(expected, Ty::Unit, span)?;
                Ok(self.value(
                    out_ty,
                    Rvalue::Builtin(Builtin::Async(AsyncOp::AsyncProcessKill), vals),
                    span,
                ))
            }
            "process_reap" => {
                self.aio_host_sync("async_process_reap", vec![u64_ty], Ty::Unit, args, span)
            }
            _ => Err(unknown(method, span)),
        }
    }
}
