unsafe extern "C" {
    fn observe(data: *const u8, len: usize);
}

#[unsafe(no_mangle)]
pub extern "C" fn retention(skew: usize, n: usize, seed: usize) -> usize {
    let source: Vec<u8> = (0..65536).map(|i| (i + seed) as u8).collect();
    let mut cache = vec![Vec::new(); 1024];
    let mut x = seed as u32;
    for _ in 0..n {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut slot = x as usize >> 22;
        if skew != 0 && x & 7 != 0 {
            slot &= 63;
        }
        let size = 1 + ((x as usize >> 6) & 65535);
        let body = source[..size].to_vec();
        // The observer consumes initialized bytes and retains no pointer.
        unsafe { observe(body.as_ptr(), size) };
        cache[slot] = body;
    }
    cache
        .iter()
        .filter_map(|b| b.last().map(|&v| b.len() * v as usize))
        .sum()
}
