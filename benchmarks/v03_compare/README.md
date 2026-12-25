# Matched tep, C, and Rust Benchmarks (0.3.0-dev.2)

Run `python3 benchmarks/v03_compare/run.py` on Linux x86-64 with Python 3,
Cargo, Clang, and Rust installed. Raw observations, tool versions, host info,
and dispersion statistics are written to [linux-x86_64.json](linux-x86_64.json).

## Host and methodology

- **Host:** Linux x86-64 (`target/release/tep` 0.3.0-dev.2, Clang 23.1.7 `-O3`,
  rustc 1.100.1 `-O` edition 2024).
- **Kernels:** 20 fresh processes per language and workload in seeded
  shuffled order (`random.Random(2026)`). Each process runs one warm-up call
  that verifies the exact checksum, resets the allocation counters, then times
  one checked call with `CLOCK_MONOTONIC`. Allocations count linker-wrapped
  `malloc`, `realloc`, and `calloc` calls (excluding allocator internals).
- **Loopback HTTP:** 20 interleaved rounds. Each server binds `127.0.0.1:0`
  and handles 200 sequential `GET /ping` requests from the same C client
  ([http_client.c](http_client.c)) with `Connection: close`.
- **Compilation:** 20 rounds building `examples/apps/jsonfmt` with
  `--release --frozen` to a new output path. The cold build removes the
  package `build/` directory first; the warm build immediately repeats the
  identical invocation to hit the pre-frontend fingerprint cache.

## Matched kernel results (20 samples, median ± MAD)

| Workload | n | tep µs (allocs) | C µs (allocs) | Rust µs (allocs) | tep / C | tep / Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `hashmap` (insert + get + remove) | 4,096 | 738.43 ± 154.77 (11) | 567.51 ± 87.06 (11) | 495.15 ± 69.54 (12) | 1.30x | 1.49x |
| `vec_sort_search_dedup` | 4,096 | 1,328.13 ± 229.79 (13) | 756.97 ± 201.00 (10) | 267.00 ± 42.67 (12) | 1.75x | 4.97x |
| `owned_consume` (non-Copy Vec) | 32,768 | 374.55 ± 91.37 (1) | 115.67 ± 24.60 (1) | 147.32 ± 23.14 (1) | 3.24x | 2.54x |
| `lazy_chain` (filter + map + take 4096) | 32,768 | 16.94 ± 1.54 (0) | 11.13 ± 3.53 (0) | 73.56 ± 8.74 (0) | 1.52x | 0.23x |
| `http_parse` (owned headers + lookup) | 10,000 | 27,366.22 ± 211.67 (230,000) | 2,620.38 ± 735.34 (150,000) | 4,685.10 ± 1,420.59 (150,000) | 10.44x | 5.84x |

## Loopback HTTP GET round-trip (200 sequential requests/sample)

| Server | Median ± MAD (ms) | Median µs/req | tep / server |
| --- | ---: | ---: | ---: |
| tep (`std.http.read_request` / `write_response`) | 12.17 ± 1.04 | 60.85 | 1.00x |
| C (buffered 4 KiB `recv`, static reply) | 8.89 ± 1.06 | 44.45 | 1.37x |
| Rust (buffered 4 KiB `read`, static reply) | 8.58 ± 1.07 | 42.90 | 1.42x |

## Compilation (`examples/apps/jsonfmt --release --frozen`)

| Mode | Median ± MAD (ms) | Median peak RSS (KiB) | Speedup vs cold |
| --- | ---: | ---: | ---: |
| Cold build (no `build/` cache) | 307.04 ± 5.89 | 94,346 | 1.0x |
| Warm incremental (pre-frontend fingerprint hit) | 15.97 ± 1.69 | 53,346 | 19.2x |

## Honest analysis of differences >10%

Every workload except `lazy_chain` vs Rust showed tep >10% slower than C or
Rust. None of these results are hidden or tuned away:

1. **`hashmap` (1.30x C, 1.49x Rust; identical 11 allocs vs C):**
   [kernels.c](kernels.c) matches tep's exact SplitMix64 `mix_hash`, 0.75 load
   factor, and backward-shift deletion. tep's remaining gap reflects
   `Slot[K, V]` enum discriminant overhead, separate aligned variant payload
   layout, bounds checks on `self.slots[idx]`, and `core.mem.replace` moves.
   Rust's `HashMap` uses SIMD control bytes (`hashbrown`). Compared to
   0.3.0-dev.1's chained table (8,213 allocs), tep's flat open-addressing
   table cut allocations by **746x**.
2. **`vec_sort_search_dedup` (1.75x C `qsort`, 4.97x Rust; 13 vs 10/12 allocs):**
   tep's `Vec.sort()` uses iterative bottom-up stable merge sort with in-place
   SymMerge, incurring extra rotations, swaps, and bounds checks on duplicate-heavy
   input compared to Rust's buffered Timsort/driftsort. In addition,
   `runtime/alloc.inc` grows empty vectors `0 -> 1 -> 2 -> 4 -> ...` (first
   capacity 1 rather than 4 or 8), adding 1–3 extra reallocations on growth.
   (On 512 reverse-ordered items in [library](../library/README.md), SymMerge
   still sped up sorting **20.3x**, from 339.65 µs to 16.75 µs.)
3. **`owned_consume` (3.24x C, 2.54x Rust; 1 alloc in all three):**
   tep performs checked overflow arithmetic, runtime capacity checks on every
   `push`, and cursor/drop-state bookkeeping during iteration.
4. **`lazy_chain` (1.52x C, 0.23x Rust; 0 allocs in all three):**
   tep's fused iterator loop compiles close to C (16.94 vs 11.13 µs across
   8,192 inspected values before `take(4096)` stops). In this run Rust's
   `Range::filter().map().take().sum()` consistently landed at 59–84 µs (two
   samples at 32.25 µs); raw samples are preserved in
   [linux-x86_64.json](linux-x86_64.json).
5. **`http_parse` (10.44x C, 5.84x Rust; 230,000 vs 150,000 allocs):**
   `std.http.parse_request` calls `line.split(" ")` and
   `raw_lines.split("\r\n")`, both eagerly allocating `Vec[&str]` from
   capacity 0 (`0 -> 1 -> 2 -> 4` = 3 reallocs each), and grows
   `headers.items` from capacity 0 (`0 -> 1 -> 2 -> 4` = 3 reallocs). That
   accounts for all 8 extra allocations per request (23 vs 15 in C and Rust:
   1 raw copy + 3 + 3 + 3 + 8 header key/value strings + 5 request-line/target
   strings = 23). In addition, strict validation scans lines multiple times
   with bounds checks.
6. **`http_loopback` (1.37x C, 1.42x Rust):**
   The tep server performs strict `read_request` / `write_response` validation,
   `monotonic_ms()` deadline checks, owned header allocations, and byte-at-a-time
   header reading via `net.read_headers`, whereas the minimal C and Rust servers
   read into a 4 KiB stack buffer and write a static byte slice.
7. **Warm compilation:**
   The new pre-frontend BLAKE3 fingerprint cache (`tools/tep/src/cache.rs`)
   skips parsing, type checking, IR emission, and Clang when inputs are
   unchanged, dropping `jsonfmt --release` rebuilds from 307.04 ms to 15.97 ms.
