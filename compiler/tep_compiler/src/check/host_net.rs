//! Hosted networking and TLS ABI calls, delegated from `host.rs`.
use super::expr::arity;
use super::*;

impl Checker<'_> {
    pub(super) fn host_net_call(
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
            ("std.net" | "net", "listen") => ("listen", vec![text, u64_ty.clone()], u64_ty),
            ("std.net" | "net", "connect") => ("connect", vec![text, u64_ty.clone()], u64_ty),
            ("std.net" | "net", "connect_timeout") => (
                "connect_timeout",
                vec![text, u64_ty.clone(), u64_ty.clone()],
                u64_ty,
            ),
            ("std.net" | "net", "udp") => ("udp", vec![text, u64_ty.clone()], u64_ty),
            ("std.net" | "net", "close") => ("close", vec![u64_ty], Ty::Unit),
            ("std.net" | "net", "shutdown") => ("shutdown", vec![u64_ty], Ty::Unit),
            ("std.net" | "net", "shutdown_how") => {
                ("shutdown_how", vec![u64_ty.clone(), u64_ty], Ty::Unit)
            }
            ("std.net" | "net", "accept") => ("accept", vec![u64_ty.clone()], u64_ty),
            ("std.net" | "net", "port") => ("port", vec![u64_ty.clone()], u64_ty),
            ("std.net" | "net", "local_addr") => ("local_addr", vec![u64_ty], Ty::string()),
            ("std.net" | "net", "peer_addr") => ("peer_addr", vec![u64_ty], Ty::string()),
            ("std.net" | "net", "timeout") => ("timeout", vec![u64_ty.clone(), u64_ty], Ty::Unit),
            ("std.net" | "net", "read_timeout") => {
                ("read_timeout", vec![u64_ty.clone(), u64_ty], Ty::Unit)
            }
            ("std.net" | "net", "write_timeout") => {
                ("write_timeout", vec![u64_ty.clone(), u64_ty], Ty::Unit)
            }
            ("std.net" | "net", "nodelay") => ("nodelay", vec![u64_ty.clone(), u64_ty], Ty::Unit),
            ("std.net" | "net", "now_ms") => ("net_now_ms", vec![], u64_ty),
            ("std.net" | "net", "send") => ("send", vec![u64_ty, bytes], Ty::Unit),
            ("std.net" | "net", "send_pair") => {
                ("send_pair", vec![u64_ty, bytes.clone(), bytes], Ty::USIZE)
            }
            ("std.net" | "net", "send_to") => (
                "send_to",
                vec![u64_ty.clone(), bytes, text, u64_ty],
                Ty::Unit,
            ),
            ("std.net" | "net", "receive") => {
                ("receive", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8))
            }
            ("std.net" | "net", "datagram") => {
                ("datagram", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8))
            }
            ("std.net" | "net", "datagram_from") => (
                "datagram_from",
                vec![u64_ty.clone(), Ty::USIZE],
                Ty::Tuple(vec![Ty::vector(Ty::U8), Ty::string(), u64_ty]),
            ),
            ("std.net" | "net", "headers") => ("headers", vec![u64_ty, Ty::USIZE], Ty::string()),
            ("std.net" | "net", "headers_timeout") => (
                "headers_timeout",
                vec![u64_ty.clone(), Ty::USIZE, u64_ty],
                Ty::string(),
            ),
            ("std.tls" | "tls", "connect") => (
                "tls_connect",
                vec![
                    text.clone(),
                    u64_ty.clone(),
                    u64_ty.clone(),
                    text,
                    u64_ty.clone(),
                ],
                u64_ty,
            ),
            ("std.tls" | "tls", "bind") => (
                "tls_bind",
                vec![text.clone(), u64_ty.clone(), text.clone(), text],
                u64_ty,
            ),
            ("std.tls" | "tls", "accept") => ("tls_accept", vec![u64_ty.clone()], u64_ty),
            ("std.tls" | "tls", "read") => {
                ("tls_read", vec![u64_ty, Ty::USIZE], Ty::vector(Ty::U8))
            }
            ("std.tls" | "tls", "write") => ("tls_write", vec![u64_ty, bytes], Ty::Unit),
            ("std.tls" | "tls", "timeout") => {
                ("tls_timeout", vec![u64_ty.clone(), u64_ty], Ty::Unit)
            }
            ("std.tls" | "tls", "port") => ("tls_port", vec![u64_ty.clone()], u64_ty),
            ("std.tls" | "tls", "local_addr") => ("tls_local_addr", vec![u64_ty], Ty::string()),
            ("std.tls" | "tls", "peer_addr") => ("tls_peer_addr", vec![u64_ty], Ty::string()),
            ("std.tls" | "tls", "shutdown") => ("tls_shutdown", vec![u64_ty], Ty::Unit),
            ("std.tls" | "tls", "close") => ("tls_close", vec![u64_ty], Ty::Unit),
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
