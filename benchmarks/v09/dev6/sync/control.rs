// Same fixed-count transfers and C callback as the pthread and tep adapters.
use std::{sync::Barrier, thread};
unsafe extern "C" {
    fn now_ns() -> u64;
}

fn channel<const WIDTH: usize>(
    n: usize,
    cap: usize,
    senders: usize,
    readers: usize,
    skew: bool,
    seed: u64,
) -> u64 {
    let (tx, rx) = if cap == usize::MAX {
        crossbeam_channel::unbounded()
    } else {
        crossbeam_channel::bounded(cap)
    };
    let boundary = |p| {
        if !skew {
            n * p / senders
        } else if p == 0 {
            0
        } else {
            n / 2 + (n - n / 2) * (p - 1) / (senders - 1)
        }
    };
    thread::scope(|scope| {
        for lane in 0..senders {
            let tx = &tx;
            scope.spawn(move || {
                for i in boundary(lane)..boundary(lane + 1) {
                    tx.send([i as u64 + seed; WIDTH]).unwrap();
                }
            });
        }
        (0..readers)
            .map(|lane| {
                let rx = &rx;
                scope.spawn(move || {
                    let mut sum = 0;
                    for _ in (lane..n).step_by(readers) {
                        let value = rx.recv().unwrap();
                        assert_eq!(value[0], value[WIDTH - 1]);
                        sum += value[0];
                    }
                    sum
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .sum()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn transfer(
    n: usize,
    cap: usize,
    p: usize,
    c: usize,
    skew: usize,
    seed: u64,
    width: usize,
) -> u64 {
    match width {
        1 => channel::<1>(n, cap, p, c, skew != 0, seed),
        64 => channel::<64>(n, cap, p, c, skew != 0, seed),
        _ => unreachable!(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dispatch(
    p: usize,
    jobs: usize,
    reps: usize,
    ctx: *mut std::ffi::c_void,
    body: extern "C" fn(*mut std::ffi::c_void, usize),
    marks: &mut [u64; 2],
) {
    let barrier = Barrier::new(p);
    let ctx = ctx as usize;
    let work = |lane: usize| {
        if p > 1 {
            barrier.wait();
        }
        for i in lane * jobs / p..(lane + 1) * jobs / p {
            body(ctx as *mut std::ffi::c_void, i);
        }
        if p > 1 {
            barrier.wait();
        }
    };
    thread::scope(|s| {
        for i in 1..p {
            let f = &work;
            s.spawn(move || {
                for _ in 0..=reps {
                    f(i);
                }
            });
        }
        work(0);
        marks[0] = unsafe { now_ns() };
        for _ in 0..reps {
            work(0);
        }
        marks[1] = unsafe { now_ns() };
    });
}
