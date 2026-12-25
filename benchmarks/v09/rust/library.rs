use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::fmt::Write;

fn sample(i: usize, seed: usize) -> usize {
    (i + seed) * 48271 % 65521
}

fn key(i: usize, seed: usize) -> usize {
    (i * 2654435761) ^ seed
}

fn mix(x: usize, delta: usize) -> usize {
    (x ^ (x >> 14)).wrapping_mul(33).wrapping_add(delta)
}

fn first(x: usize) -> usize {
    mix(x, 17)
}

fn second(x: usize) -> usize {
    mix(x, 31)
}

trait Step {
    fn apply(&self, x: usize) -> usize;
}

struct Offset(usize);
struct Twice(usize);

impl Step for Offset {
    fn apply(&self, x: usize) -> usize {
        mix(x, self.0)
    }
}

impl Step for Twice {
    fn apply(&self, x: usize) -> usize {
        mix(x, self.0 * 2)
    }
}

fn specialized<T: Step>(op: T, n: usize, seed: usize) -> usize {
    (0..n).fold(seed, |x, _| op.apply(x))
}

fn virtual_loop(op: &dyn Step, n: usize, seed: usize) -> usize {
    (0..n).fold(seed, |x, _| op.apply(x))
}

enum Event {
    Single(usize),
    Pair(usize, usize),
    Skip,
}

fn event(x: usize) -> Event {
    match x % 3 {
        0 => Event::Single(x),
        1 => Event::Pair(x, x % 11),
        _ => Event::Skip,
    }
}

fn transform(x: usize) -> Result<usize, usize> {
    let value = (!x.is_multiple_of(7)).then_some(x).ok_or(3usize)?;
    Ok(value * 2)
}

struct Ticket(usize);

impl Drop for Ticket {
    fn drop(&mut self) {
        assert!(self.0 < 65521)
    }
}

fn checksum(text: &str) -> usize {
    text.bytes()
        .enumerate()
        .map(|(i, x)| (i + 1) * x as usize)
        .sum()
}

fn piece(i: usize) -> &'static str {
    if i % 2 == 0 { "abλ," } else { "xy🐍," }
}

const INTS: [&str; 8] = ["0", "852", "19", "12345", "78281", "99", "651", "96"];
const REALS: [&str; 8] = [
    "0.125", "8.25e2", "19.5", "12345.0", "78.25", "99.5", "651.25", "96.75",
];

// This workload's schema is a flat JSON array of nonnegative integers.
fn json_roundtrip(n: usize, seed: usize) -> usize {
    let mut raw = String::from("[");
    for i in 0..n {
        if i > 0 {
            raw.push_str(", ");
        }
        raw.push_str(INTS[sample(i, seed) % 8]);
    }
    raw.push(']');
    let inside = raw
        .strip_prefix('[')
        .unwrap()
        .strip_suffix(']')
        .unwrap()
        .trim();
    let mut values = Vec::new();
    if !inside.is_empty() {
        for token in inside.split(',').map(str::trim) {
            assert!(!token.starts_with('+') && (token == "0" || !token.starts_with('0')));
            values.push(token.parse::<usize>().unwrap());
        }
    }
    let mut packed = String::from("[");
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            packed.push(',');
        }
        write!(packed, "{value}").unwrap();
    }
    packed.push(']');
    checksum(&packed)
}

// Owned fields and rows, CRLF records, quoted commas and doubled quotes.
// Every generated record ends with CRLF and contains no embedded newlines.
fn csv_roundtrip(n: usize, seed: usize) -> usize {
    let mut raw = String::new();
    for i in 0..n {
        raw.push_str(if (i + seed) % 2 == 0 {
            "a,\"b,b\",é\r\n"
        } else {
            "α,\"a\"\"x\",9\r\n"
        });
    }
    let mut rows = Vec::new();
    for line in raw.lines() {
        let mut row = Vec::new();
        let mut rest = line;
        loop {
            let mut field = String::new();
            if let Some(after) = rest.strip_prefix('"') {
                rest = after;
                loop {
                    let (prefix, suffix) = rest.split_once('"').unwrap();
                    field.push_str(prefix);
                    rest = suffix;
                    if let Some(after) = rest.strip_prefix('"') {
                        field.push('"');
                        rest = after;
                    } else {
                        break;
                    }
                }
            } else {
                let len = rest.find(',').unwrap_or(rest.len());
                field.push_str(&rest[..len]);
                rest = &rest[len..];
            }
            row.push(field);
            if rest.is_empty() {
                break;
            }
            rest = rest.strip_prefix(',').unwrap();
        }
        assert_eq!(row.len(), 3);
        rows.push(row);
    }
    let mut packed = String::new();
    for row in rows {
        for (i, field) in row.iter().enumerate() {
            if i > 0 {
                packed.push(',');
            }
            packed.push('"');
            for c in field.chars() {
                if c == '"' {
                    packed.push('"');
                }
                packed.push(c);
            }
            packed.push('"');
        }
        packed.push_str("\r\n");
    }
    checksum(&packed)
}

#[unsafe(no_mangle)]
pub extern "C" fn library(which: usize, n: usize, seed: usize) -> usize {
    let samples = (0..n).map(|i| sample(i, seed));
    match which {
        0..=2 => {
            let mut v = Vec::with_capacity(if which == 0 { 0 } else { n });
            for x in samples {
                v.push(x);
            }
            if which == 2 {
                v.into_iter().sum()
            } else {
                v.iter().sum()
            }
        }
        3 | 4 => {
            let mut m = HashMap::with_capacity(n);
            for (i, x) in samples.enumerate() {
                m.insert(key(i, seed), x);
            }
            if which == 4 {
                let total = (0..n).map(|i| m.remove(&key(i, seed)).unwrap()).sum();
                assert!(m.is_empty());
                total
            } else {
                (0..n).map(|i| m[&key(i, seed)]).sum()
            }
        }
        5 => {
            let mut keys = HashSet::with_capacity(n);
            for i in 0..n {
                keys.insert(key(i, seed));
            }
            (0..2 * n).filter(|&i| keys.contains(&key(i, seed))).count()
        }
        6 => {
            let mut m = BTreeMap::new();
            for (i, x) in samples.enumerate() {
                m.insert(key(i, seed), x);
            }
            (0..n).map(|i| m[&key(i, seed)]).sum()
        }
        7 => {
            let mut keys = BTreeSet::new();
            for i in 0..n {
                keys.insert(key(i, seed));
            }
            (0..2 * n).filter(|&i| keys.contains(&key(i, seed))).count()
        }
        8 => {
            let mut q = VecDeque::with_capacity(n);
            for (i, x) in samples.enumerate() {
                if i % 2 == 0 {
                    q.push_front(x);
                } else {
                    q.push_back(x);
                }
            }
            (1..=n).map(|i| i * q.pop_front().unwrap()).sum()
        }
        9 => {
            let mut q = BinaryHeap::new();
            for x in samples {
                q.push(x);
            }
            (1..=n).map(|i| i * q.pop().unwrap()).sum()
        }
        10 => {
            let mut v = samples.map(|x| x % 503).collect::<Vec<_>>();
            v.sort_unstable();
            v.dedup();
            v.iter().enumerate().map(|(i, x)| (i + 1) * (x + 1)).sum()
        }
        11 => (0..n).fold(seed, |x, _| first(x)),
        12 => {
            let f: fn(usize) -> usize = if seed % 2 == 0 { second } else { first };
            (0..n).fold(seed, |x, _| f(x))
        }
        13 => specialized(Offset(seed), n, seed),
        14 => {
            let a = Offset(seed);
            let b = Twice(seed);
            let op: &dyn Step = if seed % 2 == 0 { &b } else { &a };
            virtual_loop(op, n, seed)
        }
        15 => {
            let apply = |v| mix(v, seed);
            (0..n).fold(seed, |x, _| apply(x))
        }
        16 => samples.filter(|x| x % 2 == 0).map(|x| x * 3 + 1).sum(),
        17 => {
            let evens = samples.filter(|x| x % 2 == 0);
            let mapped = evens.map(|x| x * 3 + 1);
            let mut total = 0;
            for x in mapped {
                total += x;
            }
            total
        }
        18 => samples
            .map(|x| match event(x) {
                Event::Single(x) => x,
                Event::Pair(x, y) => x * y,
                Event::Skip => 0,
            })
            .sum(),
        19 => samples
            .map(|x| transform(x).unwrap_or_else(|code| code))
            .sum(),
        20 => {
            let boxes: Vec<_> = samples.map(|x| Box::new(Ticket(x))).collect();
            boxes.into_iter().map(|item| item.0).sum()
        }
        21..=24 => {
            let mut text = String::new();
            for i in 0..n {
                text.push_str(piece(seed + i));
            }
            match which {
                22 => {
                    text.push_str("::");
                    text.find("::").unwrap()
                }
                23 => {
                    let parts: Vec<_> = text.split(',').collect();
                    parts
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (i + 1) * (p.len() + 1))
                        .sum()
                }
                24 => checksum(&text.replace(',', "||")),
                _ => checksum(&text),
            }
        }
        25 => {
            let mut raw = Vec::with_capacity(n * 7);
            for i in 0..n {
                raw.extend_from_slice(piece(seed + i).as_bytes());
            }
            checksum(&String::from_utf8(raw).unwrap())
        }
        26 => (0..n).map(|i| checksum(&format!("{i}:{seed};"))).sum(),
        27 => samples.map(|x| INTS[x % 8].parse::<usize>().unwrap()).sum(),
        28 => samples
            .map(|x| (REALS[x % 8].parse::<f64>().unwrap() * 8.) as usize)
            .sum(),
        29 => json_roundtrip(n, seed),
        30 => csv_roundtrip(n, seed),
        _ => panic!("unknown library kernel"),
    }
}
