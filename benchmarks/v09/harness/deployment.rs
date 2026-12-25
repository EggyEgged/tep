#![cfg_attr(any(trace, browser), no_std)]

#[cfg(empty)]
fn main() {}

#[cfg(args)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    println!("{}", args.iter().map(String::len).sum::<usize>());
}

#[cfg(trace)]
#[unsafe(no_mangle)]
pub extern "C" fn tep_trace() -> i32 {
    let levels = [true, false, true, true, true, false, false, false];
    let mut high = false;
    let mut pending = 0;
    let mut result = 0;
    for (i, level) in levels.into_iter().enumerate() {
        if level == high {
            pending = 0;
            continue;
        }
        pending += 1;
        if pending == 3 {
            let tick = i as i32 + 1;
            pending = 0;
            high = level;
            result = if high { tick * 10 } else { result + tick };
        }
    }
    result
}

#[cfg(browser)]
mod browser_api {
    unsafe extern "C" {
        fn record_sum(value: i32);
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn add(a: i32, b: i32) -> i32 {
        let Some(sum) = a.checked_add(b) else {
            core::arch::wasm32::unreachable()
        };
        // SAFETY: The host supplies the synchronous scalar callback.
        unsafe { record_sum(sum) };
        sum
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn count(data: *const u8, length: usize, byte: u8) -> usize {
        if length == 0 {
            return 0;
        }
        // SAFETY: The driver supplies a live initialized linear-memory span.
        let bytes = unsafe { core::slice::from_raw_parts(data, length) };
        bytes.iter().filter(|x| **x == byte).count()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn escape(mut x: f64, mut y: f64, cx: f64, cy: f64) -> i32 {
        let mut n = 0;
        while n < 96 && x * x + y * y <= 4.0 {
            let next = x * x - y * y + cx;
            y = 2.0 * x * y + cy;
            x = next;
            n += 1;
        }
        n
    }
}
