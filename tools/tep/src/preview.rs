//! Read-only loopback preview. No command, upload or compilation endpoint.
use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

#[derive(Clone, Default, Args)]
pub struct Preview {
    /// Open in the default browser.
    #[arg(long)]
    open: bool,
    /// Serve on IPv4 loopback until interrupted.
    #[arg(long)]
    serve: bool,
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Write the API under a package version directory.
    #[arg(long)]
    pub versioned: bool,
}

fn open(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    let tool = "explorer.exe";
    #[cfg(target_os = "macos")]
    let tool = "open";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let tool = "xdg-open";
    Command::new(tool)
        .arg(url)
        .spawn()
        .context("could not launch browser")?;
    Ok(())
}
fn request(mut stream: TcpStream, root: &Path, entry: &str, play: bool) -> Result<()> {
    let timeout = Some(Duration::from_secs(3));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    let mut reader = BufReader::new(&stream).take(8192);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_ascii_whitespace();
    let method = parts.next();
    let path = parts
        .next()
        .unwrap_or_default()
        .split('?')
        .next()
        .unwrap_or_default();
    let route = path.strip_prefix('/').unwrap_or_default();
    let route = if route.is_empty() { entry } else { route };
    let mut header = String::new();
    let mut local = false;
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("host")
        {
            local = value.trim() == stream.local_addr()?.to_string();
        }
    }
    let allowed = route.split('/').all(|s| {
        !s.is_empty()
            && s != ".."
            && s != "."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_+.-".contains(&b))
    });
    let path = root.join(route);
    let permitted = if !allowed
        || !local
        || method != Some("GET")
        || !path.is_file()
        || !path.canonicalize()?.starts_with(root)
    {
        false
    } else if play {
        matches!(
            route,
            "index.html" | "app.js" | "worker.js" | "tep-playground.wasm"
        )
    } else {
        route.ends_with(".html") && artifact::matches_receipt(&path, None)?
    };
    if !permitted {
        stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )?;
        return Ok(());
    }
    let mime = if route.ends_with(".wasm") {
        "application/wasm"
    } else if route.ends_with(".js") {
        "text/javascript"
    } else {
        "text/html; charset=utf-8"
    };
    let data = fs::read(&path)?;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        data.len()
    )?;
    stream.write_all(&data)?;
    Ok(())
}
impl Preview {
    pub fn show(&self, index: &Path, base: Option<&Path>, play: bool) -> Result<()> {
        if !self.open && !self.serve {
            return Ok(());
        }
        let index = index.canonicalize()?;
        if !self.serve {
            return open(index.to_str().context("invalid output path")?);
        }
        let root = base.unwrap_or(index.parent().unwrap()).canonicalize()?;
        let entry = index
            .strip_prefix(&root)?
            .to_string_lossy()
            .replace('\\', "/");
        let listener = TcpListener::bind(("127.0.0.1", self.port))?;
        let url = format!("http://{}/{entry}", listener.local_addr()?);
        println!("{url}");
        std::io::stdout().flush()?;
        if self.open {
            open(&url)?
        }
        // Browsers may preconnect without sending headers. Keep those
        // connections from blocking the compiler or the next script request.
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for stream in listener.incoming() {
                        let Ok(stream) = stream else { break };
                        if let Err(err) = request(stream, &root, &entry, play) {
                            eprintln!("preview: {err}");
                        }
                    }
                });
            }
        });
        Ok(())
    }
}
pub fn playground(dir: Option<PathBuf>, open: bool, port: u16) -> Result<i32> {
    let dir = dir.unwrap_or_else(|| {
        toolchain::playground()
            .ok()
            .filter(|p| p.join("index.html").is_file())
            .unwrap_or_else(|| PathBuf::from("target/playground"))
    });
    anyhow::ensure!(
        dir.join("tep-playground.wasm").is_file(),
        "install the playground component or run scripts/playground.sh"
    );
    Preview {
        open,
        port,
        serve: true,
        versioned: false,
    }
    .show(&dir.join("index.html"), None, true)?;
    Ok(0)
}
