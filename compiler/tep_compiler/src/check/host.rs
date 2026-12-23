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
        let text = Ty::text();
        let bytes = Ty::Slice(Box::new(Ty::U8)).reference(false);
        let u64_ty = Ty::primitive("u64").unwrap();
        let (symbol, inputs, output) = match (module, method) {
            ("stream", "open_file") => ("open_file", vec![text], u64_ty),
            ("stream", "create_file") => ("create_file", vec![text], u64_ty),
            ("stream", "close") => ("close", vec![u64_ty], Ty::Unit),
            ("stream", "read_chunk") => ("read_chunk", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8)),
            ("stream", "write_chunk") => ("write_chunk", vec![u64_ty, bytes], Ty::USIZE),
            ("stream", "seek") => ("seek", vec![u64_ty.clone(), u64_ty], Ty::Unit),
            ("std.process", "status" | "output") => {
                let params = vec![
                    text.clone(),
                    Ty::Slice(Box::new(Ty::string())).reference(false),
                    text,
                ];
                if method == "output" {
                    let data = Ty::vector(Ty::U8);
                    (
                        "process_output",
                        params,
                        Ty::Tuple(vec![u64_ty, data.clone(), data]),
                    )
                } else {
                    ("process_status", params, u64_ty)
                }
            }
            ("std.process" | "stream", "decode") => ("decode_output", vec![bytes], Ty::string()),
            ("std.net", "listen") => ("listen", vec![text, u64_ty.clone()], u64_ty),
            ("std.net", "connect") => ("connect", vec![text, u64_ty.clone()], u64_ty),
            ("std.net", "udp") => ("udp", vec![text, u64_ty.clone()], u64_ty),
            ("std.net", "close") => ("close", vec![u64_ty], Ty::Unit),
            ("std.net", "shutdown") => ("shutdown", vec![u64_ty], Ty::Unit),
            ("std.net", "accept") => ("accept", vec![u64_ty.clone()], u64_ty),
            ("std.net", "port") => ("port", vec![u64_ty.clone()], u64_ty),
            ("std.net", "timeout") => ("timeout", vec![u64_ty.clone(), u64_ty], Ty::Unit),
            ("std.net", "send") => ("send", vec![u64_ty, bytes], Ty::Unit),
            ("std.net", "send_to") => (
                "send_to",
                vec![u64_ty.clone(), bytes, text, u64_ty],
                Ty::Unit,
            ),
            ("std.net", "receive") => ("receive", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8)),
            ("std.net", "datagram") => ("datagram", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8)),
            ("std.net", "headers") => ("headers", vec![u64_ty, Ty::USIZE], Ty::string()),
            ("std.fs", "read_text") => ("read_text", vec![text], Ty::string()),
            ("std.fs", "read_bytes") => ("read_bytes", vec![text], Ty::vector(Ty::U8)),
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
            ("std.fs", "write_text_atomic") => ("write_atomic", vec![text.clone(), text], Ty::Unit),
            ("std.fs", "file_size") => ("file_size", vec![text], u64_ty),
            ("std.fs" | "std.env", "current_dir") => ("current_dir", vec![], Ty::string()),
            ("std.env", "args") => ("args", vec![], Ty::vector(Ty::string())),
            ("stream" | "std.fs", "canonicalize") => ("canonicalize", vec![text], Ty::string()),
            ("std.env", "executable") => ("executable", vec![], Ty::string()),
            ("std.env", "temp_dir") => ("temp_dir", vec![], Ty::string()),
            ("std.env", "vars") => ("vars", vec![], Ty::vector(Ty::string())),
            ("std.io", "read_to_end") => ("read_all", vec![], Ty::vector(Ty::U8)),
            ("std.io", "write_all") => ("write_stdout", vec![bytes], Ty::Unit),
            ("std.env", "get") => ("var", vec![text], Ty::string()),
            ("std.io", "read_line") => ("read_line", vec![], Ty::string()),
            ("std.io", "read_to_string") => ("read_stdin", vec![], Ty::string()),
            ("std.io", "write") => ("write_stdout", vec![text], Ty::Unit),
            ("std.io", "input") => ("input", vec![text], Ty::string()),
            ("std.io", "flush") => ("flush", vec![], Ty::Unit),
            ("std.time", "monotonic") => ("monotonic", vec![], u64_ty),
            ("std.time", "realtime") => ("realtime", vec![], u64_ty),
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
