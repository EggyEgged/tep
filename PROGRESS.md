# tep implementation status

**2026-12-23 UTC · 0.3.0-dev.1 · edition 1 · x86-64 Linux**

This is a development checkpoint through milestone 0.3-G (application
validation and measurements). Parts of A–F and the full release review
remain open. The language, bundled interfaces and private ABI can change.
There is no stable release or independent memory safety certification.

Read [the implementation notes](IMPLEMENTATION.md), [the changelog](CHANGELOG.md)
and [validation guide](docs/project/validation.md). The handbook also includes
longer-term designs. Use the module guides below for the running subset.
The previous checkpoint is commit 63ea455. Its conformance logs and historical
measurements describe the earlier implementation.

## Last verified build

Rust 1.100.1, Clang/LLVM 23.1.7, GCC 16.2.1 and GNU binutils 2.47 on x86-64
Linux. Build with `cargo build --release --locked`. The resulting compiler
is `target/release/tep`. The [build sequence](IMPLEMENTATION.md#reproducing-this-checkpoint)
and [application guide](examples/apps/README.md) contain commands.

| Check | 0.1.0-dev baseline | 0.3.0-dev.1 |
| --- | ---: | ---: |
| Cargo workspace tests, debug | 80 | 93 |
| Cargo workspace tests, release | 80 | 93 |
| Standalone examples agreeing in VM and both native profiles | 31 | 41 |
| scripts/sanitize.sh checks | 36 | 52 |
| Frozen scores package tests | 4 | 4 |
| Freestanding dev and release | pass | pass |
| C calls, static and shared linking | pass | pass |

The baseline was rerun before changes. Formatting, locked Clippy with
warnings denied, debug and release builds passed. The new application
workspace has eight members and 11 inline tests. They build and test with
frozen locks. The separate application script ran all eight in native release
and as instrumented binaries. It checks CLI results, persistent files,
malformed data, loopback HTTP routes and the terminal simulation.
Package tests include TCP EOF and UDP loopback. The scores program still
prints `2 of 3 passed`. Both freestanding traces passed without CRT, libc,
unresolved symbols or a dynamic loader.

The 52 sanitizer checks cover 41 examples, five regular runtime fixtures,
one forced vector failure, four forced rehash failures and an isolated hosted
fixture. The suite verifies IR, instruments native code with AddressSanitizer,
enables leak checks and uses UBSan on C code. Application sanitizer runs
are separate from that count. Passing these tests covers only executed paths.

## Scope by subsystem

| Milestone | Working implementation and entry points |
| --- | --- |
| A · Ownership | Field-prefix liveness, nested lifetime-only records and enum payloads, shared nested dereferences, interpreter permission traversal and move generations. See [ownership](docs/reference/ownership.md), compiler/tep_compiler/src/borrowck, resolve/regions.rs and interpreter/loans.rs |
| B · Collections | HashMap and HashSet with chained buckets, AVL TreeMap and TreeSet with reusable slots, ring Deque, BinaryHeap and vector operations. See [collections](docs/systems/collections.md) and library/alloc |
| B · Abstractions | Private owned vector cursor, stored local lazy chains, paired shared sources, additional reductions and callbacks, reordered uniform impl heads, bound checks, package ownership rules. See [flow](docs/reference/flow.md), [traits](docs/reference/traits.md), check/iterate.rs, traits.rs and resolve.rs |
| C · Values | [UTF-8 views, ASCII transforms and parsing](docs/systems/text.md), [math, seeded SplitMix64, clocks and durations](docs/systems/numerics.md). See library/core, library/std and runtime/io.inc |
| D · Hosted | [Files, directories, paths, buffered readers and writers, seek, stdin, stdout, arguments, environment and child commands](docs/systems/hosted.md). Result-returning main propagates IoError. See check/host.rs, tep_llvm/src/emit/runtime.rs and runtime/{io,process}.inc |
| E · Data and networking | [Bounded JSON, construction and CSV](docs/systems/structured.md), [TCP, UDP and minimal HTTP](docs/systems/networking.md). See library/std/{json,csv,net,http}.tep and runtime/net.inc |
| F · Tools | [Virtual workspaces](docs/tools/packages.md#workspaces), graph-sensitive native receipts, package checks on unsaved editor buffers, configurable formatting width, optional documentation lint and searchable HTML. See tools/tep/src/{main,modules,package,doc}.rs and lsp |
| G · Programs | [calc, tasks, wordfreq, search, jsonfmt, csvstats, life and server](examples/apps/README.md). Reproduce with scripts/apps.py and scripts/differential.py |

### Architecture and correctness

The existing Rust frontend, typed MIR, checked interpreter and LLVM AOT path
remain in place. A consuming cursor retains the allocation base and marks
the next element consumed before the user's callback runs. Cleanup destroys
only the remaining suffix. Stored chains own the evaluated source and
callbacks in an inferred local aggregate. They reuse fused loop lowering.
Library source modules are embedded by the driver and registered as separate
diagnostic snapshots. The C host borrows spans and transfers owned output
only on success. Native std calls return errno through explicit Result
construction. A workspace has independent member locks and a shared output
directory. The LSP checks open files as overlays without changing locks.

Regression coverage includes intentionally damaged MIR, live sibling loans,
incorrect generic bounds, a trait shadowing a type parameter, consumer
early exit, failed rehash preflight, and 2,000 mixed operations checked against
Rust collections. Driver and package checks are in tools/tep/tests. Native
and ownership tests are in compiler/tep_llvm/tests and compiler/tep_compiler/tests.

## Measurements

On this machine a full build, consume, sum and destroy of 32,768 noncopyable
records measured **66.714 ms before and 0.346 ms after** the cursor change.
The median for stopping after the first item was 0.358 and 0.323 ms
respectively, including construction. Both paths made one wrapped allocator
call. See the [20-sample traversal experiment](benchmarks/owned/README.md)
for smaller sizes, MAD, assembly observations and measurement limitations.

The [library experiment](benchmarks/library/README.md) records ten workloads
and three CLI timings. Median insert-plus-lookup for 4,096 hash map entries
was 0.526 ms with 8,213 allocator calls. Reusing a reader buffer reduced
8,192-line allocation calls from 49,173 to 8,218 and median elapsed time
from 5.200 to 2.705 ms across separate runs. A new release object took
379.2 ms and a repeated artifact build took 72.3 ms. These are local
measurements. There is substantial timing dispersion and no parity claim.
Keep the earlier [count](benchmarks/count/README.md) and
[abstraction](benchmarks/abstractions/README.md) measurements intact.

## Known limitations and blockers

- The interpreter shares MIR and backward liveness with the checker. It
  materializes some views and cannot execute OS calls, foreign calls or raw
  pointers. It does not validate every malformed graph. Indexed projections,
  destructors and indirect access can extend loans conservatively. Nested
  exclusive loans, reference-bearing writes through indirection and recursive
  owners remain restricted. Panic aborts without unwinding.
- General specialization, arbitrary overlap proofs, generic trait declarations,
  owned trait objects, generic Drop, borrowed closure results and escaping
  adapter types are pending. Stored chains currently need inferred immutable
  locals and owned sources. Paired sequences have restricted element modes.
  Several requested lazy adapters and general borrowed iterator storage remain open.
- Collection iteration often allocates a vector of references. HashMap lacks
  entry and mutable iteration. Per-bucket allocations are expensive. Vec
  sorting is quadratic on reverse input. Some internal identifiers still
  appear in trait errors. Text case conversion and whitespace use ASCII rules.
- The host ABI targets Linux/glibc. Dates and time zones, OS randomness,
  general stream traits, recursive filesystem operations, child environment
  overrides and asynchronous process handles remain open. Whole-file reads
  and command captures can exhaust memory or disk. SIGPIPE behavior is
  inherited. Atomic task replacement has no locking or durability guarantee.
- JSON construction reparses encoded text. CSV is whole-table. HTTP only
  handles a minimal request line and fixed responses. There is no general
  body parser, HTTP client, TLS or UDP source address result. Keep the demo
  server on loopback. Some CLI usage errors still return success.
- Workspace locks are per member. Native caching still repeats the frontend.
  No package registry or feature resolver exists. Editor diagnostics cover
  open reachable files, with limited cross-file labels and navigation.
  Formatting width is a preference. The documentation generator lacks
  source links, cross-package references and marked example execution.

## Next implementation tasks

1. Extend compiler/tep_compiler/tests/oracle.rs with independent corrupted
   MIR fixtures for overlapping ancestor loans, partial initialization and
   repeated cursor steps. Separate dynamic permission expiry from the shared
   liveness pass before relaxing any exclusive reborrow rules.
2. In check/iterate.rs separate adapter identity from tuple representation,
   track borrowed source regions across stored stages and test skip_while,
   reverse and nested flattening with early drops. Establish object layout
   and destruction rules before adding Box[dyn Trait].
3. In library/alloc/collections.tep compare an arena or inline first bucket
   against the measured allocator counts. Add entry and lending iteration
   only with explicit invalidation tests. Add scalable comparison sorting,
   binary search, deduplication and draining to library/alloc/vec.tep.
4. Add bounded input and process capture, explicit close/flush error tests
   and stream traits in library/std and runtime. Improve CLI error statuses.
   Extend HTTP parsing with strict framing and limits before adding a client.
5. Extend the read-only graph in tools/tep/src/lsp to retain cross-file
   source locations and resolve references. Add workspace-wide formatting
   and marked documentation tests. Preserve the CLI lock and receipt tests.
6. Repeat both validation sequences on another host, add equivalent C and
   Rust controls for the new benchmarks and undertake a separate safety
   review before considering a stable release.

## Session history

The language started from a design handbook. The previous compiler milestone
implemented the scalar path, ownership, allocation, generic specialization,
borrowed dispatch, local packages, C interoperability and freestanding links.
See [CHANGELOG.md](CHANGELOG.md) for that history. This checkpoint builds
on those components and retains the earlier suites.
