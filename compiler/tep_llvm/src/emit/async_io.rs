//! LLVM IR lowering for async I/O `AsyncOp` variants (`runtime/async_io.inc`).
use super::*;

impl Emitter<'_> {
    fn aio_res_ty<'a>(&self, out: &'a Ty) -> Result<&'a Ty> {
        let Ty::Adt(_, fargs) = out else {
            bail!("expected Future[Result[T, IoError]] output, found {out}");
        };
        let Some(res) = fargs.first() else {
            bail!("Future missing output type argument");
        };
        Ok(res)
    }

    fn aio_off(&self, agg_ty: &str, indices: &str) -> String {
        let word = self.word();
        format!("ptrtoint (ptr getelementptr ({agg_ty}, ptr null, {indices}) to {word})")
    }

    fn aio_view_pair(&mut self, body: &Body, id: Local) -> (String, String) {
        let val = self.load(body, id);
        self.view(&val)
    }

    fn aio_finish_fut(&mut self, slot: &str) -> String {
        self.reg(format!("load {{ ptr, ptr }}, ptr {slot}"))
    }

    pub(super) fn async_io_op(
        &mut self,
        body: &Body,
        out: &Ty,
        op: &AsyncOp,
        args: &[Local],
        _span: Span,
    ) -> Result<String> {
        let int_arg = self.runtime_arg("i32");
        let word = self.word();
        let res_ty = self.aio_res_ty(out)?;
        let res_llvm = self.ty(res_ty);
        let ok_has_val = match res_ty {
            Ty::Adt(_, rargs) => rargs
                .first()
                .is_some_and(|t| *t != Ty::Unit && *t != Ty::Never),
            _ => false,
        };
        let ok_off = if ok_has_val {
            self.aio_off(&res_llvm, "i32 0, i32 1, i32 0")
        } else {
            "0".to_owned()
        };
        let err_off = self.aio_off(&res_llvm, "i32 0, i32 2, i32 0");
        let slot = self.scratch("{ ptr, ptr }");

        match op {
            // ---------------------------------------------------------------
            // TCP
            // ---------------------------------------------------------------
            AsyncOp::AsyncTcpListen => {
                let (hp, hn) = self.aio_view_pair(body, args[0]);
                let port = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_tcp_listen_new(ptr, {word}, i64, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tcp_listen_new(ptr {hp}, {word} {hn}, i64 {port}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpAccept => {
                let fd = self.load(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_tcp_accept_new(i64, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tcp_accept_new(i64 {fd}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpConnect => {
                let (hp, hn) = self.aio_view_pair(body, args[0]);
                let port = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_tcp_connect_new(ptr, {word}, i64, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tcp_connect_new(ptr {hp}, {word} {hn}, i64 {port}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpRead => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_tcp_read_new(i64, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tcp_read_new(i64 {fd}, {word} {limit}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpWriteAll => {
                let fd = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                if let Some(&second) = args.get(2) {
                    let (sp, sn) = self.aio_view_pair(body, second);
                    self.declare(format!(
                        "void @tep_rt_async_tcp_write_pair_new(i64, ptr, {word}, ptr, {word}, {word}, ptr)"
                    ));
                    self.line(format!(
                        "  call void @tep_rt_async_tcp_write_pair_new(i64 {fd}, ptr {dp}, {word} {dn}, ptr {sp}, {word} {sn}, {word} {err_off}, ptr {slot})"
                    ));
                } else {
                    self.declare(format!(
                        "void @tep_rt_async_tcp_write_all_new(i64, ptr, {word}, {word}, ptr)"
                    ));
                    self.line(format!(
                        "  call void @tep_rt_async_tcp_write_all_new(i64 {fd}, ptr {dp}, {word} {dn}, {word} {err_off}, ptr {slot})"
                    ));
                }
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpReadHeaders => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_tcp_read_headers_new(i64, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tcp_read_headers_new(i64 {fd}, {word} {limit}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpShutdown => {
                let fd = self.load(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_tcp_shutdown_new(i64, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tcp_shutdown_new(i64 {fd}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }

            // ---------------------------------------------------------------
            // UDP
            // ---------------------------------------------------------------
            AsyncOp::AsyncUdpBind => {
                let (hp, hn) = self.aio_view_pair(body, args[0]);
                let port = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_udp_bind_new(ptr, {word}, i64, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_udp_bind_new(ptr {hp}, {word} {hn}, i64 {port}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncUdpSendTo => {
                let fd = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                let (hp, hn) = self.aio_view_pair(body, args[2]);
                let port = self.load(body, args[3]);
                self.declare(
                    format!("void @tep_rt_async_udp_send_to_new(i64, ptr, {word}, ptr, {word}, i64, {word}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_udp_send_to_new(i64 {fd}, ptr {dp}, {word} {dn}, ptr {hp}, {word} {hn}, i64 {port}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncUdpRecvFrom => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                let ok_data_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 0");
                let ok_addr_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 1");
                let ok_port_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 2");
                self.declare(
                    format!("void @tep_rt_async_udp_recv_from_new(i64, {word}, {word}, {word}, {word}, {word}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_udp_recv_from_new(i64 {fd}, {word} {limit}, {word} {ok_data_off}, {word} {ok_addr_off}, {word} {ok_port_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }

            // ---------------------------------------------------------------
            // TLS
            // ---------------------------------------------------------------
            AsyncOp::AsyncTlsConnect => {
                let (hp, hn) = self.aio_view_pair(body, args[0]);
                let port = self.load(body, args[1]);
                let use_ca = self.load(body, args[2]);
                let (cp, cn) = self.aio_view_pair(body, args[3]);
                self.declare(
                    format!("void @tep_rt_async_tls_connect_new(ptr, {word}, i64, i64, ptr, {word}, {word}, {word}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_tls_connect_new(ptr {hp}, {word} {hn}, i64 {port}, i64 {use_ca}, ptr {cp}, {word} {cn}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsAccept => {
                let handle = self.load(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_tls_accept_new(i64, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tls_accept_new(i64 {handle}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsRead => {
                let handle = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_tls_read_new(i64, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tls_read_new(i64 {handle}, {word} {limit}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsWriteAll => {
                let handle = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_tls_write_all_new(i64, ptr, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tls_write_all_new(i64 {handle}, ptr {dp}, {word} {dn}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsShutdown => {
                let handle = self.load(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_tls_shutdown_new(i64, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_tls_shutdown_new(i64 {handle}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }

            // ---------------------------------------------------------------
            // Filesystem
            // ---------------------------------------------------------------
            AsyncOp::AsyncFsReadBytes => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_fs_read_bytes_new(ptr, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_read_bytes_new(ptr {pp}, {word} {pn}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsWriteBytes => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_fs_write_bytes_new(ptr, {word}, ptr, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_write_bytes_new(ptr {pp}, {word} {pn}, ptr {dp}, {word} {dn}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsReadText => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_fs_read_text_new(ptr, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_read_text_new(ptr {pp}, {word} {pn}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsWriteText => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (tp, tn) = self.aio_view_pair(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_fs_write_text_new(ptr, {word}, ptr, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_write_text_new(ptr {pp}, {word} {pn}, ptr {tp}, {word} {tn}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsOpen => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let opts = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_fs_open_new(ptr, {word}, {int_arg}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_open_new(ptr {pp}, {word} {pn}, {int_arg} {opts}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsRead => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_fs_read_new(i64, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_read_new(i64 {fd}, {word} {limit}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsWrite => {
                let fd = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare(format!(
                    "void @tep_rt_async_fs_write_new(i64, ptr, {word}, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_fs_write_new(i64 {fd}, ptr {dp}, {word} {dn}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsFlush => {
                let fd = self.load(body, args[0]);
                self.declare(format!("void @tep_rt_async_fs_flush_new(i64, {word}, ptr)"));
                self.line(format!(
                    "  call void @tep_rt_async_fs_flush_new(i64 {fd}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsClose => {
                let fd = self.load(body, args[0]);
                self.declare(format!("void @tep_rt_async_fs_close_new(i64, {word}, ptr)"));
                self.line(format!(
                    "  call void @tep_rt_async_fs_close_new(i64 {fd}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }

            // ---------------------------------------------------------------
            // Process
            // ---------------------------------------------------------------
            AsyncOp::AsyncProcessSpawn => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (ap, an) = self.aio_view_pair(body, args[1]);
                let (dp, dn) = self.aio_view_pair(body, args[2]);
                let clear_env = self.load(body, args[3]);
                let (rp, rn) = self.aio_view_pair(body, args[4]);
                let (ep, en) = self.aio_view_pair(body, args[5]);
                let stdin_mode = self.load(body, args[6]);
                let (ip, in_len) = self.aio_view_pair(body, args[7]);
                let out_size = self.stride(res_ty);
                let ok_pid_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 0");
                self.declare(
                    format!("void @tep_rt_async_process_spawn_new(ptr, {word}, ptr, {word}, ptr, {word}, {int_arg}, ptr, {word}, ptr, {word}, {int_arg}, ptr, {word}, {word}, {word}, {word}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_process_spawn_new(ptr {pp}, {word} {pn}, ptr {ap}, {word} {an}, ptr {dp}, {word} {dn}, {int_arg} {clear_env}, ptr {rp}, {word} {rn}, ptr {ep}, {word} {en}, {int_arg} {stdin_mode}, ptr {ip}, {word} {in_len}, {word} {out_size}, {word} {ok_pid_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncProcessOutput => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (ap, an) = self.aio_view_pair(body, args[1]);
                let (dp, dn) = self.aio_view_pair(body, args[2]);
                let clear_env = self.load(body, args[3]);
                let (rp, rn) = self.aio_view_pair(body, args[4]);
                let (ep, en) = self.aio_view_pair(body, args[5]);
                let stdin_mode = self.load(body, args[6]);
                let (ip, in_len) = self.aio_view_pair(body, args[7]);
                let max_bytes = self.load(body, args[8]);
                let timeout_ms = self.load(body, args[9]);
                let ok_status_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 0");
                let ok_stdout_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 1");
                let ok_stderr_off = self.aio_off(&res_llvm, "i32 0, i32 1, i32 0, i32 2");
                self.declare(
                    format!("void @tep_rt_async_process_output_new(ptr, {word}, ptr, {word}, ptr, {word}, {int_arg}, ptr, {word}, ptr, {word}, {int_arg}, ptr, {word}, {word}, i64, {word}, {word}, {word}, {word}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_process_output_new(ptr {pp}, {word} {pn}, ptr {ap}, {word} {an}, ptr {dp}, {word} {dn}, {int_arg} {clear_env}, ptr {rp}, {word} {rn}, ptr {ep}, {word} {en}, {int_arg} {stdin_mode}, ptr {ip}, {word} {in_len}, {word} {max_bytes}, i64 {timeout_ms}, {word} {ok_status_off}, {word} {ok_stdout_off}, {word} {ok_stderr_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncProcessStatus => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (ap, an) = self.aio_view_pair(body, args[1]);
                let (dp, dn) = self.aio_view_pair(body, args[2]);
                let clear_env = self.load(body, args[3]);
                let (rp, rn) = self.aio_view_pair(body, args[4]);
                let (ep, en) = self.aio_view_pair(body, args[5]);
                let stdin_mode = self.load(body, args[6]);
                let (ip, in_len) = self.aio_view_pair(body, args[7]);
                let timeout_ms = self.load(body, args[8]);
                self.declare(
                    format!("void @tep_rt_async_process_status_new(ptr, {word}, ptr, {word}, ptr, {word}, {int_arg}, ptr, {word}, ptr, {word}, {int_arg}, ptr, {word}, i64, {word}, {word}, ptr)"),
                );
                self.line(format!(
                    "  call void @tep_rt_async_process_status_new(ptr {pp}, {word} {pn}, ptr {ap}, {word} {an}, ptr {dp}, {word} {dn}, {int_arg} {clear_env}, ptr {rp}, {word} {rn}, ptr {ep}, {word} {en}, {int_arg} {stdin_mode}, ptr {ip}, {word} {in_len}, i64 {timeout_ms}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncProcessWait => {
                let pid = self.load(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_process_wait_new(i64, {word}, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_process_wait_new(i64 {pid}, {word} {ok_off}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncProcessKill => {
                let pid = self.load(body, args[0]);
                self.declare(format!(
                    "void @tep_rt_async_process_kill_new(i64, {word}, ptr)"
                ));
                self.line(format!(
                    "  call void @tep_rt_async_process_kill_new(i64 {pid}, {word} {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            other => bail!("unexpected non-I/O AsyncOp {other:?} in emit/async_io.rs"),
        }
    }
}
