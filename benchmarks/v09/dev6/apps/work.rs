use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::sync::{Mutex, mpsc::sync_channel};
use std::{fs, thread};

fn hash(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .fold(0usize, |x, &b| x.wrapping_mul(257).wrapping_add(b as usize))
}

fn lines(path: &str, mixed: bool) -> usize {
    let mut r = BufReader::new(fs::File::open(path).unwrap());
    let mut line = String::new();
    let mut total = 0usize;
    let mut index = 0;
    loop {
        line.clear();
        if r.read_line(&mut line).unwrap() == 0 {
            break;
        }
        index += 1;
        let s = match line.strip_suffix('\n') {
            Some(s) => s.strip_suffix('\r').unwrap_or(s),
            None => line.as_str(),
        };
        assert!(s.len() <= 8192);
        if mixed {
            total = total.wrapping_add(hash(s.as_bytes()) ^ index)
        } else if s.contains("needle") {
            total += index
        }
    }
    total
}

fn numeric(n: usize, seed: usize) -> usize {
    let mut a: Vec<_> = (0..n).map(|i| (i * 73 + seed) % 1009).collect();
    let mut b = a.clone();
    for _ in 0..16 {
        for (x, out) in a.windows(5).zip(&mut b[2..]) {
            *out = (x[0] + x[1] + 4 * x[2] + x[3] + x[4]) / 8;
        }
        std::mem::swap(&mut a, &mut b);
    }
    a.into_iter().enumerate().map(|(i, x)| (i + 1) * x).sum()
}

fn process(mode: usize, i: usize, n: usize) -> usize {
    if mode == 5 {
        return numeric(n, i);
    }
    let path = format!("shard-{i}");
    if mode < 2 {
        return lines(&path, mode == 1);
    }
    let text = fs::read_to_string(path).unwrap();
    if mode == 2 {
        let v: Vec<usize> = serde_json::from_str(&text).unwrap();
        v.into_iter().enumerate().map(|(j, x)| (j + 1) * x).sum()
    } else {
        text.lines()
            .flat_map(|line| line.split(',').enumerate())
            .map(|(j, x)| (j + 1) * x.parse::<usize>().unwrap())
            .sum()
    }
}

fn pipeline(n: usize) -> usize {
    let (tx, rx) = sync_channel(64);
    let worker = thread::spawn(move || {
        for i in 0..n {
            tx.send(i * 37 % 1009).unwrap()
        }
    });
    let result = (0..n).map(|i| (i + 1) * rx.recv().unwrap()).sum();
    worker.join().unwrap();
    result
}

fn run(mode: usize, lanes: usize, n: usize) -> usize {
    if mode == 7 {
        return pipeline(n);
    }
    if mode == 4 {
        let workers: Vec<_> = (0..lanes)
            .map(|i| {
                thread::spawn(move || {
                    let mut text = fs::read_to_string(format!("shard-{i}")).unwrap();
                    text.make_ascii_lowercase();
                    let mut local = HashMap::new();
                    for word in text.split_ascii_whitespace() {
                        if let Some(v) = local.get_mut(word) {
                            *v += 1;
                        } else {
                            local.insert(word.to_owned(), 1usize);
                        }
                    }
                    local
                })
            })
            .collect();
        let mut all = HashMap::new();
        for task in workers {
            for (word, count) in task.join().unwrap() {
                *all.entry(word).or_insert(0usize) += count;
            }
        }
        return all.into_iter().fold(0usize, |v, (s, k)| {
            v.wrapping_add(hash(s.as_bytes()).wrapping_mul(k * k))
        });
    }
    if mode == 6 {
        let store = Mutex::new(HashMap::new());
        thread::scope(|scope| {
            for lane in 0..lanes {
                let store = &store;
                scope.spawn(move || {
                    for i in 0..n {
                        let key = (i * 37 + lane) % 4093;
                        *store.lock().unwrap().entry(key).or_insert(0usize) += 1;
                    }
                });
            }
        });
        return store
            .into_inner()
            .unwrap()
            .into_iter()
            .map(|(k, v)| (k + 1) * v * v)
            .sum();
    }
    let jobs: Vec<_> = (0..lanes)
        .map(|i| thread::spawn(move || process(mode, i, n)))
        .collect();
    jobs.into_iter().enumerate().fold(0usize, |s, (i, job)| {
        s.wrapping_add((i + 1).wrapping_mul(job.join().unwrap()))
    })
}

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let [mode, lanes, n] = args[..] else {
        panic!("mode lanes size")
    };
    assert!(mode <= 7 && (1..=64).contains(&lanes) && (4..=10000000).contains(&n));
    println!("{}", run(mode, lanes, n));
}
