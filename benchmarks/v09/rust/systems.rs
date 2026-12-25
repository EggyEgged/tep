// Linux systems workloads. Failed OS calls invalidate a sample.
use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_void};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;

fn add_atomic(c: &AtomicUsize, n: usize, seed: usize) {
    for i in 0..n {
        c.fetch_add(seed + i, Ordering::AcqRel);
    }
}
fn add_locked(c: &Mutex<usize>, n: usize, seed: usize) {
    for i in 0..n {
        *c.lock().unwrap() += seed + i;
    }
}

fn channel_sum(n: usize, seed: usize) -> usize {
    let (tx, rx) = mpsc::sync_channel(64);
    let producer = thread::spawn(move || {
        for i in 0..n {
            tx.send(seed + i).unwrap();
        }
    });
    let sum = (0..n).map(|i| rx.recv().unwrap() * (i + 1)).sum();
    producer.join().unwrap();
    sum
}

fn pool_sum(n: usize, seed: usize) -> usize {
    // A shared batch queue with two persistent workers and ordered results.
    let jobs: Vec<_> = (seed..seed + n)
        .map(|x| (x, std::sync::OnceLock::new()))
        .collect();
    let head = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                while let Some((x, out)) = jobs.get(head.fetch_add(1, Ordering::Relaxed)) {
                    out.set(x * x).unwrap();
                }
            });
        }
    });
    jobs.into_iter().map(|(_, v)| v.into_inner().unwrap()).sum()
}

fn parallel_sum(n: usize, seed: usize, workers: usize) -> usize {
    let data: Vec<_> = (seed..seed + n).map(|x| x * 37 % 1009).collect();
    thread::scope(|scope| {
        let threads: Vec<_> = (0..workers)
            .map(|i| {
                let chunk = &data[n * i / workers..n * (i + 1) / workers];
                scope.spawn(move || chunk.iter().map(|x| x * x).sum::<usize>())
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).sum()
    })
}

fn parallel_sort(n: usize, seed: usize) -> usize {
    let mut data: Vec<_> = (seed..seed + n).map(|x| x * 37 % 1009).collect();
    let (left, right) = data.split_at_mut(n / 2);
    thread::scope(|scope| {
        scope.spawn(|| left.sort());
        scope.spawn(|| right.sort());
    });
    let mut left = left.iter().peekable();
    let mut right = right.iter().peekable();
    let mut output = Vec::with_capacity(n);
    while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
        output.push(*if a <= b { left.next() } else { right.next() }.unwrap());
    }
    output.extend(left);
    output.extend(right);
    output.iter().enumerate().map(|(i, x)| (i + 1) * x).sum()
}

struct Runnable {
    id: usize,
    ready: Arc<Mutex<VecDeque<usize>>>,
}
impl Wake for Runnable {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref()
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.ready.lock().unwrap().push_back(self.id);
    }
}

async fn work(steps: usize, seed: usize) -> usize {
    let mut sum = 0;
    for i in 0..steps {
        let mut yielded = false;
        std::future::poll_fn(|cx| {
            if yielded {
                return Poll::Ready(());
            }
            yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
        sum += seed + i;
    }
    sum
}

fn schedule(count: usize, steps: usize, seed: usize) -> usize {
    // Cooperative current-thread executor, with one ready-queue entry per wake.
    let ready = Arc::new(Mutex::new((0..count).collect::<VecDeque<_>>()));
    let mut tasks: Vec<_> = (0..count)
        .map(|id| {
            let wake = Waker::from(Arc::new(Runnable {
                id,
                ready: ready.clone(),
            }));
            (Box::pin(work(steps, seed + id)), wake)
        })
        .collect();
    let mut sum = 0;
    loop {
        let Some(i) = ready.lock().unwrap().pop_front() else {
            break;
        };
        let (task, wake) = &mut tasks[i];
        if let Poll::Ready(x) = task.as_mut().poll(&mut Context::from_waker(wake)) {
            sum += x;
        }
    }
    sum
}

struct Token<'a> {
    cancelled: AtomicBool,
    parent: Option<&'a Token<'a>>,
}
impl Token<'_> {
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || self.parent.is_some_and(|p| p.cancelled())
    }
}
fn cancellation(n: usize, seed: usize) -> usize {
    let parent = Token {
        cancelled: AtomicBool::new(false),
        parent: None,
    };
    let children: Vec<_> = (0..n)
        .map(|_| {
            let child = Token {
                cancelled: AtomicBool::new(false),
                parent: Some(&parent),
            };
            assert!(!child.cancelled());
            child
        })
        .collect();
    thread::scope(|scope| {
        scope.spawn(|| parent.cancelled.store(true, Ordering::Release));
    });
    children
        .iter()
        .enumerate()
        .map(|(i, child)| {
            assert!(child.cancelled());
            seed + i
        })
        .sum()
}

unsafe extern "C" {
    fn mkstemp(path: *mut c_char) -> i32;
    fn mkdtemp(path: *mut c_char) -> *mut c_char;
    fn close(fd: i32) -> i32;
}

fn temporary(directory: bool) -> PathBuf {
    let mut path = std::env::temp_dir()
        .join("tep09_XXXXXX")
        .as_os_str()
        .as_bytes()
        .to_vec();
    path.push(0);
    // The buffer ends in six X bytes and a NUL, with room for the generated name.
    unsafe {
        if directory {
            assert!(!mkdtemp(path.as_mut_ptr().cast()).is_null());
        } else {
            let fd = mkstemp(path.as_mut_ptr().cast());
            assert!(fd >= 0);
            assert_eq!(close(fd), 0);
        }
    }
    path.pop();
    PathBuf::from(std::ffi::OsStr::from_bytes(&path))
}

fn file_sum(n: usize, seed: usize, lines: bool) -> usize {
    let path = temporary(false);
    let sum = if lines {
        let mut writer = BufWriter::new(File::create(&path).unwrap());
        for _ in 0..n {
            writer.write_all(b"abcdefghijklmno\n").unwrap();
        }
        writer.flush().unwrap();
        drop(writer);
        BufReader::new(File::open(&path).unwrap())
            .lines()
            .map(|line| line.unwrap().len() + seed)
            .sum()
    } else {
        let data: Vec<_> = (seed..seed + n).map(|x| x as u8).collect();
        fs::write(&path, data).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes.len(), n);
        bytes.into_iter().map(usize::from).sum()
    };
    fs::remove_file(path).unwrap();
    sum
}
fn directory_sum(n: usize, seed: usize) -> usize {
    let path = temporary(true);
    for i in 0..n {
        File::create(path.join(format!("{seed}-{i}"))).unwrap();
    }
    let names: Vec<_> = fs::read_dir(&path)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let mut sum = 0;
    for name in names {
        sum += name.len();
        fs::remove_file(path.join(name)).unwrap();
    }
    fs::remove_dir(path).unwrap();
    sum
}

fn tcp(n: usize, seed: usize) -> usize {
    let listen = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut client = TcpStream::connect(listen.local_addr().unwrap()).unwrap();
    let (mut server, _) = listen.accept().unwrap();
    let mut sum = 0;
    for i in 0..n {
        let mut data = [(seed + i) as u8];
        client.write_all(&data).unwrap();
        server.read_exact(&mut data).unwrap();
        server.write_all(&data).unwrap();
        client.read_exact(&mut data).unwrap();
        sum += usize::from(data[0]);
    }
    sum
}
fn udp(n: usize, seed: usize) -> usize {
    let server = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let to = server.local_addr().unwrap();
    let back = client.local_addr().unwrap();
    let mut sum = 0;
    for i in 0..n {
        let mut data = [(seed + i) as u8];
        assert_eq!(client.send_to(&data, to).unwrap(), 1);
        assert_eq!(server.recv(&mut data).unwrap(), 1);
        assert_eq!(server.send_to(&data, back).unwrap(), 1);
        assert_eq!(client.recv(&mut data).unwrap(), 1);
        sum += usize::from(data[0]);
    }
    sum
}

type Db = *mut c_void;
type Statement = *mut c_void;
unsafe extern "C" {
    fn sqlite3_open(name: *const c_char, db: *mut Db) -> i32;
    fn sqlite3_prepare_v2(
        db: Db,
        sql: *const c_char,
        len: i32,
        stmt: *mut Statement,
        tail: *mut *const c_char,
    ) -> i32;
    fn sqlite3_bind_int64(stmt: Statement, idx: i32, v: i64) -> i32;
    fn sqlite3_step(stmt: Statement) -> i32;
    fn sqlite3_reset(stmt: Statement) -> i32;
    fn sqlite3_finalize(stmt: Statement) -> i32;
    fn sqlite3_column_int64(stmt: Statement, idx: i32) -> i64;
    fn sqlite3_close(db: Db) -> i32;
}

fn sql_sum(n: usize, seed: usize) -> usize {
    let mut db = null_mut();
    // Pass only live SQLite handles, NUL-terminated C strings and opaque out
    // pointers. Each statement is finalized before closing its connection.
    unsafe {
        assert_eq!(sqlite3_open(c":memory:".as_ptr(), &mut db), 0);
        let prepare = |sql: &CStr| {
            let mut stmt = null_mut();
            assert_eq!(
                sqlite3_prepare_v2(db, sql.as_ptr(), -1, &mut stmt, null_mut()),
                0
            );
            stmt
        };
        let create = prepare(c"CREATE TABLE t(x INTEGER)");
        assert_eq!(sqlite3_step(create), 101);
        assert_eq!(sqlite3_finalize(create), 0);
        let insert = prepare(c"INSERT INTO t VALUES (?)");
        for i in 0..n {
            assert_eq!(sqlite3_bind_int64(insert, 1, (seed + i) as i64), 0);
            assert_eq!(sqlite3_step(insert), 101);
            assert_eq!(sqlite3_reset(insert), 0);
        }
        assert_eq!(sqlite3_finalize(insert), 0);
        let select = prepare(c"SELECT SUM(x) FROM t");
        assert_eq!(sqlite3_step(select), 100);
        let sum = sqlite3_column_int64(select, 0);
        assert_eq!(sqlite3_finalize(select), 0);
        assert_eq!(sqlite3_close(db), 0);
        sum.try_into().unwrap()
    }
}

fn token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn http_sum(n: usize, seed: usize) -> usize {
    let mut sum = 0;
    for id in seed..seed + n {
        let raw = format!(
            "GET /items/{id}?a=2 HTTP/1.1\r\nHost: localhost\r\nAccept: text/plain\r\nConnection: close\r\n\r\n"
        );
        let mut lines = raw.strip_suffix("\r\n\r\n").unwrap().split("\r\n");
        let mut start = lines.next().unwrap().split(' ');
        assert!(token(start.next().unwrap()));
        let target = start.next().unwrap();
        assert!(
            target.starts_with('/')
                && target.bytes().all(|b| b > 32 && b != 127)
                && start.next() == Some("HTTP/1.1")
                && start.next().is_none()
        );
        let (mut host, mut conn) = (None, None);
        for (index, line) in lines.enumerate() {
            let (key, value) = line.split_once(':').unwrap();
            assert!(index < 100 && token(key));
            let value = value.trim_matches([' ', '\t']);
            assert!(value.bytes().all(|b| b == 9 || (b >= 32 && b != 127)));
            if host.is_none() && key.eq_ignore_ascii_case("host") {
                host = Some(value);
            }
            if conn.is_none() && key.eq_ignore_ascii_case("connection") {
                conn = Some(value);
            }
        }
        sum += target.len() + host.unwrap().len() + conn.unwrap().len();
    }
    sum
}

#[unsafe(no_mangle)]
pub extern "C" fn systems(which: usize, n: usize, seed: usize) -> usize {
    match which {
        0 => (seed..seed + n)
            .map(|x| thread::spawn(move || x).join().unwrap())
            .sum(),
        1 => {
            let counter = Mutex::new(0);
            add_locked(&counter, n, seed);
            counter.into_inner().unwrap()
        }
        2 => {
            let cell = RwLock::new(0);
            let mut sum = 0;
            for i in 0..n {
                *cell.write().unwrap() = seed + i;
                sum += *cell.read().unwrap();
            }
            sum
        }
        3 => {
            let c = Arc::new(AtomicUsize::new(0));
            let d = c.clone();
            let t = thread::spawn(move || add_atomic(&d, n, seed));
            add_atomic(&c, n, seed);
            t.join().unwrap();
            c.load(Ordering::Acquire)
        }
        4 => channel_sum(n, seed),
        5 => pool_sum(n, seed),
        6..=8 => parallel_sum(n, seed, 1 << (which - 6)),
        9 => parallel_sort(n, seed),
        10 => schedule(n, 1, seed),
        11 => cancellation(n, seed),
        12 | 13 => file_sum(n, seed, which == 12),
        14 => directory_sum(n, seed),
        15 => tcp(n, seed),
        16 => udp(n, seed),
        17 => sql_sum(n, seed),
        18 => (seed..seed + n)
            .map(|x| {
                assert!(Command::new("/bin/true").status().unwrap().success());
                x
            })
            .sum(),
        19 => http_sum(n, seed),
        20 => schedule(1, n, seed),
        21 => {
            let c = Arc::new(Mutex::new(0));
            let d = c.clone();
            let t = thread::spawn(move || add_locked(&d, n, seed));
            add_locked(&c, n, seed);
            t.join().unwrap();
            *c.lock().unwrap()
        }
        _ => panic!("unknown systems workload"),
    }
}
