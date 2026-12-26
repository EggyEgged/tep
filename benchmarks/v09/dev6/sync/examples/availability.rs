use crossbeam_channel::{TryRecvError, TrySendError, bounded};

fn main() {
    let mut args = std::env::args().skip(1);
    let full = args.next().unwrap() == "1";
    let n = args.next().unwrap().parse::<u64>().unwrap();
    let seed = args.next().unwrap().parse::<u64>().unwrap();
    std::thread::spawn(|| {}).join().unwrap();
    let (tx, rx) = bounded(64);
    tx.try_send(seed).unwrap();
    assert_eq!(rx.try_recv(), Ok(seed));
    if full {
        for i in 0..64 {
            tx.try_send(seed + i).unwrap();
        }
    }
    let begin = std::time::Instant::now();
    if full {
        for i in 0..n {
            let x = seed + i;
            assert_eq!(tx.try_send(x), Err(TrySendError::Full(x)));
        }
    } else {
        for _ in 0..n {
            assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
        }
    }
    let elapsed = begin.elapsed();
    if full {
        for i in 0..64 {
            assert_eq!(rx.try_recv(), Ok(seed + i));
        }
    }
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
    tx.try_send(seed).unwrap();
    assert_eq!(rx.try_recv(), Ok(seed));
    println!("{}", elapsed.as_nanos());
}
