# tep

**A proposed general-purpose language for writing small programs and native systems software in the same language.**

Start with a file, a function and a few values. When the job calls for a fixed memory budget, a particular data layout or an existing C library, keep the same control flow, types and tools.

```tep
fn first_even(numbers: &[i32]) -> Option[i32]:
    for n in numbers:
        if *n % 2 == 0:
            return Some(*n)
    return None

fn main():
    let samples = [7, 11, 18, 21]
    match first_even(&samples):
        case Some(n):
            print(n)
        case None:
            print("no even sample")
```

This program prints `18`. The caller owns the list. The function gets a read-only view, needs no allocation, and makes the possibility of an empty answer visible in its return type.

**Status · Experimental compiler 0.9.0-dev.6, edition 1.** The handbook specifies the intended language. Check [implementation status](PROGRESS.md) for what currently works and [compiler internals](IMPLEMENTATION.md) for build requirements. No stable compatibility or memory safety claim is made.

[Install tep](docs/tools/install.md) · [Learn by building a weather station](docs/guide/book.md) · [VS Code](docs/tools/editor.md) · [Debugger](docs/tools/debugger.md) · [Packages](docs/tools/packages.md) · [Checkpoint report](PROGRESS.md#09-performance-checkpoint)

[Concurrency and networking study](docs/performance/DEV6.md) · [Offline dashboard](benchmarks/v09/reports/linux-x64-dev6/index.html) · [Application results](benchmarks/v09/reports/linux-x64-dev6/SUPPLEMENT.md) · [Regression ledger](benchmarks/v09/reports/linux-x64-dev6/REGRESSIONS.md) · [Reproduce dev.6](benchmarks/v09/dev6/README.md)

The compiler can keep simple awaited children in the parent frame. Parallel workers share batches of chunks and HTTP can send a header and body together. The new study compares seven tep revisions with GCC, Clang and Rust. Its separate application trials include Tokio, SQLite and loopback network services.

[Algorithm and library study](docs/performance/DEV5.md) · [Offline dashboard](benchmarks/v09/reports/linux-x64-dev5/index.html) · [Regression ledger](benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md) · [Reproduce dev.5](benchmarks/v09/dev5/README.md)

The compiler can keep short interpolations in a local buffer and specialize integer vector sorting. Applications can borrow CSV fields, reformat JSON without a document tree and look up borrowed words. The study compares six tep revisions with GCC, Clang and Rust on one Linux machine.

[Runtime and memory study](docs/performance/DEV4.md) · [Interactive comparison](benchmarks/v09/reports/linux-x64-dev4/index.html) · [Memory accounting](docs/performance/MEMORY.md) · [Reproduce dev.4](benchmarks/v09/dev4/README.md)

Immediate cooperative yields use the parent future's resume state. The runtime shares storage across related task objects, and the standard library copies fewer temporary buffers when parsing text. The performance study reports both improvements and regressions.

[Native execution study](docs/performance/DEV3.md) · [Interactive runtime dashboard](benchmarks/v09/reports/linux-x64-dev3/index.html) · [Machine code](docs/performance/CODEGEN.md) · [Reproduce dev.3](benchmarks/v09/dev3/README.md)

The release compiler can prove bounds, arithmetic and capacity once for
some range loops. Programs still check every operation when the proof
fails. The default build remains portable. See [native build modes](docs/performance/MODES.md)
for host CPU tuning, link-time optimization and profile-guided builds.

[dev.2 compiler measurements](docs/performance/DEV2.md) · [Interactive compiler dashboard](benchmarks/v09/reports/linux-x64-dev2/index.html) · [Reproduce the measurements](benchmarks/v09/dev2/README.md) · [dev.1 runtime results](docs/performance/RESULTS.md)

The compiler validates its bundled prelude during the Rust build and can reuse that work for ordinary host programs. Editor, watch and REPL sessions also reuse checked functions when their declarations and dependencies still match. Set `TEP_THREADS=1` to check function bodies serially. The default uses up to four workers for sufficiently large inputs.

## Start a project in 0.9

After installing the compiler, try a local project on Linux.

```sh
tep doctor
tep new calculator
cd calculator
tep run
tep test --coverage
tep doc --serve
```

Stop the server with Ctrl+C. Use `tep repl` to explore expressions or
`tep playground --open` with the installed WebAssembly component.
Choose from [eleven templates](docs/tools/ecosystem.md), open a project
with the [local VSIX](editors/vscode/tep.vsix), or launch `tep debug`
with a Python-enabled GDB. Use `tep bench` for repeated native process
measurements. Language features include [imported macros](docs/reference/macros.md),
[borrowed callable results](docs/reference/flow.md) and
[streaming JSON output](docs/systems/structured.md).

Try the [registry exercise](examples/ecosystem/README.md) to publish two
libraries locally and run both consumers from an isolated installation.
The [distribution scripts](distribution/README.md) create local archives.
Linux x86-64 is the tested compiler host. Windows and macOS bundles need
native validation. There is no public package service or release feed.

## Build and run

The verified compiler host is x86-64 Linux with stable Rust 1.91 or newer, Clang/LLVM 23 including `opt` and a C toolchain. From this directory run the following commands.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
tep check examples/hello.tep
tep run examples/add.tep
tep build examples/evens.tep --release
./examples/evens
tep run examples/checked.tep
tep build tests/ffi/count.tep --emit staticlib --out-dir target/ffi
(cd examples/scores && tep test --frozen && tep run --frozen && tep doc --frozen)
cargo test --workspace --locked
```

The compiler generates LLVM IR directly. The resulting native programs run independently of Cargo, Clang and tep. The [examples](examples) directory contains runnable sources. Use `tep help` for the commands in this build.

For an optimized compiler, run `cargo build --release --locked` and use
`target/release/tep`. The score report reads `scores.txt` relative to the current
working directory. The [compiler notes](IMPLEMENTATION.md) cover verification,
the [byte benchmark](benchmarks/count/README.md), and the core-only link example.

## Metaprogramming and ergonomics in 0.7

```tep
@derive(Eq, Debug)
struct Sample:
    value: i32
    valid: bool = true

fn readings(limit: i32 = 4) -> Vec[Sample]:
    return [Sample(value=n * n) for n in 1..=limit]

fn main():
    let samples = readings(limit=6)
    if let [first, .., last] = &samples:
        print(f"{first.value} through {last.value}")
```

This prints `1 through 36`. Try the [tutorial](docs/guide/first-program.md)
or [ten runnable examples](examples/metaprogramming/README.md).
The [collection guide](docs/reference/comprehensions.md) explains when a
loop consumes its input. The [constant evaluator](docs/reference/constants.md)
and [reflection API](docs/reference/reflection.md) can generate fixed data
before the program starts. Use [derivation](docs/reference/derive.md) for
common implementations, including [JSON](docs/systems/structured.md).
For custom [syntax templates](docs/reference/macros.md), inspect a file with
`tep expand examples/metaprogramming/testing.tep`.

## Cross-compilation and WebAssembly in 0.6

Select a compilation target independently of the compiler host. Inspect a
foreign object without installing a foreign C library, or try a complete
browser module with Clang, LLD, LLVM tools and Node.

```sh
tep target list
tep target info aarch64-unknown-linux-gnu
tep build examples/hello.tep --target aarch64-unknown-linux-gnu --emit obj -v
(cd examples/portable/browser && tep build --release --frozen && node test.mjs)
python3 -m http.server --bind 127.0.0.1 --directory examples/portable/browser 8000
```

Open [the local Julia explorer and calculator](http://127.0.0.1:8000/).
The [portable examples](examples/portable/README.md) also cover file processing,
JSON, SIMD, dynamic dispatch, a C shared library and a standalone WASI command.

* [Cross-compilation guide](docs/tools/cross-compilation.md) covers local toolchains, runners, target profiles and conditional dependencies.
* [WebAssembly guide](docs/systems/webassembly.md) explains host imports, JS bindings, byte ownership and filesystem grants.
* [Embedded guide](docs/systems/embedded.md) covers the PC kernel and three [emulated ARM and RISC-V boards](examples/systems/boards/README.md).
* [Platform matrix](docs/project/platforms.md) separates execution evidence from linking and [runtime availability](docs/systems/platform-runtime.md). Linux cross tests used QEMU, Windows x64 used Wine, and Darwin builds used Zig stubs. Native Windows and Apple testing remains open.

## Try systems programming in 0.5

The [systems examples](examples/systems/README.md) include a bounded allocator,
a vector dot product, a BMP reader, a C library, a compile-time table, a CPU
probe, an allocation-free state machine and a small x86-64 kernel.

```sh
tep run examples/systems/allocator.tep
tep run examples/systems/simd.tep
tep run examples/systems/simd.tep --cfg simd_scalar
tep interpret examples/systems/layout.tep
tep interpret tests/runtime/storage.tep
tep run examples/systems/lookup.tep
cargo test --locked -p tep --test ffi
scripts/kernel.py
```

The last command needs [QEMU, GRUB and LLVM](docs/systems/embedded.md).
It boots temporary images in emulation and checks keyboard commands, timer
interrupts, page reuse, panic handling, a switch trace and CPU feature words.
Use `scripts/kernel.py --interactive` for a VGA console.

Read [explicit layout](docs/systems/layout.md), [storage and allocators](docs/systems/allocators.md),
[SIMD and hardware](docs/systems/hardware.md) and [constant evaluation](docs/reference/constants.md).
The original PC examples require little-endian x86-64. Native unchecked operations
remain the caller's responsibility. See [current limits](PROGRESS.md).

## Try hosted applications and concurrency

Build the driver and set PATH as above. Try a standalone program or run
one of the [15 application packages](examples/apps/README.md) (including
the SQLite-backed [taskapi](examples/apps/taskapi/README.md) REST service).

```sh
tep run examples/concurrency/threads.tep
tep run examples/concurrency/scoped_threads.tep
tep run examples/concurrency/channels.tep
tep run examples/concurrency/par_iter.tep
tep run examples/async_basic.tep
tep run examples/concurrency/async_http.tep
tep run examples/collections.tep
tep run examples/ordered.tep
tep run examples/box_dyn.tep
tep run examples/map_entry.tep
tep run examples/vec_algos.tep
tep run examples/iterators_escaping.tep
tep run examples/datetime.tep
tep interpret examples/stored.tep
(cd examples/apps && tep test --frozen)
printf '3.5*(2+4)\nquit\n' | tep run --manifest-path examples/apps/tep.toml -p calc --frozen
printf '{"answer":42}\n' | tep run --manifest-path examples/apps/tep.toml -p jsonfmt --frozen
```

Start with [threads and shared memory](docs/systems/concurrency.md) for
ownership transfer, atomic ordering and parallel collection operations.
The [async guide](docs/systems/async.md) covers suspension, cancellation,
backpressure and the Linux event loop. The [native examples](examples/concurrency)
include a loopback HTTP client and server. These APIs are experimental.
Use the [validation guide](docs/project/validation.md) to reproduce the checks.

Explore [collections](docs/systems/collections.md), [text](docs/systems/text.md),
[math, random values and clocks](docs/systems/numerics.md),
[files, streams and child processes](docs/systems/hosted.md),
[JSON and CSV](docs/systems/structured.md) and
[networking, HTTP and TLS](docs/systems/networking.md). The hosted OS interfaces
require native execution. See [owned traversal](benchmarks/owned/README.md),
[library workloads](benchmarks/library/README.md) and matched
[C/Rust/tep comparisons](benchmarks/v03_compare/README.md) for local measurements.

## Explore the language

Run `tep run examples/chains.tep` for a lazy filter and map whose first
result is 60. Use `tep interpret` on the same file to check the lowered
program. Explore these standalone examples next.

| Task | Runnable sources |
| --- | --- |
| Use match results and expression interpolation | [Match expressions](examples/match_expr.tep), [formatted expressions](examples/format_expr.tep) |
| Edit a buffer or slice | [Unicode strings](examples/string_ops.tep), [mutable iteration and lazy adapters](examples/iter_mut_adapters.tep) |
| Work with C strings | [Owned buffers and borrowed views](examples/ffi/c_string.tep) |
| Keep two borrows independent | [Slice splitting](examples/split.tep), [mixed lifetimes](examples/regions.tep), [generic fields](examples/borrowed_generics.tep) |
| Specialize a method or use an associated type | [Pair](examples/impl.tep), [Source](examples/associated.tep) |
| Choose a callable | [Pointers](examples/functions.tep), [inferred closures](examples/closures.tep), [mutable and move captures](examples/capture.tep), [borrowed trait objects](examples/dispatch.tep), [owned `Box[dyn Trait]`](examples/box_dyn.tep) |
| Traverse a collection | [Custom iterators](examples/iterator.tep), [adapter chains](examples/chains.tep), [zip and chain](examples/paired.tep), [escaping iterators](examples/iterators_escaping.tep) |
| Work with owned values | [Option and Result](examples/functional.tep), [fallible growth](examples/growth.tep), [UTF-8 splitting](examples/text.tep), [map entries](examples/map_entry.tep), [vector algorithms](examples/vec_algos.tep), [ISO 8601 dates and times](examples/datetime.tep) |

The [abstraction benchmarks](benchmarks/abstractions/README.md) include
allocation counts and assembly observations. Check the [supported subset
and remaining limitations](PROGRESS.md) before using these features.

## Read by task

| I want to… | Start here | Then try |
| --- | --- | --- |
| See how tep feels | [First program](docs/guide/first-program.md) | [Build a small report tool](docs/guide/report.md) |
| Understand what makes a program valid | [Values and types](docs/reference/types.md) | [Ownership](docs/reference/ownership.md) |
| Evaluate tep for an existing codebase | [Moving from C or Rust](docs/guide/migration.md) | [C boundaries](docs/systems/c-interop.md) |
| Implement a frontend | [Lexical rules and grammar](docs/reference/grammar.md) | [Compiler plan](docs/project/compiler.md) |
| Challenge a design choice | [Design brief](docs/project/design.md) | [Decision log](docs/project/decisions.md) |
| Decide whether tep is ready | [Release plan](docs/project/roadmap.md) | [Evidence required](docs/project/validation.md) |

## Complete handbook

### Learning tep

[Learning tep](docs/guide/book.md) walks through ten chapters with exercises and a final project.

[Quick reference](docs/guide/quick-reference.md) — common forms, signatures, borrowing and error handling at a glance.

1. [First program](docs/guide/first-program.md) — files, bindings, branches, loops, functions and a first borrow.
2. [A report tool from end to end](docs/guide/report.md) — input, validation, typed errors, tests and exit status.
3. [Migration playbook](docs/guide/migration.md) — replacing a C component, porting Rust abstractions and adapting habits from Python and Lua.

### Language reference

1. [Source and grammar](docs/reference/grammar.md) — tokens, indentation, precedence and a parser blueprint.
2. [Values and types](docs/reference/types.md) — primitive types, literals, arithmetic, conversions, containers and inference.
3. [Functions and control flow](docs/reference/flow.md) — calls, evaluation, loops, closures and iterators.
4. [Records, enums and patterns](docs/reference/data.md) — construction, destructuring, guards and coverage.
5. [Ownership and borrowing](docs/reference/ownership.md) — moves, references, lifetimes, mutation and destruction.
6. [Traits and generics](docs/reference/traits.md) — bounds, implementations, coherence and dispatch.
7. [Errors and panics](docs/reference/errors.md) — propagation, recovery, termination and cleanup.
8. [Constant evaluation and configuration](docs/reference/constants.md) — constant functions, assertions, layout queries and build flags.
9. [Modules and visibility](docs/reference/modules.md) — imports, privacy, name resolution and package interfaces.

### Systems programming

1. [Execution, memory and layout](docs/systems/memory.md) — representation, initialization, allocation, raw operations and the unsafe contract.
2. [C interoperability](docs/systems/c-interop.md) — imports, exports, ownership across the ABI and a checked wrapper.
3. [Concurrency](docs/systems/concurrency.md) and [async programming](docs/systems/async.md) — threads, channels, parallelism, tasks and I/O.
4. [Embedded and freestanding tep](docs/systems/embedded.md) — fixed storage, startup, device access and a small state machine.
5. [Explicit layout](docs/systems/layout.md) and [allocators](docs/systems/allocators.md) — storage control, initialization and byte access.
6. [SIMD and hardware](docs/systems/hardware.md) — vectors, assembly, CPU features and MMIO.
7. [Standard library](docs/systems/library.md) — library layers, contracts, costs and module inventory.

### Development experience

1. [Command line and builds](docs/tools/cli.md) — file mode, project mode, profiles, testing and editor integration.
2. [Packages and dependencies](docs/tools/packages.md) — manifests, resolution, lockfiles, workspaces and publishing.
3. [Diagnostics and style](docs/tools/diagnostics.md) — messages, fixes, formatting and lint policies.

### Building the language

1. [Design brief](docs/project/design.md) — user needs, design constraints and trade-offs.
2. [Compiler plan](docs/project/compiler.md) — stages, internal representations, safety checks and code generation.
3. [Validation plan](docs/project/validation.md) — conformance cases, differential tests and performance experiments.
4. [Release plan](docs/project/roadmap.md) — dependency order, deliverables, gates and stabilization.
5. [Decision log](docs/project/decisions.md) — rationale, alternatives, unresolved questions and change process.

## How to read the draft

The **reference** defines source semantics. **Systems** defines the runtime, library and foreign interfaces. **Tools** defines the intended developer workflow. The guides illustrate those contracts. Project pages explain how to build and evaluate them. In a conflict, prefer the page that owns the contract and file a documentation defect against the other page.

Unless a passage says *candidate*, *open* or *later*, it describes the proposed first stable language. Earlier milestones implement subsets. `must` describes a requirement on an implementation, `may` grants permission, and a snippet marked **rejected** specifies a negative test. Examples without a module declaration are in a package root. Fragments may omit surrounding declarations identified in the text.

The replacement goal is **source migration and incremental integration**. C library interfaces are the first bridge. Existing Rust callers can use that same bridge. Neither language's source files are valid tep by assumption, and the draft promises no binary compatibility with a Rust-specific calling convention.
