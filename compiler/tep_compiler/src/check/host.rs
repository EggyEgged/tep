//! Hosted ABI. Inputs are borrowed spans or scalars. Every operation returns
//! an errno and initializes an independent success slot (if non-unit).
use super::expr::arity;
use super::*;
impl Checker<'_> {
    pub(super) fn host_call(
        &mut self,
        module: &str,
        method: &str,
        args: &[(Option<Name>, Expr)],
        span: Span,
    ) -> DResult<Local> {
        if matches!(module, "std.net" | "std.tls" | "net" | "tls") {
            return self.host_net_call(module, method, args, span);
        }
        let text = Ty::text();
        let bytes = Ty::Slice(Box::new(Ty::U8)).reference(false);
        let strings = Ty::Slice(Box::new(Ty::string())).reference(false);
        let u64_ty = Ty::primitive("u64").unwrap();
        let i64_ty = Ty::primitive("i64").unwrap();
        let u32_ty = Ty::primitive("u32").unwrap();
        let i32_ty = Ty::primitive("i32").unwrap();
        let meta_ty = Ty::Tuple(vec![
            u64_ty.clone(),
            i64_ty.clone(),
            u32_ty.clone(),
            u32_ty.clone(),
            u32_ty.clone(),
        ]);
        let wait_ty = Ty::Tuple(vec![u32_ty.clone(), u64_ty.clone()]);
        let data = Ty::vector(Ty::U8);
        let output_ty = Ty::Tuple(vec![u64_ty.clone(), data.clone(), data]);
        let (symbol, inputs, output) = match (module, method) {
            ("stream", "open_file") => ("open_file", vec![text], u64_ty),
            ("stream", "create_file") => ("create_file", vec![text], u64_ty),
            ("stream", "open_opts") => ("open_opts", vec![text, u32_ty], u64_ty),
            ("stream", "close") => ("close", vec![u64_ty], Ty::Unit),
            ("stream", "sync_all") => ("sync_all", vec![u64_ty], Ty::Unit),
            ("stream", "sync_data") => ("sync_data", vec![u64_ty], Ty::Unit),
            ("stream", "set_len") => ("set_len", vec![u64_ty.clone(), u64_ty], Ty::Unit),
            ("stream", "read_chunk") => ("read_chunk", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8)),
            ("stream", "write_chunk") => ("write_chunk", vec![u64_ty, bytes], Ty::USIZE),
            ("stream", "seek") => ("seek", vec![u64_ty.clone(), u64_ty], Ty::Unit),
            ("stream", "seek_pos") => (
                "seek_pos",
                vec![u64_ty.clone(), u64_ty.clone(), i64_ty, i32_ty],
                u64_ty,
            ),
            ("stream", "line_span") => ("line_span", vec![bytes], Ty::USIZE),
            ("stream", "io_err") => ("io_err", vec![i32_ty], Ty::Unit),
            ("stream", "write_stderr") => ("write_stderr", vec![bytes], Ty::Unit),
            ("stream", "flush_stderr") => ("flush_stderr", vec![], Ty::Unit),
            ("stream", "read_line_limited") => ("read_line_limited", vec![Ty::USIZE], Ty::string()),
            ("stream", "read_all_limited") => {
                ("read_all_limited", vec![Ty::USIZE], Ty::vector(Ty::U8))
            }
            ("stream", "create_dir") => ("create_dir", vec![text], Ty::Unit),
            ("stream", "remove_dir") => ("remove_dir", vec![text], Ty::Unit),
            ("stream", "remove_file") => ("remove_file", vec![text], Ty::Unit),
            ("stream", "read_dir") => ("read_dir", vec![text], Ty::vector(Ty::string())),
            ("stream", "is_dir") => ("is_dir", vec![text], Ty::Bool),
            ("stream", "write_atomic") => ("write_atomic", vec![text, bytes], Ty::Unit),
            ("stream", "read_text_limited") => {
                ("read_text_limited", vec![text, Ty::USIZE], Ty::string())
            }
            ("stream", "read_bytes_limited") => (
                "read_bytes_limited",
                vec![text, Ty::USIZE],
                Ty::vector(Ty::U8),
            ),
            ("stream", "metadata") => ("metadata", vec![text, i32_ty], meta_ty),
            ("stream", "set_permissions") => ("set_permissions", vec![text, u64_ty], Ty::Unit),
            ("stream", "is_symlink") => ("is_symlink", vec![text], Ty::Bool),
            ("stream", "read_link") => ("read_link", vec![text], Ty::string()),
            ("stream", "symlink") => ("symlink", vec![text.clone(), text], Ty::Unit),
            ("stream", "hard_link") => ("hard_link", vec![text.clone(), text], Ty::Unit),
            ("stream", "set_current_dir") => ("set_current_dir", vec![text], Ty::Unit),
            ("stream", "temp_file") => ("temp_file", vec![text], Ty::string()),
            ("stream", "temp_dir_create") => ("temp_dir_create", vec![text], Ty::string()),
            ("std.process", "status" | "output") => {
                let params = vec![text.clone(), strings, text];
                if method == "output" {
                    ("process_output", params, output_ty)
                } else {
                    ("process_status", params, u64_ty)
                }
            }
            ("std.process", "status_ex") => (
                "process_status_ex",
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
                u64_ty,
            ),
            ("std.process", "output_ex") => (
                "process_output_ex",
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
                output_ty,
            ),
            ("std.process", "spawn") => (
                "process_spawn",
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
                u64_ty,
            ),
            ("std.process", "child_wait") => ("child_wait", vec![u64_ty.clone()], u64_ty),
            ("std.process", "child_try_wait") => ("child_try_wait", vec![u64_ty], wait_ty),
            ("std.process", "child_wait_timeout") => {
                ("child_wait_timeout", vec![u64_ty.clone(), u64_ty], wait_ty)
            }
            ("std.process", "child_kill") => ("child_kill", vec![u64_ty], Ty::Unit),
            ("std.process" | "stream", "decode") => ("decode_output", vec![bytes], Ty::string()),
            ("std.fs", "read_text") => ("read_text", vec![text], Ty::string()),
            ("std.fs", "read_bytes") => ("read_bytes", vec![text], Ty::vector(Ty::U8)),
            ("std.fs", "read_text_limited") => {
                ("read_text_limited", vec![text, Ty::USIZE], Ty::string())
            }
            ("std.fs", "read_bytes_limited") => (
                "read_bytes_limited",
                vec![text, Ty::USIZE],
                Ty::vector(Ty::U8),
            ),
            ("std.fs", "write_text") => ("write_file", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "append_text") => ("append_file", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "write_bytes") => ("write_file", vec![text, bytes], Ty::Unit),
            ("std.fs", "append_bytes") => ("append_file", vec![text, bytes], Ty::Unit),
            ("std.fs", "read_dir") => ("read_dir", vec![text], Ty::vector(Ty::string())),
            ("std.fs", "create_dir") => ("create_dir", vec![text], Ty::Unit),
            ("std.fs", "remove_dir") => ("remove_dir", vec![text], Ty::Unit),
            ("std.fs", "remove_file") => ("remove_file", vec![text], Ty::Unit),
            ("std.fs", "rename") => ("rename", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "exists") => ("exists", vec![text], Ty::Bool),
            ("std.fs", "is_dir") => ("is_dir", vec![text], Ty::Bool),
            ("std.fs", "is_file") => ("is_file", vec![text], Ty::Bool),
            ("std.fs", "is_symlink") => ("is_symlink", vec![text], Ty::Bool),
            ("std.fs", "read_link") => ("read_link", vec![text], Ty::string()),
            ("std.fs", "symlink") => ("symlink", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "hard_link") => ("hard_link", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "set_permissions") => ("set_permissions", vec![text, u64_ty], Ty::Unit),
            ("std.fs", "set_current_dir") => ("set_current_dir", vec![text], Ty::Unit),
            ("std.fs", "write_text_atomic") => ("write_atomic", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "write_bytes_atomic") => ("write_atomic", vec![text, bytes], Ty::Unit),
            ("std.fs", "file_size") => ("file_size", vec![text], u64_ty),
            ("std.fs" | "std.env", "current_dir") => ("current_dir", vec![], Ty::string()),
            ("std.env", "args") => ("args", vec![], Ty::vector(Ty::string())),
            ("stream" | "std.fs", "canonicalize") => ("canonicalize", vec![text], Ty::string()),
            ("std.env", "executable") => ("executable", vec![], Ty::string()),
            ("std.env", "temp_dir") => ("temp_dir", vec![], Ty::string()),
            ("std.env", "vars") => ("vars", vec![], Ty::vector(Ty::string())),
            ("std.io", "read_to_end") => ("read_all", vec![], Ty::vector(Ty::U8)),
            ("std.io", "read_to_end_stdin_limited") => {
                ("read_all_limited", vec![Ty::USIZE], Ty::vector(Ty::U8))
            }
            ("std.io", "write_all") => ("write_stdout", vec![bytes], Ty::Unit),
            ("std.io", "write_stderr") => ("write_stderr", vec![text], Ty::Unit),
            ("std.io", "flush_stderr") => ("flush_stderr", vec![], Ty::Unit),
            ("std.env", "get") => ("var", vec![text], Ty::string()),
            ("std.io", "read_line") => ("read_line", vec![], Ty::string()),
            ("std.io", "read_line_limited") => ("read_line_limited", vec![Ty::USIZE], Ty::string()),
            ("std.io", "read_to_string") => ("read_stdin", vec![], Ty::string()),
            ("std.io", "write") => ("write_stdout", vec![text], Ty::Unit),
            ("std.io", "input") => ("input", vec![text], Ty::string()),
            ("std.io", "flush") => ("flush", vec![], Ty::Unit),
            ("std.io", "random_bytes") => ("random_bytes", vec![Ty::USIZE], Ty::vector(Ty::U8)),
            ("std.time", "monotonic") => ("monotonic", vec![], u64_ty),
            ("std.time", "realtime") => ("realtime", vec![], u64_ty),
            ("std.time", "realtime_epoch") => {
                ("realtime_epoch", vec![], Ty::Tuple(vec![i64_ty, u64_ty]))
            }
            ("std.time", "local_offset") => ("local_offset", vec![i64_ty.clone()], i64_ty),
            ("std.time", "sleep_ns") => ("sleep_ns", vec![u64_ty], Ty::Unit),
            _ => return Err(unknown(method, span)),
        };
        arity(args.len(), inputs.len(), span)?;
        if args.iter().any(|a| a.0.is_some()) {
            return Err(Diagnostic::new(
                "E0301",
                span,
                "expected positional arguments",
            ));
        }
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
}
