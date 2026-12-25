#[derive(Default)]
struct Stats {
    n: usize,
    sum: f64,
    lo: f64,
    hi: f64,
}

fn report(data: &[u8]) -> Result<(), &'static str> {
    let mut cols = Vec::new();
    let mut field = Vec::new();
    let (mut rows, mut at) = (0, 0);
    while at < data.len() {
        let mut col = 0;
        loop {
            field.clear();
            if data.get(at) == Some(&b'"') {
                at += 1;
                loop {
                    let ch = *data.get(at).ok_or("unclosed quote")?;
                    at += 1;
                    if ch == b'"' {
                        if data.get(at) != Some(&b'"') {
                            break;
                        }
                        at += 1;
                    }
                    field.push(ch);
                }
            } else {
                while let Some(&b) = data.get(at) {
                    match b {
                        b',' | b'\r' | b'\n' => break,
                        b'"' => return Err("quote inside field"),
                        _ => field.push(b),
                    }
                    at += 1;
                }
            }
            if rows == 0 {
                cols.push(Stats::default());
            }
            let s = cols.get_mut(col).ok_or("extra column")?;
            col += 1;
            if let Ok(x) = std::str::from_utf8(&field).unwrap().trim().parse::<f64>() {
                if s.n == 0 || x < s.lo {
                    s.lo = x;
                }
                if s.n == 0 || x > s.hi {
                    s.hi = x;
                }
                s.n += 1;
                s.sum += x;
            }
            match data.get(at) {
                None => break,
                Some(b',') => at += 1,
                Some(b'\r' | b'\n') => {
                    at += 1;
                    if data[at - 1] == b'\r' && data.get(at) == Some(&b'\n') {
                        at += 1;
                    }
                    break;
                }
                _ => return Err("invalid delimiter"),
            }
        }
        if col != cols.len() {
            return Err("missing column");
        }
        rows += 1;
    }
    println!("{rows} rows, {} columns", cols.len());
    for (i, s) in cols.iter().enumerate() {
        if s.n != 0 {
            println!(
                "column {}: count={} sum={} min={} max={} mean={}",
                i + 1,
                s.n,
                s.sum,
                s.lo,
                s.hi,
                s.sum / (s.n as f64)
            );
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.len() != 1 {
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(args.next().unwrap())?;
    report(text.as_bytes())?;
    Ok(())
}
