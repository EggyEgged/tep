# Conformance and performance plan

[Handbook](../../README.md) · [Compiler](compiler.md) · [Release gates](roadmap.md)

The first [byte-counting experiment](../../benchmarks/count/README.md) covers one Linux host. The [implementation tracker](../../PROGRESS.md) lists current conformance tests. This chapter defines the evidence required before making claims about correctness, ease of use, safety, native performance or replacement readiness.

## Reproducing the 0.9 performance checkpoint

For dev.6 run the [ten-way protocol](../../benchmarks/v09/dev6/README.md).
The [record](../../benchmarks/v09/results/linux-x64-dev6/validation.json)
separates native, emulated and cross-link results. Check the join and
ring interleaving models, randomized cancellation, disconnect and timeout
stress, allocation failure and repeated cleanup. Check message order and
exact bytes at every HTTP framing boundary. Preserve dropped offers when
testing overload. The historical matrix, replay, applications and latency
budgets have independent denominators.

For dev.5 run the [nine-way protocol](../../benchmarks/v09/dev5/README.md)
against the uncommitted dev.4 snapshot. The [validation record](../../benchmarks/v09/results/linux-x64-dev5/validation.json)
summarizes both workspaces, target coverage and independent checks.
Verify owner escape, capacity, malformed UTF-8 across vector boundaries,
ordering and destruction, typed limits, escaped CSV fields at every
chunk boundary, JSON errors and callback order. Include both scalar
and SSE2 validators under sanitizers. Retain the separate heap, RSS,
relink and held-out timing passes when interpreting [results](../performance/DEV5.md).

For dev.4 follow the [frozen reference and five-way protocol](../../benchmarks/v09/dev4/README.md).
Run both workspace profiles. The async tests distinguish stored handles
from immediate yields and cover cancellation during concurrent child
destruction. The pool checks include alignment, overflow, join and drop.
Run `python3 tests/runtime/text_differential.py` and
`python3 benchmarks/v09/dev4/numeric.py` against the frozen reference
before collecting timings. See the [results and limitations](../performance/DEV4.md).

For dev.3 see the [seven-way comparison](../../benchmarks/v09/dev3/README.md),
[compiler modes](../performance/MODES.md) and [validation record](../performance/DEV3.md#validation).
The loop checks compare exact results and first failures. Run the
placement and memory studies separately from validation and compilation.

The [additional studies](../../benchmarks/v09/dev3/STUDIES.md) compare
the driver's host objects against the verified IR route. Run the following
from a locked checkout with a release compiler and the dev.2 snapshot.

```sh
cargo test --locked -p tep --test optimization
python3 benchmarks/v09/dev3/check_targets.py
python3 benchmarks/v09/dev3/loops.py
python3 benchmarks/v09/dev2/competition_oracle.py --baseline target/dev3/dev2/tep \
  --candidate target/release/tep --out target/dev3/edits-local.json
python3 benchmarks/v09/harness/sanitize.py --fuzz 4
bash benchmarks/v09/dev3/check_modes.sh
python3 scripts/dist.py linux-x64
bash scripts/test-dist.sh
```

For dev.2 use the [compiler comparison protocol](../../benchmarks/v09/dev2/README.md)
and [recorded validation](../performance/DEV2.md#validation). It preserves
0.8 and dev.1 and exercises clean and incremental outcomes at the same
source paths. The opt-in profiler has its own control build. Run timing
experiments separately from validation jobs. The hosted WASI and
cross-target ecosystem tests require a working target C driver. Set
`TEP_ZIG` to the local Zig executable when it is outside PATH. Add the
QEMU system-emulator directory to PATH for the board tests.

To repeat the additional Linux guest checks, put the QEMU user emulators
on PATH and point `GUESTS` at the parent of the four glibc sysroots.
The i386 guest needs an explicit library path on a multilib host.
Run these separately from timed builds.

```sh
python3 scripts/targets.py --hosted aarch64-unknown-linux-gnu --simd-cpu neon \
  --runner "qemu-aarch64 -L $GUESTS/arm64" --cc "$TEP_ZIG cc -target aarch64-linux-gnu.2.36"
python3 scripts/targets.py --hosted i686-unknown-linux-gnu \
  --runner "qemu-i386 -L $GUESTS/i386 -E LD_LIBRARY_PATH=/usr/lib/i386-linux-gnu" \
  --cc "$TEP_ZIG cc -target x86-linux-gnu.2.36"
python3 scripts/targets.py --hosted riscv64-unknown-linux-gnu --simd-cpu rv64gcv \
  --runner "qemu-riscv64 -cpu rv64,v=true -L $GUESTS/riscv64" \
  --cc "$TEP_ZIG cc -target riscv64-linux-gnu.2.36"
python3 scripts/targets.py --hosted armv7-unknown-linux-gnueabihf \
  --runner "qemu-arm -L $GUESTS/armhf" --cc "$TEP_ZIG cc -target arm-linux-gnueabihf.2.36"
```

Run the existing conformance suites below with a locked build. The
[performance harness](../../benchmarks/v09/README.md) adds independent
oracles, randomized move and text checks, sanitizer builds of all kernel
groups, cross-language controls and a report generator. Preserve the 0.8
compiler and matching runtime. Allow the test builds and servers to finish
before starting a timed run. Use the [measurement rules](../performance/METHODOLOGY.md)
when interpreting a regression or comparing machines.

## Reproducing the 0.8 checkpoint

Use the [installation prerequisites](../tools/install.md) and the
[editor test instructions](../tools/editor.md#reproduce-the-tests).
Run workspace tests after all compiler builds finish. In particular,
avoid rewriting the driver during the cache tests. Limit test concurrency
with `RUST_TEST_THREADS=2` on a busy host. The installed GDB must support
DAP to reproduce the VS Code breakpoint test.

```sh
scripts/templates.sh
python3 scripts/book.py
python3 scripts/ecosystem.py
scripts/playground.sh
node tools/playground/test.cjs
python3 scripts/dist.py linux-x64
scripts/test-dist.sh
```

Run these after the locked Cargo builds below. For the packaging steps
first build the VSIX and the matching compilers following the
[distribution instructions](../../distribution/README.md). The browser
check also supports a local Chromium binary with
`CHROMIUM=/path/to/chromium node tools/playground/browser.cjs` and
`playwright-core` on the Node module path. It exercises all examples,
formatting, a diagnostic, snippet persistence and a narrow viewport.
The ecosystem script creates a disposable registry, checks diagnostics
over stdio, exercises the build and test watchers, inspects a native local,
checks the documentation server and rebuilds with the registry disconnected.

## Compiler and platform regression suites

Run from the repository root. The native and platform scripts below need
their usual Clang, LLVM, Node, QEMU and native library prerequisites.
On a busy host, finish the release build before running the time-limited
HTTP tests. Keep the existing test timeouts.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --locked
cargo build --release --locked
cargo test --workspace --locked
cargo test --workspace --locked --release
python3 scripts/differential.py
bash scripts/sanitize.sh
python3 scripts/concurrency.py --tsan
python3 scripts/apps.py
python3 scripts/apps.py --release
python3 scripts/apps.py --sanitize
bash scripts/freestanding.sh
python3 scripts/kernel.py
python3 scripts/boards.py
python3 scripts/targets.py --objects --browser --hosted wasm32-wasip1
python3 scripts/targets.py --hosted x86_64-pc-linux-gnu --cc gcc
```

The compiler integration tests `metaprogramming`, `derive` and
`collection_patterns` cover resource limits, visibility, generic obligations,
moves, cleanup and coverage. The driver tests `ergonomics`, `reflect`,
`collection_literals` and `derive` exercise public commands, generated
signatures and execution. The [example guide](../../examples/metaprogramming/README.md)
includes standalone commands. The differential runner compares status,
stdout and stderr across the interpreter and two native profiles. It
excludes the configuration reader, which needs hosted files, and the
Wasm-only export. Sanitizers include the reader. The browser test calls
the export with every byte value. See [actual results](../../PROGRESS.md).

The object matrix verifies both the C byte counter and the constant palette export on each target. The Linux hosted checks also compare the recursive tree, generic matrix,
fixed buffer, expression evaluator and JSON demos to the interpreter.
For a 32-bit Linux guest, select the guest loader and libraries together.
For example, with an i386 Debian sysroot in `$I386_ROOT`, pass
`--runner "qemu-i386 -L $I386_ROOT -E LD_LIBRARY_PATH=/usr/lib/i386-linux-gnu"`.
This avoids mixing the guest loader with a host multilib libc.

## Cross-platform checks for 0.6

Run these after the locked native builds. Install matching LLVM tools, Node,
Zig or a WASI SDK, QEMU and a guest glibc as described in the
[cross-compilation guide](../tools/cross-compilation.md). All the scripts
fail on missing required tools. Select only the checks you can reproduce.

```sh
python3 scripts/targets.py --objects --browser --hosted wasm32-wasip1
python3 scripts/targets.py --hosted x86_64-pc-linux-gnu --cc gcc
python3 scripts/targets.py --hosted aarch64-unknown-linux-gnu \
    --runner "qemu-aarch64 -L /usr/aarch64-linux-gnu" \
    --cc "zig cc -target aarch64-linux-gnu.2.36" --simd-cpu neon
python3 scripts/targets.py --hosted riscv64-unknown-linux-gnu --simd-cpu rv64gcv \
    --runner "qemu-riscv64 -cpu rv64,v=true -L /usr/riscv64-linux-gnu"
python3 scripts/boards.py
target/release/tep run tests/runtime/udp_boundary.tep
target/release/tep run tests/runtime/dynamic.tep
```

For the full Linux application suite, provide absolute guest paths and a
C driver with the **guest** SQLite headers and library available. A wrapper
can pass the right library directory and glibc version to Zig. For example,
a Debian 13 SQLite library using `fmod@GLIBC_2.38` requires a newer glibc
than the default Zig 2.36 selection. This run used 2.41 for that suite.

```sh
python3 scripts/apps.py --release --target aarch64-unknown-linux-gnu \
    --linker aarch64-linux-gnu-gcc --runner "qemu-aarch64 -L /usr/aarch64-linux-gnu"
```

The [manual CI workflow](../../.github/workflows/portability.yml) expects
a preprovisioned trusted x64 Linux runner with the `tep-cross` label.
It does not install packages or run on incoming pull requests. See
[platform evidence](platforms.md) and [Wine checks](../systems/platform-runtime.md).

## Test structure

Keep source fixtures with expected acceptance, diagnostic code and primary span for rejected cases, or output bytes, status and observable cleanup events for successful cases. Declare required runtime layer, targets and profiles for each case. Run complete programs separately from fragments needing a fixture. Include regression cases for every confirmed compiler defect.

| Suite | Oracle | Failure condition |
| --- | --- | --- |
| Token and layout | Expected tokens and original spans | Lost comment, wrong dedent or unstable offset |
| Parse and format | Normalized tree before and after formatting | Changed meaning or non-idempotent formatting |
| Check-pass | Typed tree and accepted obligations | Valid program rejected |
| Compile-fail | Error code, key spans and notes | Invalid program accepted or wrong cause reported |
| Run-pass | Interpreter and native outputs | Divergence across backends or profiles |
| Panic | Subprocess status and panic category | Normal return or unspecified failure |
| ABI | Independently compiled C harness | Wrong offsets, call results or ownership effects |
| Tools | Isolated filesystem and controlled dependency index | Unexpected edits, resolution changes or stale artifacts |

## Seed cases

The identifiers below are permanent proposed fixture names. A negative test should introduce one fault at a time. Where several analyses can reject one program, choose and document the earliest responsible phase.

| ID | Input or variation | Expected outcome |
| --- | --- | --- |
| L01 | CRLF, comment-only lines and no final newline | Same tree as LF with final newline |
| L02 | Dedent between two established columns | E0101 at first token on line |
| L03 | `1..3`, `1.0`, `1e-3` | Correct token boundaries |
| L04 | Nested call split across lines inside a suite | No layout tokens inside parentheses |
| T01 | `let n: u8 = 256` | Reject literal outside declared range |
| T02 | `let items = []` with no further use | E0302 requiring element type |
| T03 | Add an `i32` local to a `u32` local | E0301 without numeric promotion |
| T04 | `-128` in `i8` context | Accepted signed minimum |
| T05 | Runtime `u8` addition of 250 and 10 | Overflow panic in dev and release |
| T06 | Same inputs through wrapping and checked addition | 4 and `None` |
| T07 | `"café".get_range(0..4)` | `None` without invalid UTF-8 |
| F01 | `false and fail()` with a panicking boolean function | No call to `fail` |
| F02 | `for` over reversed range | Zero iterations |
| F03 | Value-returning function with reachable fallthrough | E0310 |
| M01 | Match `Option` with only `Some` | E0320 with `None` witness |
| M02 | Guarded wildcard as only case | E0320 |
| M03 | Catch-all before a specific case | E0321 on later case |
| M04 | Guard fails before a payload move | Next case gets intact owned payload |
| O01 | Read a moved string | E0401 with both spans |
| O02 | Move on one branch, read after join | E0401 unless branch returns |
| O03 | Borrow element, push, use element | E0410 including later use |
| O04 | Same borrow ends before push | Accepted |
| O05 | Return a reference to a local owner | E0411 |
| O06 | Borrow distinct direct fields exclusively | Accepted |
| O07 | Two simultaneous exclusive indexed borrows | E0410, suggest a disjoint split |
| O08 | Early error after partial construction | Each initialized field dropped once |
| O09 | Destructor reads an otherwise unused borrow | Loan remains live until destruction |
| O10 | Move at loop tail and read on next iteration | E0401 on back edge |
| G01 | Two potentially overlapping trait implementations | E0502 with both sites |
| G02 | Indirect call through borrowed trait object | Same result as direct call, no boxing |
| E01 | `?` with unrelated error type | E0331 |
| E02 | Ignore a result-returning expression | E0330 |
| U01 | Raw pointer dereference in safe context | E0601 |
| U02 | Pass a native vector in an imported signature | E0610 |
| C01 | Require `Send` for a user-defined `Rc` containing a mutable raw pointer | E0505 |
| C02 | Require `Send` for a record containing a const raw pointer | E0505 |
| C03 | Pass a borrowing closure to a callable requiring `'static` | E0411 |
| C04 | Implement the compiler-derived `Send` trait manually | E0501 |
| C05 | Dereference a user record named `MutexGuard` | E0301 |
| B01 | Use `Vec` in a core-only target | E0701 |
| B02 | Frozen build after a requirement changes incompatibly | P0102 with unmodified lockfile |
| B03 | Edit a generic body without changing its public signature | Rebuild the affected specialization |

### Cleanup witness

Define a test-only owner whose destructor records a numeric ID in a preallocated log. Construct local 1, local 2 and inner local 3. Propagate an error from the inner block. Expect the log `[3, 2, 1]`. Repeat after moving 2 into the return value. Expect `[3, 1]` until the caller drops the result, then `[3, 1, 2]`. Test conditional initialization, assignment and short-circuiting separately. Panic tests must not expect cleanup.

## Independent safety checks

Use a checked interpreter that tracks allocation identity, bounds, initialization, active loans and drop events. Compare short, well-typed generated programs against native builds. Reduce any mismatch to a standalone fixture. Generate invalid programs by changing one lifetime, mutability qualifier or ownership edge and confirm rejection where the reference requires it.

Review unsafe library blocks against written preconditions. Exercise wrappers with boundary values permitted by their contracts. Use instrumented builds to identify invalid accesses, leaked ownership and race defects. Run small concurrent examples under a controlled scheduler with forced context switches at each synchronization point. Testing provides evidence, not a formal proof. An unresolved safe-code soundness defect blocks stabilization.

## Performance experiments

Use matched algorithms, data representations, output contracts and error behavior in tep, C and Rust. Maintain a readable idiomatic implementation and, where relevant, a tuned version for each. Publish differences in checking and allocation. Never use a baseline with undefined input behavior to justify a speed claim.

| Workload | Primary measurement | Secondary evidence |
| --- | --- | --- |
| Byte counting over several buffer sizes | Bytes per second | Loop instructions, vectorization and checks |
| Little-endian length decoder | Records per second | Failure-path cost, allocation count |
| Array transform and reduction | Time per element | Bounds elimination and cache behavior |
| Enum-driven state machine | Events per second | Branches, tag layout and code size |
| Generic versus dynamic dispatch | Calls per second | Text size and indirect branch count |
| File report with valid and invalid data | End-to-end wall time | Peak resident memory and I/O volume |
| Growing vector and map | Insertions per second | Allocations, reallocation bytes and peak capacity |
| Bounded producer and consumer | Throughput and p95 latency | Queue depth, CPU time and contention |
| Freestanding switch | Cycles per sample | Linked sections, worst observed stack and helper imports |
| Medium multi-package edit | Time to first diagnostic and new executable | Cold, warm, private-edit and public-edit timings |

### Measurement protocol

1. Record source revisions, exact commands, compiler and backend versions, host, CPU features, target, profile, linker, allocator and enabled checks. Use the same instruction-set policy.
2. Generate an immutable input corpus with a recorded seed. Include tiny, cache-sized and larger working sets. Validate results before timing and consume outputs so work cannot be optimized away.
3. Separate I/O, setup and measured computation unless measuring the complete application. Record warm-up policy. Interleave implementations to reduce drift.
4. Start with at least 20 independent measured runs per configuration. Report raw samples, median, dispersion and uncertainty. Increase repetitions when uncertainty obscures a decision. For tail metrics collect sufficient individual event samples.
5. Compare each workload separately. Investigate slowdowns with generated code, allocation traces and profiles. Retain unfavorable results alongside improvements.

**Provisional investigation thresholds** · Flag a sustained median slowdown above 10% against the faster matched native baseline on a core loop. Flag any unexpected allocation in a promised allocation-free path. Flag a linked-size regression above 5% against the previous tep release on a fixed target. These are review triggers, not measured results or promises. An allocation contract violation blocks release regardless of timing.

## Usability experiments

Recruit participants with scripting, systems and first-language backgrounds. Ask each to run one file, repair a type mismatch, handle a missing case, keep a borrowed view valid and split code into modules. Record completion, elapsed time, incorrect repairs and whether a diagnostic alone supplied the missing concept. Avoid leading hints. Compare successive drafts with the same tasks and report sample sizes.

A candidate stable release needs an evidence bundle for each supported target, including conformance results, outstanding defects, ABI probes, portability limits, toolchain versions, performance data and a migration report. Link every published claim to a reproducible artifact.

## 0.3 development checks

From the repository root, use the [build sequence](../../IMPLEMENTATION.md#reproducing-this-checkpoint).
Then run the following checks on Linux.

```sh
cargo build --locked
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
python3 scripts/differential.py
(cd examples/apps && tep check --frozen && tep test --frozen && tep build --release --frozen)
python3 scripts/apps.py --release
python3 scripts/apps.py --sanitize
python3 benchmarks/owned/run.py
python3 benchmarks/library/run.py
```

The differential script compares exit status and both output streams for
every standalone example on the VM and both native profiles. Separate
expected-output tests cover compiler fixtures and bundled-library programs.
Hosted operations use native tests, including subprocesses in isolated working
directories. The application runner verifies files and CLI output, round trips
JSON with Python and requests loopback HTTP routes. It runs package tests
normally and instruments the application executables when given --sanitize.

The driver tests compare a deterministic sequence of 2,000 operations on
a hash table, ordered tree and deque against Rust collections. They also
check invalid key constraints, conflicting access through a live lookup,
unsaved cross-file edits and restoration after closing a buffer.
`scripts/sanitize.sh` verifies LLVM modules and instruments emitted code
and hosted C helpers. Linker wrappers force failures at vector growth and
at four stages of a hash table resize. The host fixture covers byte/text
distinctions, invalid UTF-8, EOF, multi-chunk Unicode lines, seek, directory
cleanup, argument passing and clocks. Sanitizers cover executed paths only.
Results and remaining gaps are tracked in [PROGRESS.md](../../PROGRESS.md).

## Reproducing the 0.5 development checks

From the repository root on x86-64 Linux with LLVM tools, SQLite and OpenSSL installed, run the following commands. Use a host with a functional Clang ThreadSanitizer runtime for the last concurrency mode.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --locked
cargo build --release --locked
cargo test --workspace --locked
cargo test --workspace --release --locked
python3 scripts/differential.py
./scripts/sanitize.sh
python3 scripts/concurrency.py --tsan
python3 scripts/apps.py
python3 scripts/apps.py --release
python3 scripts/apps.py --sanitize
./scripts/freestanding.sh
./scripts/kernel.py
driver="$PWD/target/debug/tep"
(cd examples/scores && "$driver" test --frozen && "$driver" run --frozen && "$driver" doc --frozen)
```

The workspace includes independent C ABI harnesses and local CA tests for synchronous and asynchronous clients. The differential runner compares exit status, stdout and stderr of each top-level example. The [native suite](../../scripts/concurrency.py) builds the concurrency examples and [regressions](../../tests/concurrency) under deadlines. It verifies LLVM IR, instruments generated functions and the C runtime, and inspects three synchronous executables with `nm`. Without `--tsan` it still runs both native profiles and ASan/UBSan. Count each program once per suite. The basic async example appears in both suites.

The concurrency fixtures coordinate selected interleavings with barriers, channels and explicit notifications. They are finite schedules. A passing run cannot exclude all data races, deadlocks, starvation or cleanup errors. The [application suite](../../scripts/apps.py) builds isolated executables and exercises real loopback clients, subprocesses, the renderer and SQLite rollback and persistence.

The [systems suite](../../tools/tep/tests/systems.rs) checks vector and
scalar IR, interpreter agreement, hosted storage and assembly object emission.
[Oracle tests](../../compiler/tep_compiler/tests/oracle.rs) keep invalid
raw memory operations inside the Rust interpreter. The [C suite](../../tools/tep/tests/ffi.rs)
compares independently defined C records and exercises both callback
directions. The [configuration and format tests](../../tools/tep/tests/compile_time.rs)
change flags across cached builds and generate malformed BMP inputs.

For the [emulation suite](../../scripts/kernel.py) install QEMU system
emulation and GRUB i386-pc image tools in the test environment. Follow the
[board guide](../systems/embedded.md). The suite builds fresh guest images
for both profiles, invokes LLVM verification, rejects hosted dependencies
and boots each image under TCG. The tests read the VGA text cells and attributes and check serial and
debug-console output. Interactive graphical presentation was not tested.
