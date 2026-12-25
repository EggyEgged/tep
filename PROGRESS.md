# tep implementation status

**2026-12-25 UTC · 0.4.0-dev.1 · edition 1 · x86-64 Linux**

This is a development checkpoint — **not** a stable release. The language,
bundled interfaces, and private ABI can still change, and no independent
memory safety certification is claimed.

Read [the implementation notes](IMPLEMENTATION.md), [the changelog](CHANGELOG.md),
and [validation guide](docs/project/validation.md). The handbook also includes
longer-term designs. Commit `eb84842` is the 0.3.0-dev.2 baseline,
`a9a693f` is the 0.3.0-dev.1 checkpoint and
`63ea455` is the original 0.1.0-dev baseline.

## Last verified build

Rust 1.100.1, Clang/LLVM 23.1.7, GCC 16.2.1, GNU binutils 2.47, OpenSSL 4.1.1
(lazy `dlopen`), and SQLite 3.55.0 (`taskapi`) on x86-64 Linux. Build with
`cargo build --release --locked`; the driver reports `tep 0.4.0-dev.1`,
`edition 1`, `host x86_64-pc-linux-gnu`, `backend clang version 23.1.7`.

| Check | 0.1.0-dev | 0.3.0-dev.1 | 0.3.0-dev.2 | 0.4.0-dev.1 |
| --- | ---: | ---: | ---: | ---: |
| Cargo workspace tests, debug | 80 | 93 | 118 | 136 |
| Cargo workspace tests, release | 80 | 93 | 118 | 136 |
| Standalone examples matching across VM + dev + release | 31 | 41 | 46 | 51 |
| `scripts/sanitize.sh` checks | 36 | 52 | 54 | 60 |
| Application packages (`scripts/apps.py`) | — | 8 (11 inline tests) | 9 (15 inline tests) | 15 (41 inline tests) |
| `taskapi` end-to-end checks (release & ASan) | — | — | 44 HTTP + restart/config/DB/logs | 64 HTTP + concurrent CRUD/rollback/restart/config/DB/logs |
| Frozen `scores` package tests | 4 | 4 | 4 | 4 |
| Freestanding dev / release (`text` bytes) | pass | pass | pass (2,448 / 94) | pass (2,448 / 94) |
| C FFI staticlib (`count.a` + `count.h`) | pass | pass | pass | pass |

The locked builds, Rust formatting and Clippy with warnings denied passed.
All new tep source files passed `tep fmt --check`. The formatter now aligns
method documentation with its declaration. Five modified existing library
files still differ from the formatter's default layout (`alloc.collections`,
`alloc.vec`, `std.http`, `std.net` and `std.tls`). The [validation guide](docs/project/validation.md)
gives the build and test commands.

- All 51 top-level examples matched across the checked interpreter and both
  native profiles. The 60 ASan/UBSan checks include these examples, the C
  string example, five runtime fixtures, two allocation failures and one
  hosted I/O fixture.
- The [concurrency suite](scripts/concurrency.py) ran 21 examples and eight
  regressions in both native profiles, verified LLVM IR and ran ASan/UBSan
  with leak detection and TSan. The basic async example also appears in the
  top-level suite. Three symbol checks found no async runtime symbols in
  the hello, native thread and parallel iterator executables.
- All 15 packages passed in debug, release and sanitized application runs.
  The suite runs the inline tests separately from the instrumented binaries.
  The SQLite service also passed checks for rollback, restart persistence,
  bad configuration, invalid databases and structured logging.
- The frozen scores package passed test, run and documentation generation.
  Independent C drivers linked and ran in both profiles. Workspace tests
  include C callbacks and local TLS clients with trusted, untrusted and
  mismatched certificates.

## 0.4.0-dev.1 implementation

- [Native concurrency](docs/systems/concurrency.md) covers structural
  `Send` and `Sync`, scoped captures, threads, pools, local storage,
  synchronized owners, atomics, channel ownership and parallel iterators.
- [Async programming](docs/systems/async.md) covers pinned future frames,
  polling, cancellation, scheduling, async locks and channels, timers,
  sockets, HTTP, TLS, files and subprocesses. Hosted operations stay out of
  core-only images.
- Language and library changes include value-producing matches, richer
  interpolation, mutable slice iteration, lazy adapters, reusable strings,
  C string views, callback signatures and configurable HTTP write timeouts.
  The driver discovers submodule tests and caches single-file builds.
- [Applications](examples/apps/README.md) include a file processor,
  parallel statistics and Mandelbrot rendering, a concurrent HTTP server,
  local chat and a task scheduler. The [SQLite API](examples/apps/taskapi/README.md)
  separates four HTTP workers from a single connection owner using bounded
  queues. Mutations run in explicit transactions and reply after commit.

## Historical 0.3.0-dev.2 implementation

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

- Native concurrency targets x86-64 Linux/glibc. TLS uses dynamically loaded
  OpenSSL. The Rust workspace keeps its unsafe-code restrictions. Native
  runtime code in C still needs independent review. The tests cover finite
  interleavings and cannot prove memory safety, race freedom or progress.
  The interpreter executes pure async bodies sequentially and shares compiler
  infrastructure. It cannot validate native scheduling.
- Owned worker, channel and shared storage payloads have conservative
  lifetime restrictions. Nested reborrows and scoped helpers need more
  coverage. A guard retains its allocation. Extracting a value with guards
  outstanding can panic. Generic trait declarations, generic destructors,
  recursive ownership and borrowed closure results remain restricted.
  Panic aborts without unwinding.
- The runtime handle stays on its owner's thread even when worker tasks run
  in parallel. Cancellation is cooperative. A blocked worker or CPU-bound
  task can delay shutdown. Cancelling an I/O future cannot undo side effects
  already submitted. Joining a cancelled task panics.
- The HTTP/1.1 pool bounds idle connections. Applications must separately
  bound active work. Custom trust roots bypass pooling to isolate TLS
  configurations. HTTP/2 and pipelining are outside this checkpoint.
  The chat demo trusts local clients to request shutdown and can lose
  messages under pressure. One slow database operation can delay all API
  requests.
- Several collection iterators still materialize vectors. Hashing assumes
  non-adversarial keys. Workspace lockfiles remain per member. The historical
  performance measurements above describe earlier builds.

## Next implementation tasks

1. Exercise more controlled interleavings and inject failures during scoped
   spawn, cancellation, wakeup, disconnection and runtime shutdown.
2. Extend loan tests for nested helpers, reborrows and future conversion.
   Review C reference counts, memory orderings and destruction independently.
3. Test additional TLS server and client combinations, slow peers and
   shutdown under load. Repeat validation on a second machine before
   extending platform claims.
4. Defer comparative benchmarks and collection tuning to the optimization
   milestone.
