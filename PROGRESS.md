# tep implementation status

**2026-12-26 UTC · 0.9.0-dev.6 · edition 1 · concurrency and networking**

This is a development checkpoint — **not** a stable release. The language,
bundled interfaces, and private ABI can still change, and no independent
memory safety certification is claimed.

Read [the implementation notes](IMPLEMENTATION.md), [the changelog](CHANGELOG.md),
and [validation guide](docs/project/validation.md). The handbook also includes
longer-term designs. Commit `eb84842` is the 0.3.0-dev.2 baseline,
`a9a693f` is the 0.3.0-dev.1 checkpoint and
`63ea455` is the original 0.1.0-dev baseline.

## 0.9 performance checkpoint

### 0.9.0-dev.6 · Concurrency, parallel execution and networking

[Results](docs/performance/DEV6.md) · [Offline dashboard](benchmarks/v09/reports/linux-x64-dev6/index.html) · [Applications](benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md) · [Regression ledger](benchmarks/v09/reports/linux-x64-dev6/REGRESSIONS.md) · [Reproduction](benchmarks/v09/dev6/README.md)

* The primary Linux x86-64 run compared ten implementations across the
  same 86 kernels, three sizes and two profiles. Against the frozen
  dev.5 working tree, 47 comparisons were faster, 469 were unresolved
  and none was demonstrably slower. Peak live heap fell in 78 and tied
  in 438. [Memory](docs/performance/MEMORY.md) includes retention after
  teardown and the extended application measurements.
* Against the best of GCC, Clang and Rust, 62 timings were faster, 311
  slower and 143 unresolved. Of the 62, 51 used equal or less live heap.
  Strictly lower live heap occurred in 24 rows overall. Zero rows won
  strictly on time, live heap and RSS together. The report separates
  primary wins from the subset confirmed on a fresh relink.
* [Async execution](docs/performance/ASYNC6.md) embeds eligible scalar
  futures and reduces task and cancellation storage.
  [Parallel execution](docs/performance/CONCURRENCY.md) specializes
  stateless callbacks and integer sorting and fixes a partition overrun.
  [Networking](docs/performance/NETWORKING.md) indexes readiness by
  generation, scans HTTP incrementally and combines short writes.
  Streamed line scanning and direct task serialization improved file
  search and the single-client SQLite service. Worker-pool retries,
  contention, retained socket memory and tail behavior remain open.
* All 46 [validation steps](benchmarks/v09/results/linux-x64-dev6/validation.json)
  succeeded, including 299 workspace tests in each profile, 15 applications,
  37 concurrency programs and object generation for 17 targets. Native
  testing and installation cover Linux x86-64. Windows x64 had a Wine
  smoke test. macOS arm64 was cross-linked only. QEMU, Wasm and archive
  checks provide separate evidence. See the [dev.7 and dev.8 plan](docs/performance/OPTIMIZATION_PLAN.md#090-dev7--binary-size-and-deployment).

### 0.9.0-dev.5 · Algorithms and standard library

[Results](docs/performance/DEV5.md) · [Implementation and rejected experiments](docs/performance/ALGORITHMS.md) · [Dashboard](benchmarks/v09/reports/linux-x64-dev5/index.html) · [Adverse results](benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md) · [Reproduction](benchmarks/v09/dev5/README.md)

The dev.4 reference includes the uncommitted source overlay, its existing
debug and release binaries and the previous distributions. The nine-way
study keeps all 516 kernel comparisons. Larger application inputs, cache
lifetime and sort distributions are separate experiments. Dev.5 won
92 time comparisons against dev.4, lost seven and left 417 unresolved.
It won 59 against the fastest C or Rust control. Two met the additional
heap and bounded RSS test. None met all three strict conditions.

- Added specialized integer sorting, borrowed hash queries, bulk heap
  insertion and faster proven vacant-slot construction.
- Bounded interpolation, shared UTF-8 validation and checked numeric
  conversion avoid repeated heap traffic or decoding.
- CSV callbacks, incremental records, tree-free JSON formatting, direct
  typed integer arrays and borrowed words serve the example packages.
  csvstats still buffers the input file. JSON formatting needs a full input.
- The [validation record](benchmarks/v09/results/linux-x64-dev5/validation.json)
  distinguishes native, cross-compiled and emulated tests. Windows and
  macOS native distribution testing remains open.

### 0.9.0-dev.4 · Runtime and memory

[Results](docs/performance/DEV4.md) · [Memory](docs/performance/MEMORY.md) · [Interactive dashboard](benchmarks/v09/reports/linux-x64-dev4/index.html) · [Regressions](benchmarks/v09/reports/linux-x64-dev4/REGRESSIONS.md) · [Reproduction](benchmarks/v09/dev4/README.md)

At that checkpoint the workspace reported `0.9.0-dev.4`. The dev.3 source, binaries,
runtime and libraries were preserved before editing at `2e1633d`.

- A direct cooperative yield uses the parent resume state. At 512 yields
  portable time fell from 195.03 to 13.56 µs and allocation requests
  from 517 to three. Tasks share storage with wakers and ordinary results.
- CSV, JSON, HTTP, replacement, number conversion, binary heaps and
  ordered maps changed. CSV and JSON builders can retain different spare
  capacity. Public layouts and ownership rules are unchanged.
- Across 516 Linux x86-64 comparisons, time improved in 78, regressed
  in 17 and remained unresolved in 421 against dev.3. Peak live requested
  bytes fell in 48. Dev.4 beat all C and Rust controls on time in 33,
  on live heap in 12 and on time, live heap and RSS together in zero.
- Both workspace profiles passed 293 tests each. All 17 targets passed
  object checks. Windows and macOS drivers were cross-built on Linux.
  Windows had additional Wine checks. Native validation on both remains open.
- A private edit took 38.14 ms against a 30 ms goal. Streaming applications,
  scheduler fairness and placement-sensitive collection code remain on
  the [roadmap](docs/performance/OPTIMIZATION_PLAN.md).

### 0.9.0-dev.3 · Native execution

At this checkpoint the starting dev.2 working tree
and driver were preserved before editing. The Rust compiler, LLVM
backend, ownership model, edition and library layers remain in place.

[Native study](docs/performance/DEV3.md) · [Runtime dashboard](benchmarks/v09/reports/linux-x64-dev3/index.html) · [Reproduction](benchmarks/v09/dev3/README.md) · [Roadmap](docs/performance/OPTIMIZATION_PLAN.md)

- The compiler emits a guarded version of eligible range loops. It can
  check a widened integer reduction against the entire prefix budget and
  let LLVM vectorize the proven path.
- Direct vector construction and removal reduce runtime calls. Local
  headers can stay in registers and growth keeps the allocator contract.
- CPU tuning, LTO and PGO are explicit [release options](docs/performance/MODES.md).
  Linux development links can avoid repeated Clang driver startup.
- On the measured x86-64 host, 211 of 516 comparisons improved against
  dev.2, 22 regressed and 283 were unresolved. The fastest GCC, Clang
  or Rust control lost 31, led 385 and had 100 unresolved comparisons.
  The first unchanged build slowed by 108 µs. The fresh file build met
  40 ms while a private edit took 36.53 ms against a 30 ms budget.
- [Validation](docs/performance/DEV3.md#validation) passed 289 workspace
  tests in each profile, 17 target object checks and the four emulated
  Linux guests. Windows and macOS compilers were cross-built on Linux.
- The next work includes allocation per yield, address-sensitive branches,
  scalar parsing and the remaining private-edit build budget. Physical
  cross-target performance and native installation on macOS and Windows
  still need independent measurements.

### Previous compiler checkpoint

The dev.2 implementation started at dev.1
`dc2dc0ab5a8f0ffa6a28225b235168853105e698`. The original 0.8 and dev.1
measurements remain available. Edition 1, the Rust compiler, the native
LLVM backend, core/alloc/std and the 17 target descriptions are retained.

[Compiler study](docs/performance/DEV2.md) · [Dashboard](benchmarks/v09/reports/linux-x64-dev2/index.html) · [Reproduction](benchmarks/v09/dev2/README.md) · [Implementation](IMPLEMENTATION.md#090-dev2-compiler-work)

- A 1,024-record semantic check took 6.18 ms and ownership verification
  took 0.58 ms on the reference machine. Dev.1 spent much of its time
  rechecking 246 prelude bodies, independent of the user input.
- A small editor edit took 2.02 ms to diagnose. Simple REPL expressions
  took 0.90 ms. An unchanged hello project took 2.79 ms. A private
  project edit still took 48.01 ms. The Clang object and link steps alone
  exceeded the edit budget.
- The driver performs conservative trivia and receipt validation. The
  live checker reuses successful body checks under an unchanged declaration
  set. A changed signature or moved declaration can cause broad invalidation.
- The 1,024-query trait workload recovered. The unification microbenchmark
  remains about 4% slower in the 40-round repeat. The dashboard includes
  slower and inconclusive results.
- [Validation](docs/performance/DEV2.md#validation) passed 274 workspace
  tests in each profile, 107 differential edits, 15 application packages
  in three configurations and the 17-target IR and object matrix.
  The Windows and macOS compilers were cross-built on Linux. Native
  installation and execution on those two hosts remain unverified.

### Next compiler work

1. Profile the serial token, AST and destruction costs on the 32,768-update
   fixture. A compact token design needs full raw spellings, macro origins,
   UTF-8 spans and exact diagnostic parity. Eight workers reached 1.54×
   overall on that single source file.
2. Replace the one-world header comparison incrementally. Start with
   explicit edges for names, layouts, traits, substitutions, constants and
   macro origins. Test a private edit which shifts every later byte offset
   against clean MIR and DWARF before reusing any additional results.
3. Prototype separate native objects with stable symbol identities and
   receipts. Compare release runtime, output size, debug ranges and build
   time against the existing whole-module optimizer. Keep the current
   path when ABI, toolchain or transitive inputs cannot be proven equal.
4. Evaluate cancellation between LSP phases and transactional interpreter
   checkpoints for REPL history. Measure resource finalization, trap
   rollback and memory retention before adding a persistent service.
5. Carry the regression and verification protocols into dev.3 generated
   code work. Native Windows, macOS and ARM timings still require those
   hosts. Keep earlier portability and ecosystem limitations in scope.

### Historical dev.1 baseline

Work started from `783eb311e9629bcf88ccd798e3b5080610a0f8c3`
(0.8.0-dev.1). The reference tree, debug and release binaries, original
trials and earlier distribution bundles were preserved. That workspace
reported `0.9.0-dev.1`.

- [Reproduce the performance suite](benchmarks/v09/README.md) or inspect
  the [results](docs/performance/RESULTS.md), [individual comparisons](benchmarks/v09/reports/linux-x64-dev1/REPORT.md)
  and [local dashboard](benchmarks/v09/reports/linux-x64-dev1/index.html).
- Ownership checking limits searches by local and reuses unchanged block
  exits. Generated push and string append paths avoid a runtime call when
  spare capacity suffices. Hash insert reuses a vacant slot. Text search
  filters impossible candidates. Decimal parsing avoids a temporary heap
  allocation for short inputs.
- The baseline passed 253 debug and 253 release workspace tests. The
  candidate passed 258 in each, 63 differential examples, 83 sanitizer
  checks and 32 concurrency programs, plus 2,580 instrumented benchmark
  checks. The 17-target object matrix, browser and WASI, four emulated
  Linux targets, kernel, boards, application packages and developer tools
  were exercised. See [validation details](docs/performance/RESULTS.md).
- Repeated comparisons exposed real slowdowns on some small sorting,
  heap and outcome workloads. A relink experiment reproduced variation
  with object placement. All measurements, including unsuccessful
  optimization attempts, remain available.
- The numbers apply to this Linux x86-64 machine. Keep native macOS,
  Windows, ARM performance and the outstanding 0.8 portability and
  ecosystem limitations open. Next, measure fixed prelude and cache
  costs as described in the [dev.2–dev.8 roadmap](docs/performance/OPTIMIZATION_PLAN.md).

## 0.8 checkpoint

Work started from `bf495f4` (0.7.0-dev.1). The compiler reports
`0.8.0-dev.1` and retains edition 1, the Rust frontend and checker, native
LLVM generation, the ownership model, core/alloc/std boundaries and all
17 target descriptions. The additional workspace member compiles the
frontend and interpreter for the browser. The following sections describe
this checkout. Older checkpoints below record the behavior at those dates.

[Install](docs/tools/install.md) · [Learn tep](docs/guide/book.md) ·
[VS Code](docs/tools/editor.md) · [Registry](docs/tools/packages.md) ·
[Debug](docs/tools/debugger.md) · [Test and deliver](docs/tools/ecosystem.md) ·
[Rebuild the distributions](distribution/README.md)

### Try the local build

Use the verified Linux host with Clang and LLVM 23 including opt, a C
toolchain and Python-enabled GDB for debugging. From a trusted checkout
these commands use isolated directories and affect only the current shell.

```sh
cargo build --locked --release -p tep
export TEP_HOME="$PWD/target/my-tep" XDG_CACHE_HOME="$PWD/target/my-cache"
target/release/tep toolchain install 0.8.0-dev.1
export PATH="$TEP_HOME/bin:$PATH"
tep doctor
tep new thermometer --template cli
(cd thermometer && tep test && tep run -- Ada)
tep repl
```

Use `:quit` to leave the REPL. Run `python3 scripts/ecosystem.py` for a
complete disposable workflow or add `--keep target/weather-demo` with a
fresh directory to retain the installation, registry and applications.
The [weather station](examples/ecosystem/README.md) exercises transitive
dependencies, an unsaved diagnostic, live rebuilds, a debugger stop, HTTP
documentation preview, a release executable, an AArch64 object, source
delivery and a frozen run after removing access to both cache and registry.

### What works and where the boundaries are

| Area | Implemented | Current limits |
| --- | --- | --- |
| Packages | SemVer backtracking, features, optional and dev edges, aliases, paths, Git, multiple registries, deterministic locks, integrity checks, fetch, offline and frozen builds, vendor, package and unpack | 64 graph levels and 4,096 search attempts. Tested local Git. HTTPS transport remains unverified. Portable archives omit native assets, board files, lockfiles and path or Git dependencies |
| Local registry | Immutable archives, versions, search, package info, README pages, OS-generated tokens, ownership, download counts, publish dry run, publish and withdrawal | Trusted filesystem writers. Read-only loopback web view. No remote service, package signatures, recovery or token rotation |
| Installation | Versioned binaries, prefix launcher, project pins, default and rollback, local update checks, receipt verification, components and uninstall | Channels refer to trusted local files. Stable requires a non-prerelease compiler. No external channel index. Target registration probes local capabilities and does not install SDKs |
| Editor | VSIX, TextMate and semantic tokens, completions and signatures, hover, references, navigation, implementations, formatting, folding, hints, fixes, imports, rename, selection, refactorings, run, tests, project creation, debugging | Affected targets recheck synchronously. No large-workspace latency claim. Rename excludes ambiguous references and generated code. Extraction and inlining accept narrow expression forms |
| Debugger | Host DWARF in both profiles, GDB CLI and DAP, breakpoints, stepping, locals, arguments, threads, watches, panic traces and layout printers | C expression syntax, optimized-out variables and limited suspended async state. Linux x86-64 is the verified debugger host |
| Interactive work | Multiline REPL with declarations, imports, history, completions, type inspection and file loading. Browser editor with format, diagnostics, examples, local snippets and themes | REPL rechecks and replays one synthetic program, including cleanup. Single-file interpreter limits apply to both. Browser code runs in a worker with Wasm memory, fuel, I/O and time limits and no OS access |
| Tests and benchmarks | Module, integration and doc tests, filtering, fixtures, cases, seeded properties, isolated panic and failure expectations, snapshots, parallel processes, timeout, watch, JSON, coverage and benchmark history | Fixed integer generators without shrinking. Timeouts apply to direct children. Coverage counts native function entries. Benchmarks include process startup |
| Documentation and templates | Local Markdown API pages, versions, source and dependency links, search, themes, copyable examples and doctests. A ten-chapter book and eleven templates | Examples run through the test harness. Search filters the current page. Device template tests check logic on the host. Boot verification uses the board and kernel regression projects |
| Build system | Loaded-source fingerprints, module parse reuse, parallel workspace builds, profiles, timings, target settings, remapped source paths and receipted cleanup | A changed target still lowers and links as a unit. Reproducibility depends on toolchain and external inputs. Development symbols now require LLVM opt |
| Language | Public macro imports and definition traces, const impls and Drop, repeated lengths, method bound checks, shared indirect results, range formatting and [a combined example](examples/readings.tep) | No arbitrary const arithmetic, fully general trait solving, borrowed captures, nested or mutable closure results, procedural macros or macro re-exports |
| Library | Format-independent encode events, incremental JSON output, byte deque and arena/pool storage selection, cancellation that drops the losing future | No incremental JSON decoder or universal allocator parameter. Cancellation is cooperative and cannot undo external effects |

### Distribution evidence

The three local ZIP profiles live in `target/dist` with matching
`.zip.sha256` sidecars. Each includes the compiler, installer, handbook,
example sources, playground and VSIX. Use the checksum from a trusted build.
The checksums are unsigned. The local handoff also includes a source snapshot and a standalone station ZIP. In an empty cache without a registry, the extracted station passed three frozen tests and printed `20 C / 68 F`. The VS Code package is also available as
[editors/vscode/tep.vsix](editors/vscode/tep.vsix). No external release,
registry, marketplace listing or global installation was created.

| Bundle | Evidence |
| --- | --- |
| `tep-0.8.0-dev.1-linux-x64.zip` | Native ELF. Extracted and installed into a temporary prefix with a space in its name. Verified receipts, components, doctor, a fresh project, tests, release build, frozen run and uninstall |
| `tep-0.8.0-dev.1-windows-x64.zip` | Linux cross-build, GNU PE32+ x64. Inspected imports. Wine ran version, check, interpretation, versioned install, launcher, verification and uninstall. No native Windows, PowerShell installer, debugger or native code-generation validation |
| `tep-0.8.0-dev.1-macos-arm64.zip` | Linux cross-build, Mach-O arm64. Zig provided system stubs. Rust warned that xcrun and the Apple SDK were unavailable. No macOS execution, signing or notarization |

### Validation record

The host used Rust 1.100.1, Clang 23.1.7 and GDB 18.1. The
[validation guide](docs/project/validation.md) lists reproduction commands.
Results cover the development cycle. Platform and concurrency matrices
ran before the final formatter, component receipt and documentation edits.

| Check | Observed evidence |
| --- | --- |
| Workspace | 253 passed, zero failed and zero ignored in each of debug and release. Includes compiler acceptance, rejection snapshots, ownership, C ABI, existing projects, seven registry tests, editor protocol, debugger, macro import, REPL, testing, benchmark, docs, toolchain and library tests |
| Static checks | Rust formatting and Clippy with warnings denied passed |
| Differential | 63 examples matched interpreter and native dev and release status, stdout and stderr |
| Memory instrumentation | 80 checks passed with LLVM verification, ASan, UBSan and leak detection, including stream and storage fixtures |
| Concurrency | 32 programs passed dev, release, LLVM verification, ASan/UBSan and TSan. Three link checks passed |
| Applications | 15 packages and 41 tests per mode in dev, release and sanitizer runs. Each included 64 HTTP checks, concurrent CRUD, rollback, persistence, bad inputs and logs |
| Platform | Verified IR and C and palette object exports on all 17 targets. Linux x86-64 plus AArch64, ARMv7 hard float, i686 and RV64 under QEMU passed hosted, concurrency, metaprogramming and shared C library callback and layout checks |
| WebAssembly | Browser ABI, JS imports, traps, UTF-8, memory, 256 grayscale inputs and 4,096 SIMD combinations under Node. WASI ownership, files, calculator and JSON passed |
| Freestanding | Both core link profiles, six x86-64 PC boots and fourteen Cortex-M, AArch64 and RV64 board cases passed |
| VS Code | Three Node tests and VSIX packaging passed. Isolated VS Code 1.151.1 loaded the packaged extension, navigated to a definition, formatted, reported an unsaved type error and stopped at a GDB breakpoint with stack and argument inspection |
| Browser and guides | Node verified the Wasm compiler, diagnostics, formatting and fuel. Chromium ran all three examples, saved and restored a snippet, formatted code and checked narrow layout and diagnostics. Registry and API search, theme and source navigation passed. Nine book programs and all eleven project templates passed their checks |
| Delivery | Temporary and retained workflows passed. Both watch commands detected a broken source file and recovered. Two different checkout paths produced identical native executables in the reproducibility test |

Earlier runs exposed an invalid standalone test setup for a two-file macro
example. The new regression reads both code blocks directly into a project,
formats, checks, expands and executes them. Concurrent build and test runs
also saw a cache miss while replacing the compiler, a refused HTTP connection
and an executable-busy error. The original assertions and timeouts remain.
The playground initially timed out during loading. Compiler loading now
precedes the worker timer and the static server handles simultaneous requests.
A browser test initially compared every asset URL with the complete index
URL. It now checks the origin and HTTP status. Retaining the demo exposed
a cache restoration path error that was fixed before repeating the exercise.

### Continuation into 0.9

The checkpoint supports baseline collection on Linux. Treat performance
claims, complete source compatibility and stable releases as separate gates.

1. Establish repeatable workloads for clean and incremental builds, LSP
   edit latency, package resolution, REPL replay and native execution.
   Capture host configuration, distributions, startup costs and memory.
2. Reduce rechecking with a dependency-aware query cache and cancellable
   editor work. Measure scaling on large mixed-source workspaces and add
   rename coverage for parameters, fields, aliases and interpolation.
3. Run native Apple and Windows installation, SDK, link, update, uninstall,
   editor and debugger tests. Investigate the observed busy-executable and
   connection timing failures under deliberate process contention.
4. Extend region inference and coherence with negative tests before
   broadening borrowed captures, exclusive results or const expressions.
   Add streaming decode, additional caller-selected storage and cancellation
   tests across hosted I/O. Audit archive, installer and debugger trust
   boundaries before any wider distribution.

## Historical 0.7.0-dev.1 checkpoint

Starting revision `e961abb` supplied the 0.6 compiler. The workspace now
reports 0.7.0-dev.1. The native compiler host remains x86-64 Linux. All 17
target descriptions are retained. See the [implementation notes](IMPLEMENTATION.md),
[example index](examples/metaprogramming/README.md) and
[validation instructions](docs/project/validation.md).

### Delivered scope

| Area | Working subset | Current boundary |
| --- | --- | --- |
| [Constants](docs/reference/constants.md) | Checked functions, local mutation, branches, loops, fixed collections, text, diagnostics, target queries, length inference, inherent constants | No host services, arbitrary length arithmetic, const impl parameters or type parameters on constant functions |
| [Reflection](docs/reference/reflection.md) | Visible fields, payloads, arguments, traits, signatures, attributes and target layout | Descriptive results for named declarations and concrete instances. No runtime registry or reflective writes |
| [Macros](docs/reference/macros.md) | File-local expressions and suites, literal rules, typed syntax fragments, final repetition, fresh names, call spans, bounded expansion and inspection | No imported templates, procedural host code or nested repetition syntax. Body checking occurs at use |
| [Derivation](docs/reference/derive.md) | Copy, Clone, Debug, Display, Eq, Ord, Hash, Default, Serialize and Deserialize for supported records and enums | Conservative bounds on all type parameters. No unions, opaque types, lifetimes or const parameters |
| [Functions](docs/reference/flow.md) | Direct labels, closed defaults, owned typed rest vectors, multiline closures, contextual function specialization and shared borrowed closure results | Restricted to one input for borrowed closures. No generic borrowed function pointers. No named indirect calls |
| [Collections](docs/reference/comprehensions.md) | Nested filtered comprehensions, vector, set and map construction, spread, repetition, inclusive and stepped loops | Import HashMap and HashSet by name. Direct text keys allocate an owned string. Growth needs alloc. Runtime repetition caps at 65,536 |
| [Patterns](docs/reference/data.md) | Interval coverage, nested sequence shapes, anonymous rest, whole bindings, guards, conditional patterns and tuple assignment | Up to 32 explicit sequence elements. Borrow noncopyable elements. Tuple destinations must be distinct mutable locals |
| [Strings](docs/systems/text.md) | Raw and multiline literals, expression fields, scalar width, alignment, integer bases, precision, scalar conversion | No dynamic widths or custom fills. Browser Wasm excludes float formatting |
| [Operators and generics](docs/reference/traits.md) | Explicit operator traits, primitive extensions, conditional implementations, associated defaults, static trait parameters and generic methods | One trait argument tuple per receiver. No constrained generic trait methods or new dynamic dispatch forms |
| [Ownership](docs/reference/ownership.md) | Generic Drop, conditional Copy, recursive monomorphic owners through Box and Vec, structural alias bounds | No borrowed recursive owners, conditional destructors or generic lifetime destructors. Recursive cleanup uses stack |
| [Conveniences](docs/reference/errors.md) | Record shorthand, defaults and base updates, optional fields and methods, lazy fallback, contextual enum variants and propagation, value branches | Error conversion stays explicit. Updates exclude overlapping storage and custom destructors |
| [JSON](docs/systems/structured.md) | Handwritten or derived codecs, nested records, tagged enums, Vec, Option, renames, ignored fields, missing defaults and error paths | Owned JSON subtrees, schema positions relative to the subtree. Streaming, arbitrary maps and a format-independent visitor protocol remain open |
| [Tools](docs/tools/cli.md) | Parsing, checking, interpretation, LLVM, formatting, expansion inspection, completion, highlighting, package loading, lint and API generation | Editor navigation and rename through macro expansions and exact interpolation subspans remain partial |

### Compatibility and design choices

Edition 1, primitive arithmetic, exact-error propagation, the C variadic
ABI and existing runtime profiles remain in place. The original standalone
examples are unchanged. `macro` is contextual. New prelude trait names
can conflict with local declarations or methods. A local Default declaration
retains precedence for existing programs. Imports of the original collection
traits remain supported. Parameter names become part of the source interface
for callers that use labels. Use `value.?field` for Option mapping because
`value?.field` already propagates and selects a field. Parenthesize two
successive propagations before another operation. The compiler never inserts
a deep clone to implement an operator or update.

### Verification on 2026-12-25

The host used Rust 1.100.1 and Clang 23.1.7. These are local development
results. Cross-target compilation and guest execution provide different
levels of evidence.

| Check | Observed result |
| --- | --- |
| Rust workspace | 220 passed, zero failed and zero ignored in each of debug and release |
| Formatting and static checks | Rust formatting, Clippy with warnings denied, all new example format checks and hosted example lint with warnings denied passed |
| Differential execution | 62 programs matched across the interpreter and native dev and release, including all 51 original examples |
| Instrumented execution | 77 checks passed with LLVM verification, ASan, UBSan and leak detection, including forced allocation failures |
| Concurrency | 31 programs passed both profiles, LLVM verification, ASan, UBSan and TSan. Three link checks passed |
| Applications | 15 packages in each of debug, release and sanitizer runs. Each passed 41 inline tests, 64 HTTP checks, concurrent CRUD, rollback, restart persistence, error and logging checks |
| Packages and macros | Frozen scores passed four tests, ran and generated documentation. The macro utility passed three tests before and after expansion |
| Target matrix | Verified IR and object exports for both the C byte counter and the generated constant palette on all 17 triples. Checked object architecture for the byte counter |
| Linux runtime and C ABI | x86-64 native plus AArch64, ARMv7 hard float, i686 and RV64 under QEMU passed hosted, concurrency, function callback and shared library layout probes. All five ran tree, matrix, buffer, evaluator and JSON with interpreter-matching output |
| WebAssembly | Browser ABI, imports, UTF-8, memory and traps, 256 grayscale inputs, 4,096 SIMD combinations and WASI ownership, file, calculator and JSON checks passed under Node |
| Freestanding and QEMU | Both core link profiles, six PC boots and 14 Cortex-M, AArch64 and RISC-V board cases passed |

Earlier runs encountered a loopback connection refusal during concurrent
compilation and a transient Linux executable-busy error on a native test
fixture. Both passed on full reruns without changes to their timeouts or
assertions. The first-program test now also verifies the seventh tutorial
example. The i686 runner used the guest library search path explicitly.
Windows and Darwin received object checks in this run. The previous
checkpoint's additional platform evidence is recorded separately below.

### Follow-up work

1. Carry expansion origins through generated AST nodes and LSP references.
   Add definition-site navigation and tests for nested, cross-file macros
   before proposing imports. Validate unused templates with fragment holes.
2. Extend the region solver to track multiple inputs and captured borrowed
   outputs. Model recursive borrow paths and test invalidation across drop,
   async suspension and threads before admitting borrowed recursive owners.
3. Unify length constraints on impls with associated projections. Check
   coherence of constrained trait methods and generic recursive layouts.
   Add field-sensitive derive bounds and trait-bound aliases.
4. Add named rest views with explicit borrowing, more compact array
   repetition lowering and larger coverage stress tests. Keep the guards
   against combinatorial growth.
5. Separate the data model from the JSON backend. Add streaming visitors,
   map codecs, offsets into the original input and bounded peak allocation.
   Continue target runtime validation before widening formatter support.
   Competitive benchmarking remains deferred to 0.9.

## Verified 0.6.0-dev.1 checkpoint

The starting point was `443096e` (0.5.0-dev.1). The driver reports edition 1
and host `x86_64-pc-linux-gnu`. That is the only native host verified here.
The [17-target matrix](docs/project/platforms.md) records the exact product,
runtime, C evidence, runner and limitations for each target. For setup, see
[cross-compilation](docs/tools/cross-compilation.md) and the
[validation commands](docs/project/validation.md).

| Check | Observed result |
| --- | --- |
| Locked workspace | 181 passed in debug and 181 in release, zero ignored, including seven native FFI tests |
| Formatting and lint | Rust formatting, Clippy with warnings denied and formatting of new tep sources passed |
| Native examples | 51 differential matches and 65 sanitizer checks passed |
| Concurrency | 31 programs passed in both profiles with IR checks, ASan, UBSan and TSan. Three link checks passed |
| Applications on x86-64 Linux | All 15 packages passed debug, release and sanitized runs. Each suite ran 41 inline tests and the task API integration checks |
| Frozen scores | Four tests passed, program ran and documentation built |
| Target probes | Verified LLVM IR, object architecture and exported symbol for all 17 triples. Clang accepted C layout assertions for each target |
| Linux under QEMU user mode | AArch64, i686, ARMv7 hard float and RV64 passed portable, concurrent and C caller probes. AArch64 also passed all 15 release applications, including the 41 inline tests, 64 HTTP checks, concurrent CRUD, rollback, restart, failure and log checks |
| Windows and Darwin | Wine ran x64 GNU examples and a C DLL caller. ARM64 GNU Windows and both Darwin architectures linked only. Both MSVC targets linked core DLLs only |
| WebAssembly | Node passed imports, exports, buffer and trap tests, WASI Preview 1 commands and C probes. Headless Helium rendered the Julia set and received the calculator callback |
| Saturating byte vector | QEMU executed NEON and RVV variants. Node checked 4,096 Wasm SIMD results |
| Freestanding | Core archives passed both profiles. QEMU booted six PC images and 14 ARM and RISC-V board cases including panic and optional heap paths |

The cross checks used locally staged Zig 0.15.2, guest glibc 2.41, QEMU
user mode 10.0.13, Wine 11.23 and Node 26.15.1. The AArch64 application
driver targeted glibc 2.41 to match the guest SQLite library. Board boots
used QEMU system emulation. All hardware checks were isolated from physical
devices. The manual CI workflow was added and its checks exercised locally.
No remote workflow was dispatched or performance comparison made.

### Next engineering work

1. Run native Windows x64 and ARM64 C clients against MinGW and an installed
   MSVC CRT. Add a hosted MSVC adapter, asynchronous Winsock operations,
   verified TLS, child environment and stdin support, and link operations.
2. Build against an Apple SDK on both architectures. Exercise kqueue
   cancellation, signals, OpenSSL trust roots, loader behavior and C
   callbacks on macOS. The current Darwin links use Zig's stubs.
3. Extend the browser runtime's conversion and arithmetic helpers and
   diagnose remaining unavailable imports before link. Design Preview 2
   component bindings separately. Keep explicit directory grants in WASI tests.
4. Test additional atomic widths, assembly constraints and C aggregate
   classification with independent C callers. All current targets are
   little-endian. Add a big-endian test platform before generalizing storage.
5. Extend exception-frame tests and register preservation before enabling
   floating-point contexts or additional CPUs. The board demos cover
   specific traps and devices. Continue the earlier ownership, allocator
   and cancellation audits below.

## Historical 0.5.0-dev.1 checkpoint

The starting point was `709d791` (0.4.0-dev.1). Rust 1.100.1, Clang/LLVM
23.1.7 and GCC 16.2.1 built and exercised this tree on x86-64 Linux.
The freestanding tests used QEMU 11.2.0 TCG, GRUB 2.16 i386-pc tools and
LLD. See [validation](docs/project/validation.md) for commands. The driver
reports `tep 0.5.0-dev.1`, edition 1 and host `x86_64-pc-linux-gnu`.

| Check | Observed result |
| --- | --- |
| Locked workspace builds and tests | 163 passed in debug, 163 in release, zero ignored in both |
| Formatting and lint | Rust formatting, Clippy for all targets with warnings denied, and formatting of new tep files passed |
| Standalone differential examples | 51 matched across interpreter and both native profiles |
| `scripts/sanitize.sh` | 65 passed with LLVM verification, ASan, UBSan and leak detection |
| Concurrency | 31 programs passed dev, release, LLVM verification, ASan/UBSan and TSan. Three link checks passed |
| Application packages | All 15 passed debug, release and sanitized runs, with 41 inline tests per suite. Each task API run passed 64 HTTP checks plus concurrent CRUD, rollback, persistence, configuration, database and log checks |
| Frozen scores | Four tests passed, program and documentation generation succeeded |
| C interoperability | Seven FFI tests passed, including GCC layout probes, static and shared drivers, callbacks, opaque handles and variadic promotions |
| Linux core archive | Dev and release traces passed, 2,448 and 94 bytes of text |
| GRUB/QEMU | Kernel, embedded trace and CPU probe booted in dev and release. LLVM verification, no unresolved symbols, no dynamic loader and heap symbol checks passed |

The suites overlap. The application tests run separately from instrumented
executables. The 51 top-level programs exclude the new nested
[systems examples](examples/systems/README.md). No comparative benchmarks
were run for this checkpoint.

### What changed

* [Borrow checking](docs/reference/ownership.md) handles direct scoped
  helpers and guarded nested reborrows. Exclusive static inputs retain loan
  identity. [Async completion](docs/systems/async.md) follows frame cleanup.
  Shutdown stops dispatching queued blocking jobs.
* [Layouts](docs/systems/layout.md) cover numeric unions and packed fields,
  aligned records, single-word bitfields and unsigned enum discriminants.
  [Constant evaluation](docs/reference/constants.md) supports functions,
  control flow, assertions, arrays, records, layout queries, parameterized
  array aliases and target or user flags.
* [Hardware and SIMD](docs/systems/hardware.md) include typed assembly
  inputs and outputs, fixed registers, clobbers, fences, CPUID queries,
  vector operations, scalar lowering and checked MMIO indices.
  [Storage](docs/systems/allocators.md) includes aligned raw allocation,
  allocator selection, fallible byte storage, bump allocation, a slot pool,
  byte order, byte transfer and unaligned integer access.
* [C interoperability](docs/systems/c-interop.md) now covers opaque pointers,
  variadic imports and narrow and void callback adaptation. The
  [board driver](docs/systems/embedded.md) uses explicit startup, linker
  script, entry, sections, interrupt wrappers and panic configuration.

### Guest observations

The last [headless run](scripts/kernel.py) read the boot banner and color
attributes from VGA memory and exercised the serial shell using emulated
PS/2 keystrokes. PIT ticks advanced from 3 to 313 in dev and 3 to 314 in
release. Counts vary by run. Four distinct page-aligned allocations filled
the pool, the fifth reported exhaustion, and releasing one allowed the same
page to be reused. The panic command reached the configured handler.
The debouncer reported edges at samples 5 and 8. The QEMU CPU reported
signature 397233 and feature words 2147491841 and 126614525 in both profiles.
All images used temporary files and disposable snapshots. Testing did not
modify the host bootloader, disks, firmware or system configuration.

### Open limits and continuation tasks at 0.5

1. Extend `borrowck` from direct reference slots to deeper projections and
   nested returned handles. Add join and cancellation stress tests with
   fault injection. Running blocking jobs and CPU-bound polls can still
   delay shutdown. Joining a cancelled task still panics.
2. Audit `runtime/alloc.inc` and allocator callbacks under concurrent swaps.
   The registry checks numeric ranges and original bases. It cannot prove
   initialization, permissions or identity after native address reuse.
   Extend `interpreter/raw.rs` beyond explicit integer blocks to
   reference-derived pointers. No general native memory safety claim follows.
3. Add typed allocator-aware collections with drop tracking before applying
   custom allocator selection to existing Vec, String and Box. Today the
   selection affects explicit blocks and std.memory. Arena offsets and pool
   indices can be reused and must be discarded on reset or release.
4. Add independent ABI classification tests before supporting by-value
   aggregates, mixed or multiword bitfields, aligned records above 16 bytes
   or packed and union fields beyond numeric scalars of at most 64 bits.
   C varargs currently cover imports. Review register alias and instruction
   constraints beyond the assembler checks.
5. Extend constant parameters beyond `usize` type aliases to functions and
   nominal types. Add width inference for locals whose constraints appear
   later. Recursive constant calls, heap storage and raw effects are rejected.
6. Expand target descriptions beyond the one x86-64 ABI, add error-code
   exception frames and test extended register preservation before enabling
   more CPU features in the guest. The example uses one CPU, a 2 MiB identity
   map and ring-zero IRQ0. ARM64, RISC-V, SMP and real hardware remain untested.
   Vector types currently share fixed-array storage. Runtime multiversioning
   and optimization measurements remain future work.

## Historical 0.4.0-dev.1 verification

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

## Historical 0.4 limitations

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

## Historical 0.4 follow-up list

1. Exercise more controlled interleavings and inject failures during scoped
   spawn, cancellation, wakeup, disconnection and runtime shutdown.
2. Extend loan tests for nested helpers, reborrows and future conversion.
   Review C reference counts, memory orderings and destruction independently.
3. Test additional TLS server and client combinations, slow peers and
   shutdown under load. Repeat validation on a second machine before
   extending platform claims.
4. Defer comparative benchmarks and collection tuning to the optimization
   milestone.
