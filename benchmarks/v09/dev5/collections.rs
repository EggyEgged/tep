#[unsafe(no_mangle)]
pub extern "C" fn collections(which: u64, n: u64, mut x: u64) -> u64 {
    let mut a = Vec::with_capacity(n as usize);
    for i in 0..n {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        a.push(match which {
            1 => i,
            2 => n - i,
            3 if i % 251 == 0 => x % n,
            3 => i,
            4 => x >> 59,
            5 if x & 15 != 0 => 0,
            6 => i.min(n - i),
            7 => (i + n / 4) % n,
            _ => x,
        });
    }
    a.sort_unstable();
    a.iter().zip(1..).fold(0u64, |acc, (x, i)| acc.wrapping_add(x.wrapping_mul(i)))
}
