# tep implementation status

**2026-12-23 UTC · Experimental 0.1.0-dev · x86-64 Linux**

The experimental abstraction checkpoint advances M3 ownership and M4
abstractions. Later developer and systems previews remain partial.
No milestone beyond the scalar path has completed its full review. The language
and private ABI may change. Read [IMPLEMENTATION.md](IMPLEMENTATION.md),
[CHANGELOG.md](CHANGELOG.md), [the roadmap](docs/project/roadmap.md) and
[validation](docs/project/validation.md) before continuing.

## Last verified build

Before changes the recorded baseline reproduced with 62 passing tests in
each profile, 16 standalone examples and 19 sanitizer inputs. The new check
results below apply to the expanded tree.

Rust 1.100.1, Clang/LLVM 23.1.7, GCC 16.2.1 and GNU binutils 2.47 on x86-64
Linux. Both `cargo build --locked` and `cargo build --release --locked` succeeded.
The release CLI is `target/release/tep`. Commands to reproduce the checks are
in [the build notes](IMPLEMENTATION.md#reproducing-this-checkpoint).

- The debug and release workspace test runs each passed 80 tests with no failures.
  Formatting and Clippy with warnings denied passed.
- The three initial programs built native ELF executables. Launching them with
  an empty environment produced `Hello, world!`, `42`, and the even numbers
  0 through 8 on separate lines. The hosted programs require the system loader,
  libc and libm. The compiler toolchain is unnecessary at run time.
- The frontend suite parses and checks formatting idempotence on 69 handbook
  fragments and exercises generated malformed source. The native tests run the
  six complete first-program guide snippets and a growing fixture set in dev
  and release. The original opening vector example prints 18. At the previous
  checkpoint 480 edited programs returned only normal results or diagnostics.
- All 31 standalone examples agree across the interpreter and both native
  profiles. Additional fixtures check drop order, guards and failure paths.
  The oracle tests inject missing and duplicated destruction, an uninitialized
  read, an infinite loop, conflicting loans, a stale slice and an invalid
  indirect signature. Rewritten writes conflict with live references inside
  a box, a vector and a boxed vector. The interpreter also rejects projected
  accesses and subslices outside a parent loan even when no sibling is live.
- The [score package](examples/scores) passed all four tep tests in frozen mode.
  Its report prints `2 of 3 passed`. The package suite also checks invalid data,
  stale locks, path edits, failed transactions and generic body invalidation.
- All 36 instrumentation checks passed. These cover the 31 examples, four
  runtime fixtures and an additional forced realloc failure using the same
  fallible-push fixture. LLVM verification, AddressSanitizer, leak detection
  and UBSan on the C helpers ran. On failure the vector stayed empty and
  the returned owner was destroyed exactly once. These checks
  sample specific paths. A general soundness proof and independent audit remain open.
- GCC called the generated static and shared byte-count libraries. Separate probes
  verified tep calling C, native relinking, nested record layout and pointer writes.
  A [core-only switch](examples/freestanding) linked without CRT, libc, unresolved
  symbols or a dynamic loader and returned the expected trace in both profiles.
- The [byte-count experiment](benchmarks/count/README.md) recorded 20 runs per
  language and input size. Results include raw data, checks and limitations.
- The [abstraction experiment](benchmarks/abstractions/README.md) recorded
  20 samples per kernel. Direct, generic, noncapturing and capturing loops
  had medians of 0.418, 0.443, 0.485 and 0.433 ns/item. A table-selected
  callback took 3.142 ns/item and borrowed dynamic dispatch took 3.228.
  The reserved handwritten loop and fused chain each made one allocator
  call, including input construction. See the raw data for variance and
  controls. These measurements are specific to this host and workload.

## Scope by subsystem

| Subsystem | Working now | Open work |
| --- | --- | --- |
| Frontend | Original UTF-8 spans, layout lexer, comments, AST, recovery, token and tree inspection, conservative formatting | Full recovery and formatter conformance, broader fuzzing and incremental syntax |
| Semantics | Module imports and exports, signatures, local inference, checked integer operations through 128 bits, floats, characters, text, aliases, constants, tuples, arrays and slices | Richer constant evaluation and separate reusable HIR |
| Control flow | Calls, loops, integer ranges, sequence iteration, nominal records, methods, enums, coverage witnesses, guards, destructuring, Option, Result, `?`, function pointers, lifted expression closures and custom iterator loops | First-class lazy adapter values, broader closure inference and all pattern forms |
| Safety | Move paths, partial initialization, direct field separation, borrowed results, exclusive reborrows, backward loan liveness, user Drop, conditional cleanup, checked split halves, projected origins and dynamic interpreter permissions | Complete nested region analysis, independent alias validation and unsafe review |
| Generics | Parameterized records and enums, checked function templates, uniform generic receiver impls, defaults, associated projections and equalities, callable bounds, monomorphization and borrowed dispatch | General impl matching, borrowed associated types, owned trait objects and full coherence |
| Library | Core prelude and parse_u32 in tep, String, Vec, Box, UTF-8 views, range checks, fallible access and conversions, print, eprint and file reads, generic outcome methods, fallible vector growth, UTF-8 split and replacement | More fallible operations, maps, reference counting, process and thread APIs, networking and comprehensive I/O |
| Native | Direct LLVM IR, objects, assembly, executables, static and shared libraries, C headers, raw pointer operations, named layout queries and C record pointers | By-value C records, debug metadata, link maps, portable target descriptions, cross compilation and supported embedded targets |
| Tools | File and project modes, local semver paths, deterministic lockfiles, frozen builds, tests, lint, docs, guarded outputs, full-sync LSP and TextMate grammar | Workspaces, features, registry, fine-grained incremental queries, package-wide editor analysis and refactoring |

## Known limitations and blockers

- The interpreter uses dynamic permissions and generations over the same
  typed graph and backward liveness as the static checker. It materializes
  some text views. It cannot certify aliases hidden behind arbitrary heap
  graphs, model host allocator behavior, validate every malformed instruction,
  or execute raw pointers, foreign calls and filesystem I/O.
- Loan origins are projected, but liveness still uses whole locals and unions
  at joins. Indices overlap. Mixed named regions work on direct reference
  fields. Nested regions, repeated indirections, exclusive generic arguments,
  storing references through foreign owners and recursive owners remain
  restricted. No independent soundness review has been completed.
- Uniform impl heads cover their entire nominal type. Reordered or specialized
  heads, generic Drop and Copy, parameterized traits, method-level generics
  in traits and full package coherence are unsupported. Dispatch requires a
  non-generic concrete owner and a borrowed object-compatible interface.
- Closure results with borrows, generic function items as pointers, and
  function pointers with borrowed results are rejected. Captures use whole
  bindings. Some nested closures and operations on initially unknown receiver
  types require more context than current inference supplies.
- Pipeline fusion requires an immediate consumer. Zip and chain currently
  start with two owned sequences of copyable items. Noncopyable vector
  traversal shifts the remaining elements and can be quadratic. Eager split
  and replace can allocate temporary storage. Option.unwrap_or_else takes a
  noncapturing fallback. There is no general Default-based take.
- The target layout, some intrinsics, host entry and C ABI have 64-bit Linux
  assumptions. Core archives may require a platform panic handler. The example
  supplies one. There is no tested second ABI or portable freestanding runtime.
- The package graph is local. All frontend checks repeat. The artifact cache
  recognizes unchanged outputs. Native library links are rebuilt conservatively.
  A crash between manifest and lockfile replacement can require `tep update`.
- Editor analysis is single-file. Imported package files receive syntax diagnostics
  only. Hover and navigation cover top-level declarations. Rename has a narrow
  checked private-function scope. Generated API pages cover one module root.
- Release blockers include safety review, completeness of the generic and
  concurrency models, target validation, diagnostics and performance evidence.
  No toolchain installation or access issue currently blocks local work.

## Next implementation tasks

1. In `borrowck/live.rs` add projected last uses and provenance through
   multiple dereferences. In `interpreter/loans.rs` follow permissions behind
   nested borrowed indirections and test stale views after partial
   reinitialization and repeated loop iterations.
2. In `resolve/regions.rs` generalize region substitution to nested records,
   enums and exclusive arguments. Validate invariance and destructor uses
   before allowing new stores through references.
3. In `traits.rs` add structural head unification, package ownership checks
   and associated equalities on generic impl requirements. Preserve selected
   trait identities during concrete rechecking. Design owned object drop glue
   and test mixed concrete owners before accepting Box of dyn.
4. In `check/iterate.rs` replace front removal with a cursor and an initialized
   suffix drop plan. Model stored adapters, multi-source borrowed chains and
   captured zero-argument fallbacks. Benchmark noncopyable early termination.
5. Expand the diagnostic corpus, compare reduction loops with C and Rust,
   and repeat the allocator experiment on controlled hardware. A second ABI
   and an independent safety audit are still required before stabilization.

## Session history

The original tree contained the README and design handbook. They were read
before implementation. Development progressed through source handling, parsing,
native scalar execution, aggregates and cleanup, allocation and hosted I/O,
packages, interop, generic specialization, checked operations, tools and validation.
The [changelog](CHANGELOG.md) records the changes. Retain the design documents
as the target specification when resolving remaining gaps.
