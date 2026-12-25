use std::collections::HashMap;

struct Item {
    value: usize,
}

struct Request {
    #[allow(dead_code)]
    method: String,
    target: String,
    #[allow(dead_code)]
    path: String,
    #[allow(dead_code)]
    query: String,
    #[allow(dead_code)]
    version: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn parse_request_owned(raw: String) -> Option<Request> {
    let trimmed = raw.strip_suffix("\r\n\r\n")?;
    if trimmed.contains('\0') {
        return None;
    }
    let (line, rest) = match trimmed.split_once("\r\n") {
        Some(parts) => parts,
        None => (trimmed, ""),
    };
    if line.contains('\r') || line.contains('\n') {
        return None;
    }
    let mut parts = line.split(' ');
    let method = parts.next()?;
    let target = parts.next()?;
    let version = parts.next()?;
    if parts.next().is_some() || !target.starts_with('/') || version != "HTTP/1.1" {
        return None;
    }
    let mut headers = Vec::new();
    if !rest.is_empty() {
        for hline in rest.split("\r\n") {
            let (name, value) = hline.split_once(':')?;
            if name.is_empty() {
                return None;
            }
            headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
        }
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };
    Some(Request {
        method: method.to_string(),
        target: target.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        version: version.to_string(),
        headers,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_work(which: usize, n: usize) -> usize {
    let mut total: usize = 0;
    match which {
        0 => {
            let mut map: HashMap<usize, usize> = HashMap::new();
            for i in 0..n {
                let _ = map.insert(i, i);
            }
            for i in 0..n {
                total += *map.get(&i).expect("present");
            }
            let mut removed: usize = 0;
            for i in 0..n {
                removed += map.remove(&i).expect("removed");
            }
            assert!(removed == total && map.is_empty());
            total
        }
        1 => {
            let mut values: Vec<usize> = Vec::new();
            let mut state: u64 = 123456789;
            for _ in 0..n {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                values.push(((state >> 33) % 2048) as usize);
            }
            values.sort();
            let mut hits: usize = 0;
            for i in 0..n {
                if values.binary_search(&(i % 2048)).is_ok() {
                    hits += 1;
                }
            }
            values.dedup();
            hits * 100000 + values.len()
        }
        2 => {
            let mut values: Vec<Item> = Vec::with_capacity(n);
            for i in 0..n {
                values.push(Item { value: i });
            }
            for item in values {
                total += item.value;
            }
            total
        }
        3 => (0..n)
            .filter(|x| x % 2 == 0)
            .map(|x| x * 3 + 1)
            .take(4096)
            .sum(),
        _ => {
            let raw = "GET /tasks?status=open&limit=20 HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nUser-Agent: bench/1.0\r\nAccept: application/json\r\nConnection: close\r\n\r\n";
            for _ in 0..n {
                let req = parse_request_owned(raw.to_string()).expect("valid");
                total += req.target.len();
                total += req.header("host").expect("host").len();
                total += req.header("connection").expect("connection").len();
            }
            total
        }
    }
}
