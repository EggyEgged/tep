// Four blocking HTTP workers for sequential requests on loopback connections.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::thread;

use std::ffi::{CStr, CString};
unsafe extern "C" {
    fn tasks_open();
    fn tasks_request(
        request: *const u8,
        body: *const u8,
        n: usize,
        out: *mut u8,
        cap: usize,
    ) -> i32;
    fn tasks_close();
}

fn serve(stream: TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let mut input = BufReader::new(stream);
    let mut header = String::with_capacity(256);
    let mut body = Vec::new();
    let mut out = Vec::with_capacity(1024);
    loop {
        header.clear();
        while !header.ends_with("\r\n\r\n") {
            let read = (&mut input)
                .take((65536 - header.len()) as u64)
                .read_line(&mut header)?;
            assert_ne!(read, 0);
        }
        let mut lines = header.strip_suffix("\r\n\r\n").unwrap().split("\r\n");
        let start = lines.next().unwrap();
        let mut host = false;
        let mut close = false;
        let mut size = None;
        for (idx, line) in lines.enumerate() {
            let (key, value) = line.split_once(':').unwrap();
            assert!(idx < 100 && !key.is_empty());
            let value = value.trim();
            if key.eq_ignore_ascii_case("host") {
                host = !value.is_empty();
            }
            if key.eq_ignore_ascii_case("connection") {
                close = value.eq_ignore_ascii_case("close");
            }
            assert!(!key.eq_ignore_ascii_case("transfer-encoding"));
            if key.eq_ignore_ascii_case("content-length") {
                assert!(size.is_none() && value.bytes().all(|b| b.is_ascii_digit()));
                size = Some(value.parse::<usize>().unwrap());
            }
        }
        let size = size.unwrap_or(0);
        assert!(host && size <= 4096);
        body.resize(size, 0);
        input.read_exact(&mut body)?;
        let request = CString::new(start).unwrap();
        let mut payload = [0u8; 4096];
        // tasks_request borrows the request and body only until it returns,
        // serializes SQLite internally and writes at most payload.len() bytes.
        let code = unsafe {
            tasks_request(
                request.as_bytes_with_nul().as_ptr(),
                body.as_ptr(),
                size,
                payload.as_mut_ptr(),
                payload.len(),
            )
        };
        let data = CStr::from_bytes_until_nul(&payload).unwrap().to_bytes();
        let status = match code {
            200 => "200 OK",
            201 => "201 Created",
            400 => "400 Bad Request",
            404 => "404 Not Found",
            _ => unreachable!(),
        };
        let mime = "application/json";
        let connection = if close { "close" } else { "keep-alive" };
        out.clear();
        write!(
            out,
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: {connection}\r\n\r\n",
            data.len()
        )?;
        out.extend_from_slice(data);
        input.get_mut().write_all(&out)?;
        if close {
            return Ok(());
        }
    }
}

fn main() -> io::Result<()> {
    let n = std::env::args().nth(1).unwrap().parse::<isize>().unwrap();
    assert!(n > 0);
    let remaining = AtomicIsize::new(n);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    unsafe { tasks_open() };
    let result = thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while remaining.fetch_sub(1, Ordering::Relaxed) > 0 {
                    let (stream, _) = listener.accept().unwrap();
                    serve(stream).unwrap();
                }
            });
        }
        println!("http://{}/", listener.local_addr()?);
        io::stdout().flush()
    });
    unsafe { tasks_close() };
    result
}
