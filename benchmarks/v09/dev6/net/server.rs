// Tokio control for the valid request subset driven by load.c.
use std::{io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
    sync::Semaphore,
    time::timeout,
};

const MAX_CLIENTS: usize = 1024;
const DEADLINE: Duration = Duration::from_secs(10);

async fn echo(mut conn: TcpStream) -> io::Result<()> {
    let mut buf = [0; 8192];
    loop {
        let n = conn.read(&mut buf).await?;
        if n == 0 {
            return Ok(());
        }
        conn.write_all(&buf[..n]).await?;
    }
}

// Read one bodyless request. The load generator waits for each full reply.
async fn read_request(conn: &mut TcpStream, buffer: &mut Vec<u8>) -> io::Result<(usize, bool)> {
    buffer.clear();
    let mut start = 0;
    loop {
        let n = conn.read_buf(buffer).await?;
        if n == 0 || buffer.len() > 65540 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if buffer[start..].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        start = buffer.len().saturating_sub(3);
    }
    let mut fields = [httparse::EMPTY_HEADER; 100];
    let mut req = httparse::Request::new(&mut fields);
    if req.parse(buffer) != Ok(httparse::Status::Complete(buffer.len()))
        || req.version != Some(1)
        || req
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("host") && !h.value.is_empty())
            .count()
            != 1
        || req.headers.iter().any(|h| {
            h.name.eq_ignore_ascii_case("transfer-encoding")
                || h.name.eq_ignore_ascii_case("content-length")
        })
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let keep = !req.headers.iter().any(|h| {
        h.name.eq_ignore_ascii_case("connection") && h.value.eq_ignore_ascii_case(b"close")
    });
    let index = match (req.method, req.path) {
        (Some("GET"), Some("/")) => 0,
        (Some("GET"), Some("/asset")) => 1,
        _ => 2,
    };
    Ok((index, keep))
}

async fn http(mut conn: TcpStream, replies: Arc<[[Vec<u8>; 2]; 3]>) -> io::Result<()> {
    let mut request = Vec::with_capacity(1024);
    loop {
        let (index, keep) = timeout(DEADLINE, read_request(&mut conn, &mut request)).await??;
        timeout(DEADLINE, conn.write_all(&replies[index][keep as usize])).await??;
        if !keep {
            return Ok(());
        }
    }
}

fn reply(status: &str, kind: &str, data: &[u8]) -> [Vec<u8>; 2] {
    ["close","keep-alive"].map(|connection| {
        let mut out = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nConnection: {connection}\r\nContent-Length: {}\r\n\r\n",data.len()).into_bytes();
        out.extend_from_slice(data);
        out
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let mode = std::env::args().nth(1).unwrap();
    let bind = "127.0.0.1:0";
    if mode == "udp" {
        let sock = UdpSocket::bind(bind).await?;
        println!("{}", sock.local_addr()?.port());
        let mut data = [0; 8192];
        loop {
            let (n, peer) = sock.recv_from(&mut data).await?;
            sock.send_to(&data[..n], peer).await?;
        }
    }
    let replies = if mode == "tcp" {
        None
    } else {
        let data = std::fs::read(std::env::args().nth(2).unwrap())?;
        Some(Arc::new([
            reply("200 OK", "text/plain; charset=utf-8", b"hello\n"),
            reply("200 OK", "application/octet-stream", &data),
            reply("404 Not Found", "text/plain; charset=utf-8", b"missing\n"),
        ]))
    };
    let slots = Arc::new(Semaphore::new(MAX_CLIENTS));
    let listener = TcpListener::bind(bind).await?;
    println!("{}", listener.local_addr()?.port());
    loop {
        let slot = slots.clone().acquire_owned().await.unwrap();
        let (conn, _) = listener.accept().await?;
        conn.set_nodelay(true)?;
        let replies = replies.clone();
        tokio::spawn(async move {
            let _slot = slot;
            match replies {
                Some(r) => http(conn, r).await,
                None => echo(conn).await,
            }
        });
    }
}
