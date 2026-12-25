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
        format!("ptrtoint (ptr getelementptr ({agg_ty}, ptr null, {indices}) to i64)")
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
                self.declare("void @tep_rt_async_tcp_listen_new(ptr, i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_listen_new(ptr {hp}, i64 {hn}, i64 {port}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpAccept => {
                let fd = self.load(body, args[0]);
                self.declare("void @tep_rt_async_tcp_accept_new(i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_accept_new(i64 {fd}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpConnect => {
                let (hp, hn) = self.aio_view_pair(body, args[0]);
                let port = self.load(body, args[1]);
                self.declare("void @tep_rt_async_tcp_connect_new(ptr, i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_connect_new(ptr {hp}, i64 {hn}, i64 {port}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpRead => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare("void @tep_rt_async_tcp_read_new(i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_read_new(i64 {fd}, i64 {limit}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpWriteAll => {
                let fd = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare("void @tep_rt_async_tcp_write_all_new(i64, ptr, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_write_all_new(i64 {fd}, ptr {dp}, i64 {dn}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpReadHeaders => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare("void @tep_rt_async_tcp_read_headers_new(i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_read_headers_new(i64 {fd}, i64 {limit}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTcpShutdown => {
                let fd = self.load(body, args[0]);
                self.declare("void @tep_rt_async_tcp_shutdown_new(i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tcp_shutdown_new(i64 {fd}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }

            // ---------------------------------------------------------------
            // UDP
            // ---------------------------------------------------------------
            AsyncOp::AsyncUdpBind => {
                let (hp, hn) = self.aio_view_pair(body, args[0]);
                let port = self.load(body, args[1]);
                self.declare("void @tep_rt_async_udp_bind_new(ptr, i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_udp_bind_new(ptr {hp}, i64 {hn}, i64 {port}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncUdpSendTo => {
                let fd = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                let (hp, hn) = self.aio_view_pair(body, args[2]);
                let port = self.load(body, args[3]);
                self.declare(
                    "void @tep_rt_async_udp_send_to_new(i64, ptr, i64, ptr, i64, i64, i64, ptr)",
                );
                self.line(format!(
                    "  call void @tep_rt_async_udp_send_to_new(i64 {fd}, ptr {dp}, i64 {dn}, ptr {hp}, i64 {hn}, i64 {port}, i64 {err_off}, ptr {slot})"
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
                    "void @tep_rt_async_udp_recv_from_new(i64, i64, i64, i64, i64, i64, ptr)",
                );
                self.line(format!(
                    "  call void @tep_rt_async_udp_recv_from_new(i64 {fd}, i64 {limit}, i64 {ok_data_off}, i64 {ok_addr_off}, i64 {ok_port_off}, i64 {err_off}, ptr {slot})"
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
                    "void @tep_rt_async_tls_connect_new(ptr, i64, i64, i64, ptr, i64, i64, i64, ptr)",
                );
                self.line(format!(
                    "  call void @tep_rt_async_tls_connect_new(ptr {hp}, i64 {hn}, i64 {port}, i64 {use_ca}, ptr {cp}, i64 {cn}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsAccept => {
                let handle = self.load(body, args[0]);
                self.declare("void @tep_rt_async_tls_accept_new(i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tls_accept_new(i64 {handle}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsRead => {
                let handle = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare("void @tep_rt_async_tls_read_new(i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tls_read_new(i64 {handle}, i64 {limit}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsWriteAll => {
                let handle = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare("void @tep_rt_async_tls_write_all_new(i64, ptr, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tls_write_all_new(i64 {handle}, ptr {dp}, i64 {dn}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncTlsShutdown => {
                let handle = self.load(body, args[0]);
                self.declare("void @tep_rt_async_tls_shutdown_new(i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_tls_shutdown_new(i64 {handle}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }

            // ---------------------------------------------------------------
            // Filesystem
            // ---------------------------------------------------------------
            AsyncOp::AsyncFsReadBytes => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                self.declare("void @tep_rt_async_fs_read_bytes_new(ptr, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_read_bytes_new(ptr {pp}, i64 {pn}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsWriteBytes => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare("void @tep_rt_async_fs_write_bytes_new(ptr, i64, ptr, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_write_bytes_new(ptr {pp}, i64 {pn}, ptr {dp}, i64 {dn}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsReadText => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                self.declare("void @tep_rt_async_fs_read_text_new(ptr, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_read_text_new(ptr {pp}, i64 {pn}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsWriteText => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let (tp, tn) = self.aio_view_pair(body, args[1]);
                self.declare("void @tep_rt_async_fs_write_text_new(ptr, i64, ptr, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_write_text_new(ptr {pp}, i64 {pn}, ptr {tp}, i64 {tn}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsOpen => {
                let (pp, pn) = self.aio_view_pair(body, args[0]);
                let opts = self.load(body, args[1]);
                self.declare("void @tep_rt_async_fs_open_new(ptr, i64, i32, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_open_new(ptr {pp}, i64 {pn}, i32 {opts}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsRead => {
                let fd = self.load(body, args[0]);
                let limit = self.load(body, args[1]);
                self.declare("void @tep_rt_async_fs_read_new(i64, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_read_new(i64 {fd}, i64 {limit}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsWrite => {
                let fd = self.load(body, args[0]);
                let (dp, dn) = self.aio_view_pair(body, args[1]);
                self.declare("void @tep_rt_async_fs_write_new(i64, ptr, i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_write_new(i64 {fd}, ptr {dp}, i64 {dn}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsFlush => {
                let fd = self.load(body, args[0]);
                self.declare("void @tep_rt_async_fs_flush_new(i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_flush_new(i64 {fd}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncFsClose => {
                let fd = self.load(body, args[0]);
                self.declare("void @tep_rt_async_fs_close_new(i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_fs_close_new(i64 {fd}, i64 {err_off}, ptr {slot})"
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
                    "void @tep_rt_async_process_spawn_new(ptr, i64, ptr, i64, ptr, i64, i32, ptr, i64, ptr, i64, i32, ptr, i64, i64, i64, i64, ptr)",
                );
                self.line(format!(
                    "  call void @tep_rt_async_process_spawn_new(ptr {pp}, i64 {pn}, ptr {ap}, i64 {an}, ptr {dp}, i64 {dn}, i32 {clear_env}, ptr {rp}, i64 {rn}, ptr {ep}, i64 {en}, i32 {stdin_mode}, ptr {ip}, i64 {in_len}, i64 {out_size}, i64 {ok_pid_off}, i64 {err_off}, ptr {slot})"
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
                    "void @tep_rt_async_process_output_new(ptr, i64, ptr, i64, ptr, i64, i32, ptr, i64, ptr, i64, i32, ptr, i64, i64, i64, i64, i64, i64, i64, ptr)",
                );
                self.line(format!(
                    "  call void @tep_rt_async_process_output_new(ptr {pp}, i64 {pn}, ptr {ap}, i64 {an}, ptr {dp}, i64 {dn}, i32 {clear_env}, ptr {rp}, i64 {rn}, ptr {ep}, i64 {en}, i32 {stdin_mode}, ptr {ip}, i64 {in_len}, i64 {max_bytes}, i64 {timeout_ms}, i64 {ok_status_off}, i64 {ok_stdout_off}, i64 {ok_stderr_off}, i64 {err_off}, ptr {slot})"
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
                    "void @tep_rt_async_process_status_new(ptr, i64, ptr, i64, ptr, i64, i32, ptr, i64, ptr, i64, i32, ptr, i64, i64, i64, i64, ptr)",
                );
                self.line(format!(
                    "  call void @tep_rt_async_process_status_new(ptr {pp}, i64 {pn}, ptr {ap}, i64 {an}, ptr {dp}, i64 {dn}, i32 {clear_env}, ptr {rp}, i64 {rn}, ptr {ep}, i64 {en}, i32 {stdin_mode}, ptr {ip}, i64 {in_len}, i64 {timeout_ms}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncProcessWait => {
                let pid = self.load(body, args[0]);
                self.declare("void @tep_rt_async_process_wait_new(i64, i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_process_wait_new(i64 {pid}, i64 {ok_off}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            AsyncOp::AsyncProcessKill => {
                let pid = self.load(body, args[0]);
                self.declare("void @tep_rt_async_process_kill_new(i64, i64, ptr)");
                self.line(format!(
                    "  call void @tep_rt_async_process_kill_new(i64 {pid}, i64 {err_off}, ptr {slot})"
                ));
                Ok(self.aio_finish_fut(&slot))
            }
            other => bail!("unexpected non-I/O AsyncOp {other:?} in emit/async_io.rs"),
        }
    }
}
