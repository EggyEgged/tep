# Changelog

## Unreleased

### 0.9.0-dev.6 · concurrency, parallelism and networking

- Stored eligible directly awaited children in the pinned parent. Reduced
  task and cancellation storage, made the join registration atomic and
  let the reactor make progress during repeated root self-wakes.
- Specialized ordered atomics, worker scheduling, ring notification and
  integer sorting. Inlined eligible stateless parallel iterator callbacks.
  Fixed a parallel partition error that could create a
  slice starting beyond the input when rounding up the chunk length.
- Indexed readiness events by generation. Added `TcpStream.write_vectored`
  and used contiguous scans and fewer temporary allocations for HTTP.
  Buffered file readers and writers now process runs of bytes.
- Added `json.append_quoted`. The task API writes its known response
  schema directly while retaining the generic limit checks on large lists.
- Added race and lifetime tests, differential protocol and file fixtures,
  a ten-way [study](docs/performance/DEV6.md) and separate scheduler,
  worker and loopback comparisons. See the [adverse results](benchmarks/v09/reports/linux-x64-dev6/REGRESSIONS.md).

### 0.9.0-dev.5 · algorithms and standard library

- Specialized native integer sorting and deduplication. Added bulk heap
  insertion, borrowed string queries, ASCII-folded insertion and bulk
  initialization of proven vacant slots.
- Kept bounded, nonescaping interpolation in the stack frame. Added
  `String.push_display`, direct decimal writes and exact fast paths for
  numeric conversion. Kept native default float spelling and rounding.
- Added block UTF-8 validation, short inline byte copies, Linux substring
  search, an ASCII split path and digit-range proofs for integer parsing.
- Added `csv.visit`, `csv.Decoder`, `json.reformat`, direct typed integer
  arrays and borrowed word iteration. Updated csvstats, jsonfmt and wordfreq.
- Published a [nine-way study](docs/performance/DEV5.md), [offline dashboard](benchmarks/v09/reports/linux-x64-dev5/index.html)
  and [regression ledger](benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md).
  The separate heap probe now tracks buffers returned by asprintf and getline.

### 0.9.0-dev.4 · runtime and memory

- Eliminated per-yield allocation for proven immediate awaits. Suspended
  futures reuse pinned locals. Tasks embed their wakers, ordinary results
  share storage with their owner, and cancellation releases deep chains iteratively.
- Coallocated pool results and inlined pointer-sized captures. Retained
  separate storage for large captures and over-aligned payloads.
- Accelerated short decimal conversion and integer interpolation, CSV,
  JSON, HTTP headers, string replacement, heap operations and AVL insertion.
  CSV and JSON builders can return buffers with different spare capacity.
- Added a [runtime and memory study](docs/performance/DEV4.md), instrumented
  heap census, sustained cache workloads, application comparisons and
  [offline dashboard](benchmarks/v09/reports/linux-x64-dev4/index.html).

### 0.9.0-dev.3 · native execution

- Added guarded loop versions for proven index, capacity and integer
  ranges, including sums widened from narrower integers. Preserved
  checked execution for other inputs.
- Kept local vector headers in registers through common insertions.
  Lowered literal initialization, buffer copies, pop, ordered removal
  and swap removal directly to LLVM operations.
- Added explicit [native release options](docs/performance/MODES.md) for
  O2/O3, host instruction selection, ThinLTO, full LTO and PGO.
- Reduced development link overhead on supported Linux installations.
  Compiler and linker compatibility checks guard the shortcut.
- Added a [seven-way native comparison](docs/performance/DEV3.md),
  [code generation study](docs/performance/CODEGEN.md) and
  [offline dashboard](benchmarks/v09/reports/linux-x64-dev3/index.html).

### 0.9.0-dev.2 · compiler and incremental builds

- Moved validation of the standard prelude into the toolchain build for
  compatible programs. The compiler loads individual helper bodies on demand.
- Reduced lexer allocation and syntax copying. Indexed trait and method
  candidates and reduced traversal during generic specialization.
- Changed ownership propagation, liveness storage and destructor cleanup
  while preserving move diagnostics and witness order.
- Added bounded per-session reuse of successful function checks and
  deterministic parallel body checking. `TEP_THREADS` controls the worker limit.
- Added import probes, conservative comment reuse, toolchain identity checks
  and coordinated artifact publication. Unverified native environments
  rebuild linked products. Opaque cross SDKs rebuild their runtime objects.
- Avoided an empty LLVM pruning pass for proven live Linux debug executables.
  The normal release pipeline still uses Clang at O3.
- Added opt-in timing, an [independent compiler comparison](benchmarks/v09/dev2/README.md)
  and an [offline dashboard](benchmarks/v09/reports/linux-x64-dev2/index.html).

### 0.9.0-dev.1 · performance baselines

- Limited ownership searches to paths with the same local and reused
  backward liveness results for unchanged exits.
- Lowered vector push and borrowed string append to a capacity check,
  checked growth when needed and a typed or byte-counted copy.
- Reused vacant hash slots below the growth threshold, filtered UTF-8
  search candidates and shared splitting logic. Short decimal fields
  use local storage for the terminator during native parsing.
- Added a [benchmark suite](benchmarks/v09/README.md), archived trials,
  [individual comparisons](benchmarks/v09/reports/linux-x64-dev1/REPORT.md)
  and [performance roadmap](docs/performance/OPTIMIZATION_PLAN.md).
  Results apply to the recorded datasets and host.

### 0.8.0-dev.1 · experimental developer ecosystem

- Added a [local registry](docs/tools/packages.md), named sources, Git
  and path resolution, features, aliases, development dependencies,
  version selection, caching, vendoring and verified source archives.
- Added prefix installations, channel labels, project pins, rollback,
  component management, doctor and [local bundles](distribution/README.md).
- Packaged a [VS Code extension](docs/tools/editor.md) and expanded the
  language server with incremental edits, navigation, diagnostics and
  checked refactorings. Added LLVM source metadata, GDB support, readable
  runtime values and [DAP debugging](docs/tools/debugger.md).
- Added a REPL, a local WebAssembly playground, eleven project templates,
  parallel builds and tests, watch commands, fixtures, parameterized and
  seeded tests, snapshots, function coverage, timeouts and benchmark history.
- Added versioned Markdown API pages with dependency links and a loopback
  preview. Wrote a [project-based book](docs/guide/book.md) and a
  [two-library delivery exercise](examples/ecosystem/README.md).
- Extended macro imports and provenance, shared callable return loans,
  const implementations, generic bounds, negative range formatting,
  JSON streaming, allocator-backed byte storage and task cancellation.
- Retained all 17 target descriptions. See [verification and remaining
  work](PROGRESS.md#08-checkpoint) before using this development build.

### 0.7.0-dev.1 · experimental metaprogramming and language ergonomics

- Extended bounded constant evaluation with text operations, array
  traversal, assertion messages, constant lengths, associated constants
  and privacy-aware [type and declaration queries](docs/reference/reflection.md).
- Added [file-local macros](docs/reference/macros.md), `tep expand`,
  [ten structural derives](docs/reference/derive.md) and checked record,
  enum and collection codecs in [std.json](docs/systems/structured.md).
- Added named calls, literal defaults, typed rest arguments, multiline
  closures, contextual generic function values and a restricted borrowed
  closure result. Added record shorthand, updates, expected enum variants,
  `.?` optional access, lazy `??` and expression-level `if`.
- Added [comprehensions](docs/reference/comprehensions.md), map and set
  literals, spreads, fixed repetition, inclusive and stepped iteration,
  interval and sequence patterns, conditional bindings and tuple assignment.
- Added raw and multiline strings, precision, bases, width and alignment,
  scalar text conversions, explicit operator traits, associated type
  defaults, static generic interfaces, uniform generic destruction and
  recursive owned data through Box and Vec.
- Updated formatting, editor support, package loading, API rendering,
  diagnostics and [examples](examples/metaprogramming/README.md).
  All 17 target descriptions and the original examples remain in place.

Compatibility notes for edition 1 are in [the tracker](PROGRESS.md).
The scope and restrictions of this development checkpoint remain experimental.

### 0.6.0-dev.1 · experimental cross-compilation and WebAssembly

- Added [17 target descriptions](docs/project/platforms.md), target-sized
  checking, interpretation and LLVM lowering, C scalar extension rules,
  conditional compilation, CPU feature checks and capability diagnostics.
- Added [local target management](docs/tools/cross-compilation.md),
  cross-linker and sysroot selection, runners, multi-target builds, package
  defaults, conditional dependencies, target-specific caches, docs and
  editor diagnostics.
- Extended Linux execution to four guest ABIs. Added
  [platform adapters](docs/systems/platform-runtime.md) for MinGW and Darwin,
  an owned native library loader and target-aware paths. Fixed async UDP
  handling at datagram boundaries.
- Added [browser modules and WASI Preview 1 commands](docs/systems/webassembly.md),
  generated JavaScript bindings, a linear-memory allocator, a browser
  calculator and an interactive Julia set explorer.
- Added [emulated board examples](examples/systems/boards/README.md) for
  Cortex-M, AArch64 and RV64, including interrupt entry, UART, panic tests
  and an optional AArch64 heap. Retained the x86-64 kernel suite.
- Added saturating byte SIMD, [portable examples](examples/portable/README.md),
  C and runtime probes, cross-application tests and a manual CI workflow.
  See [checkpoint results](PROGRESS.md) for execution coverage and gaps.

### 0.5.0-dev.1 · experimental systems programming

- Added [explicit layouts](docs/systems/layout.md), numeric unions with
  unsafe field access, packed and aligned records, single-word bitfields,
  assigned enum tags, byte order conversion and unaligned integer transfers.
- Extended [constant evaluation](docs/reference/constants.md) with functions,
  conditionals, loops, records, arrays, assertions, layout queries, constant
  parameters on aliases and conditional compilation.
- Added [SIMD, LLVM inline assembly and CPU queries](docs/systems/hardware.md),
  fences, volatile transfers and a bounded register bank. Added
  [explicit allocators](docs/systems/allocators.md), byte storage, arena,
  pool, fixed-buffer and interpreter checks for invalid raw memory operations.
- Extended scoped reborrows, retained distinct static input permissions and
  delayed task completion publication until frame destruction. Runtime
  shutdown releases queued blocking jobs without starting them.
- Added opaque C handles, variadic imports, callback ABI adaptation and
  independent layout and linkage tests.
- Added freestanding x86-64 images and [systems demonstrations](examples/systems/README.md).
  The [emulator suite](scripts/kernel.py) boots a GRUB kernel, a switch
  application and a CPU probe. See [verification and limits](PROGRESS.md).

### 0.4.0-dev.1 · native concurrency development checkpoint

- Added structural `Send`, `Sync` and `'static` checks, owned and scoped threads,
  thread pools and thread-local keys. User types cannot acquire runtime
  destructors by reusing a handle name.
- Added shared owners, lock guards, condition variables, barriers, permits,
  one-time initialization, atomic ordering, concurrent collections and
  bounded, unbounded, one-shot and broadcast messaging with receive selection.
- Added `async fn`, `await`, pinned native future frames, cancellation cleanup,
  single-threaded and multithreaded executors, timers, async channels and locks.
  Added epoll sockets, TLS, pooled HTTP/1.1, file and process operations.
- Added parallel iterator pipelines, disjoint mutable chunks, sorting,
  reductions, fork-join and configurable work-stealing pools.
- Added value-producing matches, expression interpolation, mutable slice
  iteration, lazy adapters, string buffer methods, C callback signatures,
  C strings, submodule tests, single-file caching and HTTP write timeouts.
- Added six [application packages](examples/apps/README.md) and concurrent
  HTTP handling with a single SQLite owner in the task API. Added sanitizer,
  stress, interleaving and compile-fail regressions.
- The initial host remains x86-64 Linux. New keywords `async` and `await`
  are reserved. See [status and limitations](PROGRESS.md) before use.

### 0.3.0-dev.2 · compiler hardening and feature completion

- Hardened the interpreter into an independent forward-only dynamic permission
  oracle (`interpreter/loans.rs`), decoupled from static liveness.
- Added `ImplDef` coherence checking, nested named regions and `impl` lifetimes,
  owned `Box[dyn Trait]` with unified vtable slot-0 drop, and multi-level C
  raw-pointer FFI validation (supporting `*mut *mut T` up to depth 16).
- Added nominal `VecIntoIter[T]`, escaping iterator adapters, `HashMap` flat
  open addressing with backward-shift deletion and `Entry` API (746x fewer
  allocations: 8,213 -> 11 for 4,096 keys), and `Vec` iterative merge sort
  (SymMerge), introsort, `binary_search`, `partition_point`, `dedup`, and `drain`.
- Added pure-tep Gregorian/ISO 8601 `Date`/`Time`/`DateTime`/`Timestamp`/`UtcOffset`
  in `std.time`, `pipe2`/`poll` bounded process capture and `Child` handles in
  `std.process`, expanded `std.fs`/`std.io`/`std.path`/`std.math`/`std.random`/
  `std.json`, strict streaming HTTP/1.1 with router and client, and lazy OpenSSL
  4.1.1 `dlopen`/`dlsym` TLS 1.2+ in `std.tls`.
- Added a receipted pre-frontend BLAKE3 incremental cache (`tools/tep/src/cache.rs`),
  cross-package LSP index/references/rename/workspace symbols, submodule docs
  with source links, workspace doc index, and `tep test --doc`.
- Added the 9th application package ([taskapi](examples/apps/taskapi/README.md),
  SQLite REST API via `@link("sqlite3")`), wired it into `scripts/apps.py` for
  both `--release` and `--sanitize`, added five standalone examples
  (`box_dyn`, `datetime`, `iterators_escaping`, `map_entry`, `vec_algos`), and
  added matched C/Rust/tep benchmarks in [v03_compare](benchmarks/v03_compare/README.md).
  Release gates remain open.

### 0.3.0-dev.1 · native application development

- Track projected liveness, nested named regions and projected interpreter
  generations. Consume noncopyable vectors with a constant-time cursor.
- Support local owned lazy chains, more reductions and borrowed sequence
  pairs, captured lazy fallbacks and reordered uniform implementation heads.
- Add hash and AVL maps and sets, a circular deque, a max heap, vector
  operations, UTF-8 text helpers, numeric parsing, math and seeded randomness.
- Add hosted files, paths, buffered streams, environment access, synchronous
  child processes, clocks, sockets, a minimal HTTP server API, JSON and CSV.
- Add virtual workspaces, package visibility checks, in-memory editor overlays,
  preferred formatting width, optional public documentation lint and HTML search.
- Exercise [eight application packages](examples/apps/README.md), add
  differential and allocation-failure checks and record [traversal](benchmarks/owned/README.md)
  and [library](benchmarks/library/README.md) benchmarks. Release gates remain open.

### Experimental abstraction checkpoint

- Added projected loan origins, direct mixed-lifetime records, shared reference
  substitutions, local vector pushes of references and checked mutable slice splits.
- Added interpreter loan identities, parent range checks, tracking through
  nested owners, generation checks, capacity simulation, failure injection
  and tests for deliberately damaged MIR.
- Added uniform generic implementations, generic methods, associated types,
  equalities, explicit trait selection and ambiguity diagnostics.
- Lowered typed function pointers, lifted closures and borrowed trait objects
  to native indirect calls, stack environments and read-only vtables.
- Added Iterator and IntoIterator contracts, custom loops, early exits and
  immediate lazy adapter chains. Added owned vector traversal with cleanup.
- Added generic outcome methods in tep, UTF-8 search, split and replacement,
  fallible vector growth, insertion, clearing, primitive membership and
  checked replace, swap and take.
- Added 15 standalone examples, JSON regressions, native failure injection
  and an [abstraction benchmark](benchmarks/abstractions/README.md).
  See [PROGRESS.md](PROGRESS.md) for supported cases and open work.

### Earlier native checkpoint

- Established the Rust workspace and the three initial native program fixtures.
- Added byte-accurate UTF-8 snapshots, diagnostic rendering, lexical layout and the edition 1 parser.
- Implemented type inference, scalar control flow, checked interpreted execution and native LLVM builds.
- Added format checking, artifact receipts, source diagnostics, JSON output and compiler stage inspection.
- Added concrete records, parameterized data declarations, enum coverage, nested patterns,
  methods, tuple destructuring, fixed arrays, slices, primitive conversions and propagation.
- Added CFG-based move and loan checks and conditional cleanup with user Drop implementations.
- Fixed missing indexed-loan split advice and assignment reservations in the scalar oracle.
- Added checked constants and generic type aliases, including array lengths and type/value cycle detection.
- Added generic function specialization, bound checks, concrete trait implementations and default methods.
- Added owned UTF-8 strings, vectors, boxes, interpolation, file reads, lines, trimming and a tep implementation of unsigned decimal parsing.
- Added checked arithmetic methods, fallible numeric conversions, scalar validation, optional indexing, UTF-8 range checks and eager outcome helpers.
- Added a local path package graph, deterministic lockfile, transactional dependency edits, native test discovery, linting and safe artifact cleanup.
- Added generated HTML, a stdio language server and TextMate highlighting.
- Added C imports and exports, static and shared libraries, generated headers, layout queries, record pointer probes and a core-only Linux link test.
- Added a matched C, Rust and tep byte-count benchmark, LLVM verification, sanitizer runs and checked diagnostic snapshots.
- Fixed partial writes into moved values with destructors, stored-loan liveness through borrowed containers, boxed destructor liveness and recursive type growth.
- Fixed diagnostics on unreadable source paths and stale reuse after a native library changes.
- Extended the bounded interpreter to track moves, heap identities, checked projections, aggregate cleanup, destructors and text conversions. Added differential tests for every standalone example and tests with deliberately corrupted MIR.
