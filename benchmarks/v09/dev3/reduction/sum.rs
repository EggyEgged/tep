#[unsafe(no_mangle)]
pub unsafe extern "C" fn wide_sum(data: *const i32, n: usize, initial: i64) -> i64 {
    let values = unsafe { std::slice::from_raw_parts(data, n) };
    initial + values.iter().copied().map(i64::from).sum::<i64>()
}
