# tep implementation status

**2026-12-25 UTC · 0.3.0-dev.2 · edition 1 · x86-64 Linux**

This is a development checkpoint — **not** a stable release. The language,
bundled interfaces, and private ABI can still change, and no independent
memory safety certification is claimed.

Read [the implementation notes](IMPLEMENTATION.md), [the changelog](CHANGELOG.md),
and [validation guide](docs/project/validation.md). The handbook also includes
longer-term designs. Commit `a9a693f` is the 0.3.0-dev.1 checkpoint and
`63ea455` is the original 0.1.0-dev baseline.

## Last verified build

Rust 1.100.1, Clang/LLVM 23.1.7, GCC 16.2.1, GNU binutils 2.47, OpenSSL 4.1.1
(lazy `dlopen`), and SQLite 3.55.0 (`taskapi`) on x86-64 Linux. Build with
`cargo build --release --locked`; the driver reports `tep 0.3.0-dev.2`,
`edition 1`, `host x86_64-pc-linux-gnu`, `backend clang version 23.1.7`.

| Check | 0.1.0-dev | 0.3.0-dev.1 | 0.3.0-dev.2 |
| --- | ---: | ---: | ---: |
| Cargo workspace tests, debug | 80 | 93 | 118 |
| Cargo workspace tests, release | 80 | 93 | 118 |
| Standalone examples matching across VM + dev + release | 31 | 41 | 46 |
| `scripts/sanitize.sh` checks | 36 | 52 | 54 |
| Application packages (`scripts/apps.py`) | — | 8 (11 inline tests) | 9 (15 inline tests) |
| `taskapi` end-to-end checks (release & ASan) | — | — | 44 HTTP + restart/config/DB/logs |
| Frozen `scores` package tests | 4 | 4 | 4 |
| Freestanding dev / release (`text` bytes) | pass | pass | pass (2,448 / 94) |
| C FFI staticlib (`count.a` + `count.h`) | pass | pass | pass |

Formatting (`cargo fmt --all --check`), locked Clippy with warnings denied,
debug and release builds, `scripts/freestanding.sh`, `scripts/differential.py`,
`examples/scores` (`test`/`run`/`doc`), `examples/apps` (`check`/`test`/`build --release`),
`scripts/apps.py --release`, `scripts/apps.py --sanitize`, and
`tests/ffi/count.tep --emit staticlib` all exited 0.

The 118 cargo tests span `tep` (checkpoint 4, driver 7, editor 4, ffi 3,
networking 4, packages 9), `tep_compiler` (unit 5, fixtures 2, oracle 20,
ownership 18, patterns 12, scalar 3), `tep_frontend` (unit 6, syntax 10), and
`tep_llvm` (unit 1, native 10). The 54 sanitizer checks cover all 46 standalone
examples, five runtime fixtures (`drop`, `guard`, `watch`, `failure`,
`process`), one forced vector growth failure, one flat-table rehash allocation
failure (`FAIL_AT=2`, replacing the four chained-table slots `4..7`), and the
isolated hosted fixture. HTTPS/TLS verification with ASan/LSan zero leaks runs
inside `tools/tep/tests/networking.rs` (`https_tls_verification_and_asan_zero_leaks`).

## Scope by subsystem (Agents 1–7)

| Area | 0.3.0-dev.2 status and entry points |
| --- | --- |
| Ownership & Oracle (Agent 1) | Forward-only dynamic permission oracle decoupled from static liveness (`interpreter/loans.rs`), nested named regions & `impl` lifetimes (`resolve/regions.rs`), `borrowck` join/loop checks, 20 corrupted-MIR oracle tests (`tests/oracle.rs`), 18 ownership tests. |
| Traits, Objects & Iterators (Agent 2) | `ImplDef` coherence checks (`traits.rs`), owned `Box[dyn Trait]` with unified vtable slot-0 drop (`tep_llvm/src/emit/mod.rs`), nominal `VecIntoIter[T]`, escaping iterator adapters (`skip`, `take`, `skip_while`, `rev`, `chain`, `zip`, `enumerate`, `flatten`, `flat_map`, `copied`, `step_by`, `min_by`, `max_by`, `partition`). See `examples/{box_dyn,iterators_escaping}.tep`. |
| Collections & Algorithms (Agent 3) | Flat open-addressing `HashMap`/`HashSet` with backward-shift deletion and `Entry` API (`alloc/collections.tep`), `TreeMap`/`TreeSet` `contains_key`/`get_mut`/`get_or_insert`/`for_each_mut`/`keys`/`values`/`into_entries`, `Deque` `with_capacity`/`try_reserve`/`front_mut`/`back_mut`/`retain`/`into_iter`, `Vec` SymMerge stable sort, introsort unstable sort, `binary_search`, `partition_point`, `dedup`, `drain`, `extend_from_slice`. See `examples/{map_entry,vec_algos}.tep`. |
| Hosted, Time & Structured (Agent 4) | `pipe2(O_CLOEXEC\|O_NONBLOCK)` + `poll(2)` bounded process capture and `Child` handles (`runtime/process.inc`), `std.fs` `OpenOptions`/`Metadata`/`create_dir_all`/`remove_dir_all`/`copy`/symlinks/limited reads, `std.io` `Read`/`Write`/`Seek`/`Cursor`/`BufReader`/`BufWriter` limits, `std.path` normalization/prefix ops, `std.random` OS entropy, `std.math` helpers, pure-tep Gregorian/ISO 8601 `std.time` (`examples/datetime.tep`), expanded `std.json` constructors/typed accessors. |
| Networking & TLS (Agent 5) | Hardened sockets (`set_nodelay`, `local_addr`, `peer_addr`, `receive_from`, separate read/write timeouts), strict streaming HTTP/1.1 with smuggling checks, `Limits`, `Router`, `Client`, redirects, and lazy OpenSSL 4.1.1 `dlopen`/`dlsym` TLS 1.2+ (`runtime/tls.inc`, `library/std/tls.tep`) enforcing `SSL_VERIFY_PEER` + hostname/IP checks. |
| Tooling, LSP, Docs & Apps (Agent 6) | Receipted pre-frontend BLAKE3 incremental cache (`tools/tep/src/cache.rs`), cross-package LSP index (`lsp/index.rs`) with `workspace/symbol`, `references`, `definition`, `hover`, `dot` completion, submodule docs with source links, workspace doc index, `tep test --doc`, nested raw-pointer FFI (`compiler/tep_compiler/src/ffi.rs`), and `taskapi` (`examples/apps/taskapi/`). |
| Verification, Benchmarks & Docs (Agent 7) | Version `0.3.0-dev.2`, `taskapi` wired into `scripts/apps.py` (release + ASan/UBSan with `-lsqlite3`), full validation matrix green, `owned` and `library` reruns, matched C/Rust/tep suite ([v03_compare](benchmarks/v03_compare/README.md)), and updated docs. |

## Measurements

### 0.3.0-dev.1 -> 0.3.0-dev.2 deltas (historical baselines preserved)

Re-running [owned](benchmarks/owned/README.md) (20 rounds, 1 allocation in all rows):
32,768-element full consume measured **346.08 ± 51.11 -> 252.79 ± 82.42 µs**;
16,384-element full consume measured **194.38 ± 19.97 -> 116.15 ± 31.04 µs**.

Re-running [library](benchmarks/library/README.md) (20 rounds):

| Workload | 0.3.0-dev.1 µs (allocs) | 0.3.0-dev.2 µs (allocs) | Notable change |
| --- | ---: | ---: | --- |
| `hash_map` (4,096 keys) | 526.08 ± 182.64 (8,213) | 633.22 ± 107.10 (11) | 746x fewer allocations |
| `hash_set` (4,096 keys) | 583.55 ± 110.05 (8,213) | 558.77 ± 40.13 (11) | 746x fewer allocations |
| `tree_map` (4,096 keys) | 867.93 ± 195.10 (31) | 927.72 ± 282.71 (15) | 2.1x fewer allocations |
| `sort` (512 reverse) | 339.65 ± 17.86 (10) | 16.75 ± 2.21 (10) | 20.3x faster (SymMerge) |
| `buffered` (8,192 lines) | 2,705.21 ± 106.32 (8,218) | 3,573.83 ± 1,016.84 (8,218) | high dispersion |
| `fresh_output` (single-file obj) | 379.22 ± 2.28 ms | 729.71 ± 5.12 ms | larger stdlib |
| `cached_output` (file-mode obj) | 72.31 ± 1.81 ms | 173.75 ± 1.46 ms | frontend runs in file mode |

### Matched tep vs C vs Rust ([v03_compare](benchmarks/v03_compare/README.md))

| Workload | tep µs (allocs) | C µs (allocs) | Rust µs (allocs) |
| --- | ---: | ---: | ---: |
| `hashmap` (4,096 ins/get/rem) | 738.43 ± 154.77 (11) | 567.51 ± 87.06 (11) | 495.15 ± 69.54 (12) |
| `vec_sort_search_dedup` (4,096) | 1,328.13 ± 229.79 (13) | 756.97 ± 201.00 (10) | 267.00 ± 42.67 (12) |
| `owned_consume` (32,768) | 374.55 ± 91.37 (1) | 115.67 ± 24.60 (1) | 147.32 ± 23.14 (1) |
| `lazy_chain` (32,768, take 4,096) | 16.94 ± 1.54 (0) | 11.13 ± 3.53 (0) | 73.56 ± 8.74 (0) |
| `http_parse` (10,000 owned) | 27,366.22 ± 211.67 (230,000) | 2,620.38 ± 735.34 (150,000) | 4,685.10 ± 1,420.59 (150,000) |
| `http_loopback` (200 reqs) | 12.17 ± 1.04 ms | 8.89 ± 1.06 ms | 8.58 ± 1.07 ms |
| Compile `jsonfmt --release` | cold 307.04 ± 5.89 ms | — | warm hit 15.97 ± 1.69 ms (19.2x) |

Every difference >10% is analyzed honestly in [v03_compare/README.md](benchmarks/v03_compare/README.md).
The biggest measured gaps are `http_parse` (10.44x C / 5.84x Rust, 23 vs 15 allocs/req
due to eager `split()` vectors and `runtime/alloc.inc` growing `0 -> 1 -> 2 -> 4`),
`vec_sort_search_dedup` (4.97x Rust due to SymMerge rotations vs buffered Timsort/driftsort),
and `owned_consume` (3.24x C due to checked arithmetic, per-push capacity checks, and cursor tracking).
Earlier [count](benchmarks/count/README.md) and [abstractions](benchmarks/abstractions/README.md)
benchmarks remain untouched.

## Remaining limitations

- **Compiler & language (Agents 1–2):** `match` remains statement-only (no
  `let x = match ...`). `f"..."` interpolation accepts identifiers and direct
  field accesses, not arbitrary expressions or method calls. Arbitrary
  specialization, generic trait declarations, generic `Drop`, borrowed closure
  results, and recursive owners remain restricted. Panic aborts without
  unwinding. The forward-only oracle still shares AST/type data and MIR
  lowering with the compiler (not an independent formal proof).
- **Collections & allocation (Agent 3):** Empty `Vec` growth starts at capacity
  1 (`0 -> 1 -> 2 -> 4`), causing extra reallocations on small vectors.
  `HashMap` uses `Slot[K, V]` enum layout (higher constant overhead than
  SIMD control-byte tables) and lacks SIMD probing; `Vec.sort()` uses in-place
  SymMerge instead of buffered Timsort/driftsort. Several collection iterators
  (`keys`, `values`, `TreeMap.iter`, `Deque.iter`, `HashSet.iter`) still
  return materialized `Vec`s. Hash functions are non-cryptographic (avoid
  untrusted adversarial keys).
- **Hosted, networking & FFI (Agents 4–5):** Targets x86-64 Linux/glibc only;
  TLS relies on runtime `dlopen` of OpenSSL 4.1.1-compatible `libssl.so` /
  `libcrypto.so`. `http.read_request` still reads headers byte-by-byte via
  `net.read_headers`, `http.write_response` uses a fixed 10 s write timeout,
  `http.parse_request` allocates eagerly via `split()`, and there is no HTTP/2,
  keep-alive pool, or async I/O. No standard `CString`/`CStr` helpers or C
  function-pointer FFI types exist (`taskapi` passes `ptr.null()` as `*const u8`
  for `SQLITE_STATIC`). `std.env.get` returns `Result[String, IoError]` rather
  than `Option[String]`. `std.json` construction still reparses encoded text.
- **Tooling & apps (Agent 6):** Inline `test` blocks only register in a
  package's root file (not submodules). Pre-frontend fingerprint caching
  applies to project builds (not single-file mode). Workspace locks remain
  per member, with no package registry or feature resolver. `taskapi` is
  single-threaded blocking HTTP with `Connection: close`.

## Next implementation tasks

1. Raise initial non-zero `Vec` capacity in `runtime/alloc.inc` (e.g. `4` or
   `8`), and replace eager `split()` allocations and repeated scans in
   `std.http.parse_request` with single-pass slice parsing; switch
   `net.read_headers` / `http.read_request` to buffered reads.
2. Benchmark a buffered Timsort/driftsort for `Vec.sort()` and a compact
   metadata array for `HashMap` to close the remaining gap against C and Rust.
3. Add expression-level `match`, submodule `test` discovery, C function-pointer
   FFI types, and standard `CString`/`CStr` wrappers (removing the workarounds
   noted in `examples/apps/taskapi/README.md`).
4. Extend `http.write_response` to accept `Limits`, add optional keep-alive,
   and replicate the validation suite on a second host/architecture before
   considering a stable release candidate.
