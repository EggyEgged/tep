#![no_std]

unsafe extern "C" {
    fn abort() -> !;
}

/// # Safety
/// A non-null output must point to a writable, exclusive usize. For a
/// supported nonzero length, non-null input must refer to that many readable,
/// initialized bytes in one allocation, disjoint from the output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tep_count_byte(
    data: *const u8,
    len: usize,
    wanted: u8,
    out: *mut usize,
) -> i32 {
    if out.is_null() {
        return 1;
    }
    if len == 0 {
        // SAFETY: The output was checked and is writable by contract.
        unsafe { out.write(0) };
        return 0;
    }
    if data.is_null() {
        return 1;
    }
    if len > isize::MAX as usize {
        return 2;
    }
    // SAFETY: The extent is valid and the input is readable by contract.
    let bytes = unsafe { core::slice::from_raw_parts(data, len) };
    let mut found = 0usize;
    for byte in bytes {
        if *byte == wanted {
            let Some(next) = found.checked_add(1) else {
                // SAFETY: libc abort has no preconditions. Keep checked
                // arithmetic without linking the rest of Rust's panic machinery.
                unsafe { abort() };
            };
            found = next;
        }
    }
    // SAFETY: The output is exclusive and the input borrow has ended.
    unsafe { out.write(found) };
    0
}
