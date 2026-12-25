use std::io::{self, Read, Write};
use std::net::TcpListener;

fn main() -> io::Result<()> {
    let max_requests: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    println!("http://127.0.0.1:{port}/");
    io::stdout().flush()?;

    let ok_resp = b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 4\r\nConnection: close\r\n\r\npong";
    let not_found = b"HTTP/1.1 404 Not Found\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 7\r\nConnection: close\r\n\r\nmissing";
    let bad_req = b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad";

    let mut buf = [0u8; 4096];
    for _ in 0..max_requests {
        let (mut stream, _) = listener.accept()?;
        let mut used = 0;
        let mut found = false;
        while used < buf.len() {
            let n = stream.read(&mut buf[used..])?;
            if n == 0 {
                break;
            }
            used += n;
            if buf[..used].windows(4).any(|w| w == b"\r\n\r\n") {
                found = true;
                break;
            }
        }
        if !found {
            let _ = stream.write_all(bad_req);
        } else if buf[..used].starts_with(b"GET /ping HTTP/1.1\r\n") {
            stream.write_all(ok_resp)?;
        } else {
            let _ = stream.write_all(not_found);
        }
    }
    Ok(())
}
