# Networking, HTTP/1.1, and TLS

Experimental `std.net`, `std.http`, and `std.tls` provide blocking Linux
sockets, strict HTTP/1.1 framing, and verified TLS 1.2+ in native programs.
See [server](../../examples/apps/server/src/main.tep),
[taskapi](../../examples/apps/taskapi/README.md), and
[tools/tep/tests/networking.rs](../../tools/tep/tests/networking.rs).

## std.net

`TcpStream.write_vectored(first, second)` attempts a write of the two
slices in order and returns the combined byte count. A successful short
write can stop within either slice. Consume the first slice before advancing
in the second. See [HTTP and readiness handling](../performance/NETWORKING.md).

- `TcpListener`: `bind(address, port)`, `local_port`, `local_addr`, `accept`,
  `set_timeout`, `close`.
- `TcpStream`: `connect`, `connect_timeout`, `set_timeout`, `set_read_timeout`,
  `set_write_timeout`, `set_nodelay`, `local_port`, `local_addr`, `peer_addr`,
  `write_all`, `read`, `read_headers`, `read_headers_timeout`, `shutdown`,
  `shutdown_read`, `shutdown_write`, `close`.
- `UdpSocket`: `bind`, `local_port`, `local_addr`, `set_timeout`,
  `set_read_timeout`, `set_write_timeout`, `send_to`, `receive`,
  `receive_from() -> Result[(Vec[u8], String, u64), IoError]`, `close`.
- `monotonic_ms()` supplies monotonic deadline timestamps. Each socket owns
  one close-on-exec descriptor and closes it on drop. Limits remain 64 KiB for
  headers and 1 through 16 MiB for transport buffers.

## std.tls (lazy OpenSSL 4.1.1)

`runtime/tls.inc` loads `libssl` and `libcrypto` lazily via `dlopen`/`dlsym`
(no `-lssl`/`-lcrypto` link flag on non-TLS binaries) and never calls
`dlclose` so ASan/LSan symbolization remains intact. Client contexts enforce
TLS 1.2+ and `SSL_VERIFY_PEER` with hostname or IP checks.

- `TlsStream`: `connect`, `connect_with_ca`, `connect_timeout`,
  `connect_with_ca_timeout`, `read`, `write_all`, `set_timeout`, `local_port`,
  `local_addr`, `peer_addr`, `shutdown`, `close`.
- `TlsAcceptor`: `bind(addr, port, cert_pem, key_pem)`, `local_port`,
  `local_addr`, `accept`, `set_timeout`, `close`.

HTTPS verification with zero ASan/LSan leaks is exercised by
`https_tls_verification_and_asan_zero_leaks` in `tools/tep/tests/networking.rs`.

## std.http

- Structured `HttpError`, `Limits` (default 64 KiB headers, 100 headers, 4 MiB
  body, 10 s timeout), ordered `Headers` with ASCII case-insensitive lookup and
  CR/LF/NUL validation, `Url.parse`, `percent_decode`, `Response` builders,
  `Router` with path parameters, and `Client` (`get`, `post`, `put`, `patch`,
  `delete`, `request`, `with_timeout`, `with_max_body_bytes`, `with_ca_cert`,
  `with_max_redirects`).
- Strict streaming helpers: `read_request`, `read_request_with_limits`,
  `read_request_tls`, `read_request_tls_with_limits`, `write_response`,
  `write_response_tls`, `read_response`, `read_response_with_limits`,
  `read_response_tls`, `read_response_tls_with_limits`. Includes
  `Transfer-Encoding` / `Content-Length` smuggling checks and chunked decoding.
- Backwards-compatible `parse_request(headers: String)` and `respond(...)`
  remain available. The default response write timeout is 10 seconds.
  Use `write_response_timeout` or `write_response_with_limits` to override it.
  The TLS variants are `write_response_tls_timeout` and `write_response_tls_with_limits`.

## Async networking

Use [AsyncTcpListener, AsyncTcpStream and AsyncUdpSocket](../../examples/concurrency/async_tcp_udp.tep)
with the [task runtime](async.md).
`AsyncTcpStream.write_all_pair(first, second)` returns one future that
writes the two slices in order. The call copies both slices immediately.
The future owns its socket descriptor and tracks progress across short
writes. Cancellation can leave a prefix of the data on the wire.

`std.tls` supplies `AsyncTlsStream` and
`AsyncTlsAcceptor`. HTTPS clients verify the certificate chain and the
requested DNS name or IP address. `AsyncClient.with_ca_file` uses a custom
CA bundle and bypasses pooling to isolate trust configurations.

[AsyncClient and AsyncServer](../../examples/concurrency/async_http.tep)
support HTTP/1.1 keep-alive. `ConnectionPool.new(per_host, total)` bounds
idle connections. Bound active requests separately. A stale pooled connection
can trigger one fresh retry on GET or HEAD. There is no automatic POST replay.
Request bodies are sent with a known length. The async client rejects
outgoing transfer coding and inconsistent Content-Length values.

`AsyncServer.with_limits` bounds headers, bodies, timeouts and active
connections. Cancelling the shutdown token stops admission and allows active
handlers to drain. The server example listens on plain TCP. HTTP/2, pipelining
and production-grade overload management remain outside this checkpoint.
