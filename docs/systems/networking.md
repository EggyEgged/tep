# Networking and HTTP in 0.3.0-dev.1

Experimental std.net provides blocking Linux sockets in native programs.
Operations return Result with IoError. Name resolution uses getaddrinfo.
Addresses are UTF-8 hostnames or IP literals and ports are u64 in 0..65536.
Port zero on bind asks the kernel to select a port. Each socket owns one
close-on-exec descriptor and closes it on drop. No operation retains a
borrowed address or byte slice. See the [server and loopback tests](../../examples/apps/server/src/main.tep).

- `net.TcpListener.bind(address: &str, port: u64)` returns a listener.
  `accept()` returns an owned TcpStream. `net.TcpStream.connect(address, port)`
  initiates a connection.
- Mutable stream `write_all(data: &[u8])` sends the complete slice or
  reports an error after a possible partial send. `read(limit: usize)`
  allocates a Vec[u8] and returns up to limit bytes. Empty means EOF.
  `shutdown()` disables reads and writes. `read_headers(limit)` returns UTF-8
  through CRLF CRLF, reading one byte at a time. A premature close or
  oversized header fails. The maximum requested header size is 64 KiB.
- `net.UdpSocket.bind(address, port)` returns a socket. `send_to(data, address, port)`
  sends one byte slice. `receive(limit)` allocates a Vec[u8] for one datagram.
  Oversize packets produce an error and are discarded. Sender addresses
  are unavailable. Both transport byte limits must be 1 through 16 MiB.
- Listeners and UDP sockets expose `local_port()`. All three types support
  `set_timeout(millis: u64)` for individual socket operations. Zero clears
  the timeout. Name resolution, connection establishment and an entire
  sequence of reads have no total deadline.

The std.http example serves one request and closes the connection.
`http.parse_request(headers: String) -> Option[http.Request]` accepts a
minimal HTTP/1.1 request line with a slash-prefixed target and terminated
headers. Request owns the method, target and original headers. It does
limited validation and ignores bodies. `http.respond(stream: &mut net.TcpStream,
status: u32, json: bool, body: &str)` writes a fixed-length text or JSON
response. Supported statuses are 200, 400, 404 and 405. Other statuses
assert. Supply already encoded JSON. The [demo](../../examples/apps/server)
is for loopback experiments. Full header validation, body framing, TLS,
a client and persistent connections are pending.
