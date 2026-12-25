//! Isolated loopback integration tests for std.net, std.tls, and std.http.
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

fn tep() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tep"))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn build_tep(src: &Path, exe: &Path) {
    let out = tep()
        .arg("build")
        .arg(src)
        .arg("-o")
        .arg(exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "failed to build {}:\n{}",
        src.display(),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn build_tep_sanitized(src: &Path, work: &Path, name: &str) -> PathBuf {
    let runtime_o = work.join("runtime_asan.o");
    if !runtime_o.exists() {
        let rc = Command::new("clang")
            .args([
                "-std=c17",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-O1",
                "-g",
                "-fsanitize=address,undefined",
                "-fno-omit-frame-pointer",
                "-Xclang",
                "-disable-O0-optnone",
                "-c",
            ])
            .arg(root().join("runtime/host.c"))
            .arg("-o")
            .arg(&runtime_o)
            .output()
            .unwrap();
        assert!(
            rc.status.success(),
            "runtime ASan compile failed:\n{}",
            String::from_utf8_lossy(&rc.stderr)
        );
    }

    let emit = tep()
        .arg("build")
        .arg(src)
        .args(["--emit", "ir"])
        .output()
        .unwrap();
    assert!(
        emit.status.success(),
        "IR emit failed for {}:\n{}",
        src.display(),
        String::from_utf8_lossy(&emit.stderr)
    );
    let ir_path = work.join(format!("{name}.ll"));
    fs::write(&ir_path, &emit.stdout).unwrap();

    let verify = Command::new("opt")
        .args(["-passes=verify", "-disable-output"])
        .arg(&ir_path)
        .output()
        .unwrap();
    assert!(
        verify.status.success(),
        "LLVM IR verify failed:\n{}",
        String::from_utf8_lossy(&verify.stderr)
    );

    let ir_text = String::from_utf8(emit.stdout).unwrap();
    let instrumented = ir_text
        .lines()
        .map(|line| {
            if line.starts_with("define ") && line.ends_with(" {") {
                format!("{} sanitize_address {{", &line[..line.len() - 2])
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let inst_path = work.join(format!("{name}_asan.ll"));
    fs::write(&inst_path, instrumented).unwrap();

    let exe = work.join(format!("{name}_asan"));
    let link = Command::new("clang")
        .args([
            "-O1",
            "-g",
            "-fsanitize=address,undefined",
            "-fno-omit-frame-pointer",
        ])
        .arg(&inst_path)
        .arg(&runtime_o)
        .arg("-lm")
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "ASan link failed for {name}:\n{}",
        String::from_utf8_lossy(&link.stderr)
    );
    exe
}

fn spawn_with_port(exe: &Path, args: &[&str]) -> (Child, u16) {
    let mut child = Command::new(exe)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let n = reader.read_line(&mut line).unwrap();
    assert!(n > 0, "server exited before printing port");
    let port: u16 = line.trim().parse().unwrap_or_else(|e| {
        panic!("invalid port line {:?}: {e}", line);
    });
    (child, port)
}

fn wait_ok(child: Child, label: &str) {
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{label} failed ({:?}):\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn generate_certs(dir: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf, PathBuf) {
    let ca_key = dir.join("ca.key");
    let ca_pem = dir.join("ca.pem");
    let server_key = dir.join("server.key");
    let server_csr = dir.join("server.csr");
    let server_ext = dir.join("server.ext");
    let server_pem = dir.join("server.pem");
    let wrong_key = dir.join("wrong.key");
    let wrong_csr = dir.join("wrong.csr");
    let wrong_ext = dir.join("wrong.ext");
    let wrong_pem = dir.join("wrong.pem");

    let run = |args: &[&str]| {
        let out = Command::new("openssl").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "openssl {:?} failed:\n{}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    };

    run(&[
        "req",
        "-x509",
        "-newkey",
        "ec",
        "-pkeyopt",
        "ec_paramgen_curve:prime256v1",
        "-nodes",
        "-keyout",
        ca_key.to_str().unwrap(),
        "-out",
        ca_pem.to_str().unwrap(),
        "-days",
        "1",
        "-subj",
        "/CN=tep-test-ca",
    ]);

    fs::write(
        &server_ext,
        "basicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n",
    )
    .unwrap();
    run(&[
        "req",
        "-newkey",
        "ec",
        "-pkeyopt",
        "ec_paramgen_curve:prime256v1",
        "-nodes",
        "-keyout",
        server_key.to_str().unwrap(),
        "-out",
        server_csr.to_str().unwrap(),
        "-subj",
        "/CN=localhost",
    ]);
    run(&[
        "x509",
        "-req",
        "-in",
        server_csr.to_str().unwrap(),
        "-CA",
        ca_pem.to_str().unwrap(),
        "-CAkey",
        ca_key.to_str().unwrap(),
        "-CAcreateserial",
        "-out",
        server_pem.to_str().unwrap(),
        "-days",
        "1",
        "-extfile",
        server_ext.to_str().unwrap(),
    ]);

    fs::write(
        &wrong_ext,
        "basicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:example.invalid\n",
    )
    .unwrap();
    run(&[
        "req",
        "-newkey",
        "ec",
        "-pkeyopt",
        "ec_paramgen_curve:prime256v1",
        "-nodes",
        "-keyout",
        wrong_key.to_str().unwrap(),
        "-out",
        wrong_csr.to_str().unwrap(),
        "-subj",
        "/CN=example.invalid",
    ]);
    run(&[
        "x509",
        "-req",
        "-in",
        wrong_csr.to_str().unwrap(),
        "-CA",
        ca_pem.to_str().unwrap(),
        "-CAkey",
        ca_key.to_str().unwrap(),
        "-CAcreateserial",
        "-out",
        wrong_pem.to_str().unwrap(),
        "-days",
        "1",
        "-extfile",
        wrong_ext.to_str().unwrap(),
    ]);

    (ca_pem, server_pem, server_key, wrong_pem, wrong_key)
}

#[test]
fn socket_hardening_and_udp_receive_from() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("sockets.tep");
    fs::write(
        &src,
        r#"import std.net

fn main():
    # SO_REUSEADDR rebind on same port after closing listener and accepted peer.
    let first = net.TcpListener.bind("127.0.0.1", 0).expect("bind first")
    let port = first.local_port().expect("local port")
    assert(first.local_addr().expect("listener addr").starts_with("127.0.0.1:"))
    var client = net.TcpStream.connect_timeout("127.0.0.1", port, 2000).expect("connect_timeout")
    var peer = first.accept().expect("accept")
    client.set_nodelay(true).expect("nodelay on")
    client.set_nodelay(false).expect("nodelay off")
    client.set_read_timeout(200).expect("read timeout")
    client.set_write_timeout(2000).expect("write timeout")
    peer.set_read_timeout(2000).expect("peer read timeout")

    let c_peer = client.peer_addr().expect("client peer_addr")
    let p_local = peer.local_addr().expect("peer local_addr")
    assert(c_peer.as_str() == p_local.as_str())
    assert(client.local_addr().expect("client local_addr").as_str() == peer.peer_addr().expect("peer peer_addr").as_str())

    # Verify read timeout triggers cleanly and reports is_timed_out().
    match client.read(64):
        case Ok(_):
            panic("expected read timeout")
        case Err(err):
            assert(err.is_timed_out())

    # Verify read_headers preserves trailing body bytes sent in the same packet.
    client.write_all("POST /x HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\n\r\nhello".bytes()).expect("send req")
    let head = peer.read_headers_timeout(1024, 2000).expect("read headers")
    assert(head.as_str() == "POST /x HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\n\r\n")
    let body = peer.read(16).expect("read body")
    assert(body.len() == 5 and body[0] == 104 and body[4] == 111)

    # Half-close write and read, then explicit close (must not double-close on drop).
    client.shutdown_write().expect("shutdown_write")
    assert(peer.read(16).expect("eof").is_empty())
    peer.shutdown_read().expect("shutdown_read")
    client.close().expect("close client")
    peer.close().expect("close peer")
    first.close().expect("close listener")

    # Immediately rebind same port thanks to SO_REUSEADDR.
    let second = net.TcpListener.bind("127.0.0.1", port).expect("rebind with SO_REUSEADDR")
    assert(second.local_port().expect("rebound port") == port)
    second.close().expect("close second")

    # Closed-port connect_timeout fails promptly.
    assert(net.TcpStream.connect_timeout("127.0.0.1", port, 500).is_err())

    # UDP receive_from returns sender (bytes, addr, port) and echoes back.
    var a = net.UdpSocket.bind("127.0.0.1", 0).expect("udp a")
    var b = net.UdpSocket.bind("127.0.0.1", 0).expect("udp b")
    a.set_timeout(2000).expect("udp timeout")
    b.set_timeout(2000).expect("udp timeout")
    let a_port = a.local_port().expect("a port")
    let b_port = b.local_port().expect("b port")
    a.send_to("ping".bytes(), "127.0.0.1", b_port).expect("send ping")
    let (msg, from_addr, from_port) = b.receive_from(64).expect("receive_from")
    assert(msg.len() == 4 and msg[0] == 112 and msg[3] == 103)
    assert(from_addr.as_str() == "127.0.0.1")
    assert(from_port == a_port)
    b.send_to("pong".bytes(), from_addr.as_str(), from_port).expect("send pong")
    let (reply, r_addr, r_port) = a.receive_from(64).expect("receive reply")
    assert(reply.len() == 4 and reply[0] == 112 and reply[1] == 111)
    assert(r_addr.as_str() == "127.0.0.1" and r_port == b_port)
    a.close().expect("close a")
    b.close().expect("close b")
    print("sockets ok")
"#,
    )
    .unwrap();
    let exe = dir.path().join("sockets");
    build_tep(&src, &exe);
    let out = Command::new(&exe).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"sockets ok\n");
}

#[test]
fn http_methods_router_url_and_chunked() {
    let dir = tempfile::tempdir().unwrap();
    let server_src = dir.path().join("server.tep");
    fs::write(
        &server_src,
        r#"import std.net
import std.http
import std.env

fn build_router() -> http.Router:
    var r = http.Router.new()
    r.add("GET", "/health", 1)
    r.add("GET", "/tasks/:id", 2)
    r.add("GET", "/tasks/export", 3)
    r.add("POST", "/tasks", 4)
    r.add("PUT", "/tasks/:id", 5)
    r.add("PATCH", "/tasks/:id", 6)
    r.add("DELETE", "/tasks/:id", 7)
    r.add("POST", "/redirect-302", 8)
    r.add("POST", "/redirect-307", 9)
    r.add("GET", "/final", 10)
    r.add("POST", "/final", 11)
    r.add("GET", "/loop", 12)
    return r

fn handle(stream: &mut net.TcpStream, router: &http.Router):
    match http.read_request(stream):
        case Err(err):
            let _ = http.write_response(stream, &http.Response.text(400, err.message().as_str()))
        case Ok(req):
            match router.match_route(req.method.as_str(), req.path.as_str()):
                case http.RouteMatch.Matched(id, params):
                    if id == 1:
                        let q = req.query_param("q").unwrap_or(None).unwrap_or(String.new())
                        let custom = req.header("x-custom").unwrap_or("")
                        let payload = f"{{\"ok\":true,\"q\":\"{q}\",\"custom\":\"{custom}\"}}"
                        let resp = http.Response.json(200, payload.as_str())
                        let _ = http.write_response(stream, &resp)
                    elif id == 2:
                        let task_id = http.param(&params, "id").unwrap_or("")
                        let payload = f"{{\"id\":\"{task_id}\"}}"
                        let _ = http.write_response(stream, &http.Response.json(200, payload.as_str()))
                    elif id == 3:
                        let _ = http.write_response(stream, &http.Response.text(200, "exported"))
                    elif id == 4 or id == 5 or id == 6:
                        let body = req.body_text().unwrap_or(String.new())
                        let payload = f"{{\"method\":\"{req.method}\",\"body\":{body}}}"
                        let _ = http.write_response(stream, &http.Response.json(201, payload.as_str()))
                    elif id == 7:
                        let _ = http.write_response(stream, &http.Response.empty(204))
                    elif id == 8:
                        let resp = http.Response.empty(302).with_header("Location", "/final").expect("loc")
                        let _ = http.write_response(stream, &resp)
                    elif id == 9:
                        let resp = http.Response.empty(307).with_header("Location", "/final").expect("loc")
                        let _ = http.write_response(stream, &resp)
                    elif id == 10:
                        let _ = http.write_response(stream, &http.Response.text(200, "final-get"))
                    elif id == 11:
                        let body = req.body_text().unwrap_or(String.new())
                        let payload = f"final-post:{body}"
                        let _ = http.write_response(stream, &http.Response.text(200, payload.as_str()))
                    elif id == 12:
                        let resp = http.Response.empty(302).with_header("Location", "/loop").expect("loc")
                        let _ = http.write_response(stream, &resp)
                case http.RouteMatch.MethodNotAllowed(allow):
                    let resp = http.Response.text(405, "method not allowed").with_header("Allow", allow.as_str()).expect("allow")
                    let _ = http.write_response(stream, &resp)
                case http.RouteMatch.NotFound:
                    let _ = http.write_response(stream, &http.Response.text(404, "not found"))

fn main():
    let listener = net.TcpListener.bind("127.0.0.1", 0).expect("bind")
    listener.set_timeout(10000).expect("timeout")
    let port = listener.local_port().expect("port")
    let router = build_router()
    print(port)
    for i in 0..16:
        var peer = listener.accept().expect("accept")
        handle(&mut peer, &router)
"#,
    )
    .unwrap();

    let client_src = dir.path().join("client.tep");
    fs::write(
        &client_src,
        r#"import std.net
import std.http
import std.env

fn test_url_and_headers():
    let u = http.Url.parse("https://[::1]:8443/a/b?x=1&y=two%20words#frag").expect("ipv6 url")
    assert(u.scheme.as_str() == "https")
    assert(u.host.as_str() == "::1")
    assert(u.port == 8443)
    assert(u.path.as_str() == "/a/b")
    assert(u.query.as_str() == "x=1&y=two%20words")
    assert(u.target().as_str() == "/a/b?x=1&y=two%20words")
    assert(u.host_header().as_str() == "[::1]:8443")

    let u2 = http.Url.parse("http://localhost").expect("default http")
    assert(u2.port == 80 and u2.path.as_str() == "/" and u2.host_header().as_str() == "localhost")
    let u3 = http.Url.parse("https://example.com/p").expect("default https")
    assert(u3.port == 443 and u3.host_header().as_str() == "example.com")

    assert(http.percent_decode("hello%20world+ok").expect("decode").as_str() == "hello world+ok")
    assert(http.Url.parse("ftp://example.com/").is_err())
    assert(http.Url.parse("http://user@example.com/").is_err())
    assert(http.Url.parse("http://example.com:0/").is_err())
    assert(http.Url.parse("http://example.com:99999/").is_err())
    assert(http.Url.parse("http://example.com/\r\n").is_err())

    var h = http.Headers.new()
    h.set("X-Test", "one").expect("set")
    assert(h.get("x-test").expect("get") == "one")
    h.append("x-test", "two").expect("append")
    let all = h.get_all("X-TEST")
    assert(all.len() == 2 and all[0] == "one" and all[1] == "two")
    assert(h.set("X-Bad", "ok\r\nInjected: 1").is_err())
    assert(h.append("X-Bad", "ok\n").is_err())
    assert(h.set("Bad Header", "v").is_err())
    assert(h.set("X-Nul", "a\0b").is_err())
    h.remove("X-Test")
    assert(h.is_empty())

fn main():
    test_url_and_headers()
    let args = env.args().expect("args")
    let port = args[1].parse_u64().expect("port")
    let client = http.Client.new().with_timeout(5000).with_max_redirects(2)

    var hdrs = http.Headers.new()
    hdrs.set("X-Custom", "tep-val").expect("header")
    let u1 = f"http://127.0.0.1:{port}/health?q=hi+there"
    let r1 = client.request("GET", u1.as_str(), &hdrs, "".bytes()).expect("GET health")
    assert(r1.status == 200)
    assert(r1.body_text().expect("text").as_str() == "{\"ok\":true,\"q\":\"hi there\",\"custom\":\"tep-val\"}")

    let u2 = f"http://127.0.0.1:{port}/tasks/abc%20123"
    let r2 = client.get(u2.as_str()).expect("GET param")
    assert(r2.status == 200 and r2.body_text().expect("t").as_str() == "{\"id\":\"abc 123\"}")

    # Static route /tasks/export wins over /tasks/:id even when registered later.
    let u3 = f"http://127.0.0.1:{port}/tasks/export"
    let r3 = client.get(u3.as_str()).expect("GET static")
    assert(r3.status == 200 and r3.body_text().expect("t").as_str() == "exported")

    let u4 = f"http://127.0.0.1:{port}/tasks"
    let r4 = client.post(u4.as_str(), "application/json", "{\"a\":1}".bytes()).expect("POST")
    assert(r4.status == 201 and r4.body_text().expect("t").as_str() == "{\"method\":\"POST\",\"body\":{\"a\":1}}")

    let u5 = f"http://127.0.0.1:{port}/tasks/7"
    let r5 = client.put(u5.as_str(), "application/json", "7".bytes()).expect("PUT")
    assert(r5.status == 201 and r5.body_text().expect("t").as_str() == "{\"method\":\"PUT\",\"body\":7}")

    let r6 = client.patch(u5.as_str(), "application/json", "8".bytes()).expect("PATCH")
    assert(r6.status == 201 and r6.body_text().expect("t").as_str() == "{\"method\":\"PATCH\",\"body\":8}")

    let r7 = client.delete(u5.as_str()).expect("DELETE")
    assert(r7.status == 204 and r7.body.is_empty())

    let url8 = f"http://127.0.0.1:{port}/missing"
    let r8 = client.get(url8.as_str()).expect("404")
    assert(r8.status == 404)

    let u9 = f"http://127.0.0.1:{port}/health"
    let r9 = client.delete(u9.as_str()).expect("405")
    assert(r9.status == 405 and r9.header("Allow").expect("allow") == "GET")

    let empty_hdrs = http.Headers.new()
    let r9b = client.request("OPTIONS", u5.as_str(), &empty_hdrs, "".bytes()).expect("405 multi")
    assert(r9b.status == 405 and r9b.header("Allow").expect("allow") == "GET, PUT, PATCH, DELETE")

    # 302 turns POST into GET; 307 preserves POST and body.
    let u10 = f"http://127.0.0.1:{port}/redirect-302"
    let r10 = client.post(u10.as_str(), "text/plain", "dropme".bytes()).expect("302")
    assert(r10.status == 200 and r10.body_text().expect("t").as_str() == "final-get")

    let u11 = f"http://127.0.0.1:{port}/redirect-307"
    let r11 = client.post(u11.as_str(), "text/plain", "keepme".bytes()).expect("307")
    assert(r11.status == 200 and r11.body_text().expect("t").as_str() == "final-post:keepme")

    print("http client ok")
"#,
    )
    .unwrap();

    let server_exe = dir.path().join("server");
    let client_exe = dir.path().join("client");
    build_tep(&server_src, &server_exe);
    build_tep(&client_src, &client_exe);

    let (server, port) = spawn_with_port(&server_exe, &[]);
    let port_str = port.to_string();
    let client_out = Command::new(&client_exe).arg(&port_str).output().unwrap();
    assert!(
        client_out.status.success(),
        "client failed:\n{}",
        String::from_utf8_lossy(&client_out.stderr)
    );
    assert_eq!(client_out.stdout, b"http client ok\n");

    // Request #12: chunked request sent over raw TCP with chunk extension + trailer.
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(
            b"POST /tasks HTTP/1.1\r\nHost: 127.0.0.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        )
        .unwrap();
        thread::sleep(Duration::from_millis(15));
        s.write_all(b"4;ext=1\r\n{\"x\"\r\n3\r\n:9}\r\n0\r\nX-Trailer: ok\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 201 Created\r\n"), "{resp}");
        assert!(
            resp.ends_with("{\"method\":\"POST\",\"body\":{\"x\":9}}"),
            "{resp}"
        );
    }

    // Request #13: redirect loop hits TooManyRedirects via a separate client run.
    let loop_src = dir.path().join("loop.tep");
    fs::write(
        &loop_src,
        format!(
            r#"import std.http
import std.env

fn main():
    let client = http.Client.new().with_timeout(3000).with_max_redirects(0)
    match client.get("http://127.0.0.1:{port}/loop"):
        case Ok(_):
            panic("expected TooManyRedirects")
        case Err(http.HttpError.TooManyRedirects):
            print("redirect limit ok")
        case Err(other):
            let msg = other.message()
            panic(msg.as_str())
"#
        ),
    )
    .unwrap();
    let loop_exe = dir.path().join("loop");
    build_tep(&loop_src, &loop_exe);
    let loop_out = Command::new(&loop_exe).output().unwrap();
    assert!(
        loop_out.status.success(),
        "{}",
        String::from_utf8_lossy(&loop_out.stderr)
    );
    assert_eq!(loop_out.stdout, b"redirect limit ok\n");
    wait_ok(server, "http server");

    // Also test client decoding a Transfer-Encoding: chunked response.
    let chunk_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let chunk_port = chunk_listener.local_addr().unwrap().port();
    let th = thread::spawn(move || {
        let (mut stream, _) = chunk_listener.accept().unwrap();
        let mut buf = [0u8; 512];
        let _ = stream.read(&mut buf).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n")
            .unwrap();
        thread::sleep(Duration::from_millis(15));
        stream
            .write_all(b"6\r\n world\r\n0\r\nX-End: yes\r\n\r\n")
            .unwrap();
    });
    let chunk_src = dir.path().join("chunk_client.tep");
    fs::write(
        &chunk_src,
        format!(
            r#"import std.http
import std.env

fn main():
    let client = http.Client.new().with_timeout(3000)
    let resp = client.get("http://127.0.0.1:{chunk_port}/").expect("chunked resp")
    assert(resp.status == 200)
    assert(resp.body_text().expect("body").as_str() == "hello world")
    print("chunked resp ok")
"#
        ),
    )
    .unwrap();
    let chunk_exe = dir.path().join("chunk_client");
    build_tep(&chunk_src, &chunk_exe);
    let out = Command::new(&chunk_exe).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"chunked resp ok\n");
    th.join().unwrap();
}

#[test]
fn http_security_and_limits() {
    let dir = tempfile::tempdir().unwrap();
    let srv_src = dir.path().join("strict_server.tep");
    fs::write(
        &srv_src,
        r#"import std.net
import std.http
import std.env

fn main():
    let listener = net.TcpListener.bind("127.0.0.1", 0).expect("bind")
    listener.set_timeout(10000).expect("timeout")
    let port = listener.local_port().expect("port")
    let limits = http.Limits(max_header_bytes=256, max_headers=8, max_body_bytes=64, timeout_ms=300)
    print(port)
    for i in 0..10:
        var peer = listener.accept().expect("accept")
        match http.read_request_with_limits(&mut peer, &limits):
            case Ok(_):
                let _ = http.write_response(&mut peer, &http.Response.text(200, "UNEXPECTED_OK"))
            case Err(http.HttpError.HeaderTooLarge):
                let _ = http.write_response(&mut peer, &http.Response.text(431, "HEADER_TOO_LARGE"))
            case Err(http.HttpError.TooManyHeaders):
                let _ = http.write_response(&mut peer, &http.Response.text(431, "TOO_MANY_HEADERS"))
            case Err(http.HttpError.BodyTooLarge):
                let _ = http.write_response(&mut peer, &http.Response.text(413, "BODY_TOO_LARGE"))
            case Err(http.HttpError.Smuggling(_)):
                let _ = http.write_response(&mut peer, &http.Response.text(400, "SMUGGLING"))
            case Err(http.HttpError.Timeout):
                let _ = http.write_response(&mut peer, &http.Response.text(408, "TIMEOUT"))
            case Err(err):
                let msg = err.message()
                let text = f"REJECTED:{msg}"
                let _ = http.write_response(&mut peer, &http.Response.text(400, text.as_str()))
"#,
    )
    .unwrap();
    let exe = dir.path().join("strict_server");
    build_tep(&srv_src, &exe);
    let (server, port) = spawn_with_port(&exe, &[]);

    let send_raw = |payload: &[u8]| -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(payload).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    };

    // 1. Malformed request line
    assert!(send_raw(b"BADLINE\r\n\r\n").contains("400 Bad Request"));
    // 2. Unsupported HTTP version
    assert!(send_raw(b"GET / HTTP/9.9\r\nHost: localhost\r\n\r\n").contains("400 Bad Request"));
    // 3. Missing Host header in HTTP/1.1
    assert!(send_raw(b"GET / HTTP/1.1\r\n\r\n").contains("400 Bad Request"));
    // 4. Conflicting duplicate Content-Length (smuggling)
    assert!(
        send_raw(
            b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\nhello"
        )
        .contains("SMUGGLING")
    );
    // 5. Content-Length + Transfer-Encoding (smuggling)
    assert!(send_raw(
        b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n"
    )
    .contains("SMUGGLING"));
    // 6. Oversized header block (> 256 bytes)
    let big_hdr = format!(
        "GET / HTTP/1.1\r\nHost: x\r\nX-Pad: {}\r\n\r\n",
        "a".repeat(300)
    );
    assert!(send_raw(big_hdr.as_bytes()).contains("HEADER_TOO_LARGE"));
    // 7. Too many headers (> 8)
    let mut many = String::from("GET / HTTP/1.1\r\nHost: x\r\n");
    for i in 0..10 {
        many.push_str(&format!("X-H{i}: v\r\n"));
    }
    many.push_str("\r\n");
    assert!(send_raw(many.as_bytes()).contains("TOO_MANY_HEADERS"));
    // 8. Oversized Content-Length body (> 64)
    assert!(
        send_raw(b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\n")
            .contains("BODY_TOO_LARGE")
    );
    // 9. Oversized chunked body (> 64)
    let big_chunk = format!(
        "POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n41\r\n{}\r\n0\r\n\r\n",
        "b".repeat(65)
    );
    assert!(send_raw(big_chunk.as_bytes()).contains("BODY_TOO_LARGE"));
    // 10. Slowloris trickling bytes below per-read timeout must hit total monotonic deadline.
    {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let bytes = b"GET / HTTP/1.1\r\nHost: x\r\n";
        for chunk in bytes.chunks(5) {
            if s.write_all(chunk).is_err() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        assert!(out.contains("TIMEOUT"), "expected TIMEOUT, got: {out:?}");
    }

    wait_ok(server, "strict server");
}

#[test]
fn https_tls_verification_and_asan_zero_leaks() {
    let dir = tempfile::tempdir().unwrap();
    let (ca_pem, server_pem, server_key, wrong_pem, wrong_key) = generate_certs(dir.path());

    let srv_src = dir.path().join("tls_server.tep");
    fs::write(
        &srv_src,
        r#"import std.tls
import std.http
import std.env

fn main():
    let args = env.args().expect("args")
    let cert = args[1].as_str()
    let key = args[2].as_str()
    let count = args[3].parse_u64().expect("count")
    var acceptor = tls.TlsAcceptor.bind("127.0.0.1", 0, cert, key).expect("tls bind")
    acceptor.set_timeout(5000).expect("timeout")
    let port = acceptor.local_port().expect("port")
    print(port)
    for i in 0..count:
        match acceptor.accept():
            case Err(_):
                pass
            case Ok(stream):
                var s = stream
                s.set_timeout(5000).expect("stream timeout")
                match http.read_request_tls(&mut s):
                    case Err(err):
                        let _ = http.write_response_tls(&mut s, &http.Response.text(400, err.message().as_str()))
                    case Ok(req):
                        if req.method.as_str() == "GET":
                            let _ = http.write_response_tls(&mut s, &http.Response.json(200, "{\"tls\":true}"))
                        else:
                            let body = req.body_text().unwrap_or(String.new())
                            let payload = f"{{\"echo\":{body}}}"
                            let _ = http.write_response_tls(&mut s, &http.Response.json(201, payload.as_str()))
                let _ = s.shutdown()
                let _ = s.close()
    acceptor.close().expect("close acceptor")
"#,
    )
    .unwrap();

    let client_src = dir.path().join("tls_client.tep");
    fs::write(
        &client_src,
        r#"import std.http
import std.env

async fn main():
    let args = env.args().expect("args")
    let good_port = args[1].as_str()
    let wrong_port = args[2].as_str()
    let ca = args[3].as_str()

    let g_health = f"https://127.0.0.1:{good_port}/health"
    let g_echo = f"https://127.0.0.1:{good_port}/echo"
    let g_local = f"https://localhost:{good_port}/health"
    let w_ip = f"https://127.0.0.1:{wrong_port}/health"
    let w_dns = f"https://localhost:{wrong_port}/health"

    # 1. Valid CA cert succeeds for GET and POST JSON (IP SAN 127.0.0.1 and DNS SAN localhost).
    let trusted = http.Client.new().with_ca_cert(ca).with_timeout(5000)
    let r1 = trusted.get(g_health.as_str()).expect("https GET")
    assert(r1.status == 200 and r1.body_text().expect("t").as_str() == "{\"tls\":true}")
    let r2 = trusted.post(g_echo.as_str(), "application/json", "{\"ok\":1}".bytes()).expect("https POST")
    assert(r2.status == 201 and r2.body_text().expect("t").as_str() == "{\"echo\":{\"ok\":1}}")
    let r3 = trusted.get(g_local.as_str()).expect("https GET localhost")
    assert(r3.status == 200 and r3.body_text().expect("t").as_str() == "{\"tls\":true}")

    # 2. Without trusting self-signed CA, certificate verification MUST fail.
    let untrusted = http.Client.new().with_timeout(5000)
    assert(untrusted.get(g_health.as_str()).is_err())

    # 3. With CA trusted, mismatched hostname/IP SAN (example.invalid) MUST fail.
    assert(trusted.get(w_ip.as_str()).is_err())
    assert(trusted.get(w_dns.as_str()).is_err())
    let pool = http.ConnectionPool.new(2, 4)
    let async_trusted = http.AsyncClient.new().with_ca_file(ca).with_pool(pool.clone())
    let r4 = (await async_trusted.get(g_health.as_str())).expect("async https GET")
    assert(r4.status == 200 and r4.body_text().expect("text").as_str() == "{\"tls\":true}")
    let async_default = http.AsyncClient.new().with_pool(pool)
    assert((await async_default.get(g_health.as_str())).is_err())
    assert((await async_trusted.get(w_ip.as_str())).is_err())
    print("https ok")
"#,
    )
    .unwrap();

    // Compile and run BOTH server and client with ASan + UBSan + LSan (0 leaks!).
    let srv_exe = build_tep_sanitized(&srv_src, dir.path(), "tls_server");
    let client_exe = build_tep_sanitized(&client_src, dir.path(), "tls_client");

    let run_sanitized = |cmd: &mut Command| {
        cmd.env("ASAN_OPTIONS", "detect_leaks=1")
            .env("UBSAN_OPTIONS", "halt_on_error=1");
    };

    let mut good_cmd = Command::new(&srv_exe);
    good_cmd
        .args([
            server_pem.to_str().unwrap(),
            server_key.to_str().unwrap(),
            "6",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    run_sanitized(&mut good_cmd);
    let mut good_srv = good_cmd.spawn().unwrap();
    let mut good_line = String::new();
    BufReader::new(good_srv.stdout.take().unwrap())
        .read_line(&mut good_line)
        .unwrap();
    let good_port: u16 = good_line.trim().parse().unwrap();

    let mut wrong_cmd = Command::new(&srv_exe);
    wrong_cmd
        .args([
            wrong_pem.to_str().unwrap(),
            wrong_key.to_str().unwrap(),
            "3",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    run_sanitized(&mut wrong_cmd);
    let mut wrong_srv = wrong_cmd.spawn().unwrap();
    let mut wrong_line = String::new();
    BufReader::new(wrong_srv.stdout.take().unwrap())
        .read_line(&mut wrong_line)
        .unwrap();
    let wrong_port: u16 = wrong_line.trim().parse().unwrap();

    let mut cli_cmd = Command::new(&client_exe);
    cli_cmd.args([
        &good_port.to_string(),
        &wrong_port.to_string(),
        ca_pem.to_str().unwrap(),
    ]);
    run_sanitized(&mut cli_cmd);
    let cli_out = cli_cmd.output().unwrap();
    assert!(
        cli_out.status.success(),
        "sanitized TLS client failed:\n{}",
        String::from_utf8_lossy(&cli_out.stderr)
    );
    assert_eq!(cli_out.stdout, b"https ok\n");

    wait_ok(good_srv, "sanitized good TLS server");
    wait_ok(wrong_srv, "sanitized wrong-SAN TLS server");
}
