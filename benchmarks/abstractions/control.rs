#[unsafe(no_mangle)]
pub extern "C" fn bench_rust(n: usize) -> usize {
    let mut x = 1usize;
    for _ in 0..n {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
    }
    x
}
