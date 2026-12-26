# Implementing tep

The Rust 2024 workspace has four native components and a WebAssembly playground client. The frontend owns immutable source
snapshots, layout, syntax and diagnostics. The compiler owns typed representations and
control-flow analysis. The LLVM backend emits textual IR and uses Clang for native objects
and linking. The tep driver owns files and build policy. Keep compiler semantics independent
of Clang and preserve original UTF-8 byte positions, including the BOM and CRLF.

Use stable Rust with Cargo, rustfmt and Clippy. The initial host is x86-64 Linux with
Clang/LLVM 23 and a system C toolchain. Use `cargo test --workspace --locked` as the
workspace test command. Keep new code formatted and add a regression test for each fix.

## 0.9.0-dev.6 · suspension, sharing and I/O

The native emitter describes storage at each suspension in
[`async_sm.rs`](compiler/tep_llvm/src/emit/async_sm.rs). A locally proven
child may share the pinned lifetime of the parent's frame. A general
escaping child keeps its own allocation and drop path. A poll can still
return Pending. Eliding storage never makes a yield ready on its first
poll. The [executor](runtime/async.inc) holds a reference while queued or
polling. The unique consuming join uses a waker exchange and rechecks
the terminal state. [The async notes](docs/performance/ASYNC6.md) cover
publication, cancellation, event identity and progress.

Native atomic lowering preserves the requested ordering and runtime
fallback. The 64-bit shared-owner projection depends on a checked C layout.
Literal stateless parallel callbacks keep their lifted symbol inside
an empty closure environment. This preserves a direct call target without
adding captured fields. Function-pointer arguments still dispatch at run
time. The parallel emitter clamps the count of rounded default partitions before
forming any pointer. Worker-local execution reduces queue traffic without
changing the index of an output or the order of reduction. Integer order
on identical primitive keys permits an in-place sort. Custom comparators
retain stable merging. See [synchronization and worker invariants](docs/performance/CONCURRENCY.md).

The hosted ABI now exposes private primitives for locating a newline and
writing two byte spans. Reads use the initialized portion of a buffer and
decode a complete line before the next refill. A split line uses owned
scratch storage. The HTTP sender advances by the accepted byte count
before retrying. The [network study](docs/performance/NETWORKING.md)
covers partial progress, limits and platform fallbacks. The SQLite example
keeps transaction handling separate from serialization.

Run the [validation and performance protocol](benchmarks/v09/dev6/README.md)
against independent source roots. The compiler driver embeds runtime and
library inputs. Rebuild it before any cross-version comparison.

## 0.9.0-dev.5 · proofs for library operations

The checked program records which concrete instances originated in the
built-in integer vector methods. The backend uses this provenance to
select signed or unsigned 8-, 16-, 32- or 64-bit entry points in
`runtime/sort.inc`. Custom comparators, observable user values and wide
integers take the original path. Hosted native code and the interpreter
retain distinct implementations with shared behavior tests.

`compiler/tep_llvm/src/emit/format.rs` examines uses of an interpolation
owner in one basic block. It accepts a fixed upper bound and a restricted
set of header uses. Observing capacity, changing the owner or returning it
requires normal heap storage. The view still follows checked MIR lifetimes.
Only the proven owners omit destruction. Entry-block scratch payload has a
256-byte budget per function before LLVM inlining.

`ranges.rs` verifies bulk reserve/copy and vacant-fill patterns before
lowering. In a reserved scalar copy, capacity minus length bounds both the
byte offset and the updated length. The slow path retains checked growth.
UTF-8 ownership conversion and hosted input share the block validator.
The release Linux backend recognizes the private prelude find function
and its full signature. The runtime returns an index or the word maximum.
Ordinary unrecognized code retains the original checked operations.

Keep compiler, embedded library and hosted runtime revisions together.
See [algorithm choices](docs/performance/ALGORITHMS.md), [reproduction](benchmarks/v09/dev5/README.md)
and [API examples](docs/systems/structured.md).

## 0.9.0-dev.4 task storage and owned buffers

The checked MIR recognizer in `compiler/tep_llvm/src/emit/async_sm.rs`
accepts the intrinsic and an exact forwarding body. The future must
flow directly into its unit await. The resume state records suspension,
so no child object needs to escape to the allocator. All other waits
poll the existing pinned local. The moved local's ordinary drop flag
is clear, and the suspension state selects its destructor on cancellation.
Keep the compiler and hosted runtime together when distributing a release.

The embedded waker is the first field of its owner. A poll borrows it,
and a stored waker retains the owner. Queue writers serialize under the
existing mutex. The atomic length is a scheduling budget, never permission
to read an unprotected queue node. Cancellation links remain protected by
the parent lock until detachment. The canceller retains the detached
children before using their sibling links as work storage.

For allocation, object lifetimes, numeric proofs and the limits of
measurement see [memory accounting](docs/performance/MEMORY.md).
The [comparison protocol](benchmarks/v09/dev4/README.md) includes
the regression and allocation tests.

## 0.9.0-dev.3 native code

The release path in `compiler/tep_llvm/src/emit/ranges.rs` inspects the
typed MIR at a half-open loop header. Its non-trapping preflight can
select an additional bounded loop. The original MIR still supplies the
ordinary path with its panic sites, drops and evaluation order. Development
and test builds keep the original loop. Release builds can optimize while
emitting DWARF. See
[proof rules](docs/performance/LLVM_OPTIMIZATIONS.md) and the
[linked code comparison](docs/performance/CODEGEN.md).

`emit/alloc.rs` shares tail writes across growth and proven capacity.
It also lowers vector literals, known-length buffer copies and ownership
transfers from pop and removal. Keep the hosted runtime as the authority
on allocation failure and growth. The tests include zero-sized elements,
failed allocations and user-defined destructors.

The native [build policy](docs/performance/MODES.md) lives in the LLVM
toolchain module and the CLI. Host-specific release outputs have stricter
reuse rules. Development links on compatible Linux systems can use a
validated Clang link command. The fallback delegates to the driver.

## 0.9.0-dev.2 compiler work

### Validation and metadata

`compiler/tep_compiler/build.rs` compiles the same checking modules for the
build host and runs the complete checker on the bundled standard prelude.
The build script has no embedded snapshot. Cargo sets `tep_embedded` only
for the consumer library. A build fails if the prelude emits diagnostics
or generates standalone roots. Signatures, types, implementation indices
and syntax ranges are encoded together. A second embedded byte slice
contains the bodies. The data is private to one compiler build. Never
deserialize world state supplied by a project or a cache directory.

`prelude.rs` gates reuse by target, layer, configuration, declaration form
and the names visible to the bundled source. Imports, new implementations,
complex record fields, shadowing and other unsupported contexts take full
collection. In particular, deferred array lengths and callback types can
observe incompletely resolved nominal types. Keep the original placeholder
order for those fields. The resolver always validates user declarations,
including unused public functions. Concrete helper calls follow the typed
call graph. A requested body is decoded once via a shared lazy cell, then
checked under the caller's active world. Generic instances are still checked
under concrete substitutions. Changes to bundled sources rebuild metadata.

The frontend shares immutable function blocks with `Arc` and uses copy-on-write
for source remapping. Token spelling and UTF-8 byte offsets remain available.
Trait and method posting lists contain implementation indices in registration
order. The specialization queue skips bodies without instances only when
there is no generic destructor to discover through their local types.

### Body checks and sessions

`check_with_workers` finishes declaration collection before distributing
independent bodies. Workers claim four jobs at a time from an atomic counter,
share a read-only world and return private vectors. Sorting by canonical name
restores the serial map order before warnings, errors and generated functions
are published. A failed helper launch leaves work available to the caller.
Wasm, fewer than 32 jobs and nested workspace workers use one thread. The
automatic limit is four, capped at one worker per 16 jobs rounded up and by
available parallelism. The CLI accepts `TEP_THREADS` for standalone checks,
with a manual cap of 16. Zero or an invalid value selects automatic scheduling.

`CheckSession` retains one successful resolution snapshot and body results
before specialization. A query key is the canonical function name within
an exactly matching configuration and expanded declaration sequence. The
sequence includes header spans, types, bounds, defaults, attributes,
constants, generic and async bodies and implementation items. Ordinary
body syntax and the closing byte are replaced on reuse. Bodies themselves
must compare equal, including expression spans, to reuse their checked MIR,
lifted functions and diagnostics. This also reuses the verified ownership
and cleanup results. A failed request cannot publish partial results.
Specialization, async lowering and final capability checks run again.

The cache is private to an interactive checking thread. Inputs above 8,192
items or 2 MiB of aggregate item spans bypass it. Retained bodies have fewer
than 8,192 locals each, with an aggregate cutoff of 65,536 locals. These limits
govern admission. Total world size can still vary. The editor still
reparses changed documents and publishes versioned diagnostics synchronously.
The REPL avoids trying to print bindings. It still replays the checked scope,
hiding prior output and committing a candidate only after successful execution.

### Native cache and code generation

Read [the native cache invariants](benchmarks/v09/dev2/backend.md) before
changing a fingerprint. Cache reads verify the receipt over the exact bytes
decoded, the compiler and native identity, the dependency graph, file digests,
both positive and negative path probes and the output and header receipts.
A proven trivia edit can preserve the artifact only if token boundaries,
source positions and diagnostic behavior remain compatible. Other changes
must re-enter the frontend. The Unix publication lock covers the final
validation and replacement. Incomplete publication fails closed.

[The LLVM experiment](benchmarks/v09/dev2/dce.md) documents the restricted
reachability proof for Linux host development and test executables. Keep
the normal pruning path for dead code, unsupported IR and other platforms.
The [profiling protocol](benchmarks/v09/dev2/README.md) explains how to
instrument the driver without adding clocks to a normal release build.

## 0.9.0-dev.1 performance work

The development compiler keeps edition 1, checked arithmetic and the existing
native and interpreter contracts. See the [measurements](docs/performance/RESULTS.md)
and [reproduction guide](benchmarks/v09/README.md). The following invariants
matter when modifying these paths.

- `Place` sorts by local before projection. `borrowck/state.rs` uses the
  half-open interval from a bare local to its successor. A local indexes
  an existing vector, so that successor is representable. The interval
  retains the original ordering of conflicting witnesses. The existing
  projection and overlapping-storage logic still decides conflicts.
  `borrowck/live.rs` reuses a backward transfer only after an earlier
  visit and equality of all exit paths **and witness spans**. A changed
  exit recomputes the entire block, including loops.
- In `tep_llvm/src/emit/alloc.rs`, owned buffers maintain `len <= cap`.
  Comparing the incoming count against `cap - len` avoids overflow. A
  successful reserve retains the old length and may relocate the buffer,
  so data is loaded after both paths join. The input item occupies a
  separate local. Safe borrowing excludes aliasing a mutable destination
  with a borrowed input. The shared memcpy intrinsic copies one full
  element stride or the UTF-8 byte length. Only then does the length
  increase. Zero-size items still transfer ownership. Growth failures,
  fallible pushes and destruction retain their existing paths.
- `HashMap.insert` uses its first vacant slot directly when the next size
  fits the existing three-quarter load bound. Rehash invalidates the
  probe. Replacements keep the original key. A nonempty UTF-8 pattern
  starts with a leading byte. Mismatches can skip range construction,
  a one-byte match is ASCII, and longer matches still check the range.
  Empty delimiters use the original scalar boundaries.
- The native decimal parser checks the alphabet before attaching a
  terminator. At most 63 input bytes fit in the local 64-byte array.
  Longer inputs keep the fallible heap allocation. Both paths use the
  same C locale, end-pointer and finiteness checks. No global locale is
  changed.

Bare AArch64 can run before MMU setup. Combining two adjacent eight-byte
fields into an unaligned 16-byte load caused a data abort during the QEMU
heap test. The backend requests `+strict-align` for that target, including
when NEON is enabled. It passes `-mstrict-align` to the corresponding board
C builds. Hosted AArch64 keeps its existing policy.

## 0.8.0-dev.1 developer ecosystem

The [checkpoint report](PROGRESS.md#08-checkpoint) records validation and
limits. The compiler remains Rust with checked MIR, the LLVM backend,
native C runtime and distinct core, allocation and hosted libraries.
The workspace retains its Rust unsafe-code prohibition. The browser client
depends on the frontend and compiler without linking the native backend.

### Package boundary and installed tools

The driver splits source choice and version constraints in
`tools/tep/src/package/resolve.rs` from archive validation, index updates
and CLI operations in sibling modules. The selected graph supplies both
module paths and lock identities. Build, test and editor operations see
the same source layout. Editor graph inspection must remain read-only.
A BLAKE3 digest ties cached or vendored source to an expected identity.
Only trusted filesystem writers may administer the registry. The local
viewer has no publication endpoint. See [formats and trust model](docs/tools/packages.md).

`toolchain.rs` uses a prefix-local launcher, versioned compiler copies,
two selection files for rollback and an optional ancestor project pin.
The launcher checks the selected file against its artifact receipt before
forwarding. Installation and update checks invoke trusted binaries to
read versions. Components share the existing artifact writer. Receipts
detect changes to managed files, with the prefix as the trust boundary.
The cross-build wrappers and bundle writer live under `scripts/`.

### Editing and compilation

The language server applies UTF-16 changes to an in-memory overlay,
indexes checked targets and reuses those outside the affected dependency
closure. Refactorings have deliberately small domains. Rechecking edits
guards their type and ownership constraints. The parser tracks macro
definition locations across imported helper templates, retaining call-site
diagnostics when expansion precedes resolution. Formatting reuses the
imported template environment and reparses the result after comparing tokens.

A bounded in-process parse cache keys ordinary module snapshots by ID,
path and source content. Macro-dependent parsing stays separate. Artifact
fingerprints record the loaded source contents to avoid associating
compiled code with a later disk edit. Workspace build workers own separate
project configurations. Shared explicit output directories keep sequential
build order. A target still lowers and links as a unit on a cache miss.
For reproducible paths the driver maps source names into a virtual root
before emission. Linker settings and other external inputs remain relevant.

### Execution and diagnostics

`compiler/tep_llvm/src/emit/debug.rs` emits LLVM debug scopes, locations
and source data types. Host dev builds use LLVM opt during the debug
pipeline. Raw IR remains suitable for verification and sanitizer runs.
GDB owns expression evaluation, stepping and the DAP transport.
`printers.py` reads native layouts. Revalidate it whenever the private ABI
changes. See [debugger implementation limits](docs/tools/debugger.md).

`repl.rs` rechecks and replays a synthetic program before accepting each
submission. `tools/playground` compiles the same frontend and interpreter
to Wasm. The disposable Web Worker receives a fixed set of WASI imports.
`preview.rs` serves allowlisted local assets on loopback. There is no
native subprocess accepting browser-submitted code.

The harness expands fixture and sample bindings before normal checking.
Expected panics, exit statuses and snapshots are classified after native
process execution. Coverage instruments emitted function entries. The
benchmark driver measures full process duration, including startup.
Documentation generation renders escaped Markdown and links public APIs
from reachable packages. Doctests use the ordinary compiler harness.
The [ecosystem guide](docs/tools/ecosystem.md) describes operational limits.

### Language and runtime

Const-parameter matching now handles array lengths in supported inherent
implementations and Drop. Repeated occurrences must agree. The compiler
tracks candidate input loans on shared results of supported callables.
See [traits](docs/reference/traits.md) and [flow](docs/reference/flow.md)
for restrictions. The library adds event-based serialization, a fallible
JSON writer, storage-backed byte collections and cancellation that drops
the losing future. The corresponding regression cases are in
`expanded_callables`, `streams` and `tests/concurrency/cancellable.tep`.

## 0.7.0-dev.1 metaprogramming and ergonomics

The 0.7 checkpoint starts at `e961abb`. The four workspace crates and
native execution model are unchanged. The [examples](examples/metaprogramming/README.md)
and [validation guide](docs/project/validation.md) exercise the new paths.

### Frontend boundaries

The lexer keeps raw spellings and decoded values separate for multiline
and raw literals. A top-level colon in a replacement field splits a format
specification before parsing the expression. A field uses the enclosing
literal's location. The formatter re-lexes and checks its output before
offering an edit.

[File-local macros](compiler/tep_frontend/src/parser/macros.rs) operate
on layout tokens. Rules match an optional leading literal and validate
captured fragments with the ordinary parser. Substitution groups expressions,
charges a per-file budget and allocates fresh reserved identifiers per copy.
Member labels keep their spelling. Explicit identifier parameters provide
a way to introduce public names. The driver renders user-spellable fresh
names for inspection. Expansion has no access to the loader or host APIs.

[Derivation](compiler/tep_frontend/src/parser/derive.rs) builds ordinary
implementation source from field and variant syntax, parses it, and assigns
source spans and configuration attributes to the generated AST. Subsequent
resolution, bounds, ownership and lowering are shared with handwritten
implementations. Derives inspect declaration syntax directly. Public
reflection runs later, when the compiler can answer resolved type and
layout questions. Neither mechanism requires a runtime metadata table.

### Types, constants and code generation

[Constant queries](compiler/tep_compiler/src/constants/reflect.rs) use
the current module's visibility, resolved definitions and target layout.
Their results enter the usual constant materialization path. Evaluation
charges arrays and text as well as statements. The separate effects check
rejects runtime operations inside constant functions. Associated constants
are collected into qualified constant names. See [limits](docs/reference/constants.md#limits-and-failures).

A constant parameter occupies a distinct substitution slot. `Ty::Const`
represents an argument and `Ty::BoundArray` records a length that is still
being inferred. Substitution produces a fixed array before code generation.
[Parameterized traits](compiler/tep_compiler/src/traits_parameters.rs)
normalize positional parameters to associated types, retaining one coherent
implementation per receiver. Named functions in pointer context and generic
destructors use the same [specialization worklist](compiler/tep_compiler/src/check/specialize.rs)
as ordinary calls. A concrete destructor map is shared by capability checks,
the interpreter and LLVM drop glue.

Layout validation follows a stack of concrete types. A repeated type needs
an intervening Box or Vec on that exact cycle. The graph must close without
unresolved parameters or stored loans. Reference detection visits each
owner once. The native backend already assigns a drop function per type,
allowing its body to call the same function recursively behind a pointer.
Runtime stack usage still grows with the depth of recursive destruction.

### Runtime semantics and tooling

[Argument checking](compiler/tep_compiler/src/check/arguments.rs) resolves
labels to slots and emits operations in source order. Closed defaults
are rechecked at declaration time and instantiated for missing slots.
A typed rest parameter receives an ordinary vector. Optional field and
method selection, lazy fallback, value branches and multiline closures
reuse match lowering. [Comprehensions](compiler/tep_frontend/src/parser/collection.rs)
construct checked loop and insertion syntax. The result is a single
collection with the usual initialization flags and early-exit cleanup.
Sequence coverage separates lengths and integer coverage partitions
intervals at pattern boundaries.

[Operator selection](compiler/tep_compiler/src/check/operators.rs) requires
the actual trait. Comparison borrows preserve source order. The formatter
passes the specification through MIR to a shared String buffer. Native
[helpers](runtime/buffer.inc) handle integer magnitudes with two 64-bit
words, including the signed minimum, and count UTF-8 leading bytes for
alignment. Unused prelude helpers are pruned after checking, keeping
allocator dependencies out of scalar-only programs.

The package loader remaps source locations for the new syntax and embeds
the core reflection library. The editor shows macro completions, constant
lengths and generated impl labels. API generation includes generated
signatures. The highlighter recognizes the new surface forms. More precise
navigation into expansions and individual interpolation spans remain open.

## 0.6.0-dev.1 cross-compilation and WebAssembly

Start with the [cross-compilation guide](docs/tools/cross-compilation.md),
[platform evidence](docs/project/platforms.md) and
[portable examples](examples/portable/README.md). Earlier sections describe
the implementation at those checkpoints. In particular, x86-64 sizes in
older examples apply only to that ABI.

### From a source file to target code

1. Cargo's build target determines the host of the installed tep driver.
   [Target descriptions](compiler/tep_compiler/src/target.rs) give the
   language compiler an independent choice of program ABI. The driver
   resolves that choice before traversing imports and conditional package
   edges. The editor and documentation generator use the same target facts.
   Keep the canonical tep triple distinct from LLVM's spelling.
2. Pass the selected target through compiler configuration. Use its pointer
   width for address-sized integers, checked constant arithmetic, metadata,
   offsets, alignment and object size bounds. A pointer and count occupy
   two target words. File tokens, clocks and explicitly sized values retain
   their declared widths. The interpreter must reject out-of-range values
   even when the host could represent them.
3. LLVM modules declare the matching data layout and triple. Lower C scalar
   extensions at both ends of each call, including indirect callbacks.
   RV64 requires sign extension of 32-bit ABI values even for unsigned
   inputs. Keep C records behind pointers and verify the generated header
   against an independent C translation unit. Validate CPU selections
   against the program target before emitting instructions.
4. [Capability checks](compiler/tep_compiler/src/check/capabilities.rs)
   follow reachable operations and cleanup paths. An unsupported leaf can
   be present in an unused library function. Known unavailable calls produce
   E0622. The linker still diagnoses unknown externals. Keep checks in sync
   with the [runtime service table](docs/systems/platform-runtime.md).

### Driver and runtime boundaries

[Driver policy](tools/tep/src/target.rs) handles local registration,
manifest overrides and execution. [Toolchain discovery](compiler/tep_llvm/src/toolchain.rs)
separates the Clang IR consumer from the C compiler and final linker.
Cargo embeds runtime sources alongside the native object. Cross builds
compile the adapter with target headers and the selected C driver.
Bundled tep modules are checked and lowered with the selected package.
A cross runner receives the finished program and arguments. It does not
participate in compilation.

Keep target, CPU, runtime, graph, tool identity and flags in build keys.
Conditional dependencies can require different lock files. Explicit sysroots
and board links bypass early product reuse. External libraries require a
fresh link. See the [cache caveats](docs/tools/cross-compilation.md) for
tool wrappers and implicit SDK changes.

Hosted adapters share buffer, collection and task contracts. Windows uses
wide system interfaces, Winsock and completion-port wakeups. Darwin uses
kqueue. Linux retains epoll. The [WebAssembly guide](docs/systems/webassembly.md)
defines JS borrowing, allocation and trapping. The browser runtime uses
[linear memory](runtime/linear.c) while Preview 1 commands use wasi-libc.
A [board](examples/systems/boards/README.md) selects startup assembly, linker
script, interrupt convention and optional heap. The AArch64 heap example
reuses the bounded allocation logic with a linker-defined end address.

### Adding another ABI

Add target facts, compare the LLVM layout to Clang, then check layout,
integer and capability diagnostics before linking. Extend the
[compiler](compiler/tep_compiler/tests/targets.rs),
[backend](compiler/tep_llvm/tests/targets.rs) and
[driver](tools/tep/tests/cross.rs) tests. Run the
[object checks](scripts/targets.py) and an independent C caller, and record
link and execution results separately. Keep native host regressions in
the [validation suite](docs/project/validation.md).

## 0.5.0-dev.1 systems implementation

The [systems examples](examples/systems/README.md) exercise the full pipeline.
The [validation guide](docs/project/validation.md) includes the hosted suites
and the GRUB/QEMU test. See [current constraints](PROGRESS.md) before
extending a representation or exporting a new type.

### Checking, layout and constant evaluation

The frontend records contextual declarations and representation metadata on
items, with explicit bit widths and discriminants. `data.rs` validates
storage combinations. `layout.rs` computes extents and offsets. LLVM and the
interpreter have separate projection implementations in `emit/data.rs` and
`interpreter/representation.rs`. A packed field can be read or assigned
without forming a typed reference. An overlapping field cannot be used to
partially initialize a moved owner. Review the borrow, match and cleanup
paths together when adding a new storage mode.

`check/constants.rs` checks the entire constant expression and the MIR
effects of constant functions. `constants/function.rs` evaluates local scopes,
assignments, branches and loops under a budget. Layout and length dependencies
share the expansion stack. The driver resolves conditional imports before
loading their files. Changes to flags are covered by a cache regression.

`resolve/regions.rs` ties direct scoped handles with elided inputs to all
such arguments. In `borrowck` a direct nested reborrow retains its local
slot as an aliasing anchor. The worker capture check follows every reaching
definition of that slot. A static input still has its own loan identity.
`runtime/async.inc` drops task frames outside the task mutex, publishes
cleanup with an atomic state transition and releases join wakers. The pool
leaves unstarted jobs to shutdown cleanup once the stop flag is set.

### Intrinsics and storage

`check/systems.rs` produces typed `SystemOp` and `VectorOp` instructions.
The LLVM emitter uses validated register constraints and escapes template
bytes as LLVM strings. It emits conservative memory clobbers and explicit
volatile operations. The x86-64 CPUID path is isolated from portable
operations. Vector values retain the array ABI. The emitter packs lanes
into LLVM vector registers and unpacks results, including boolean lanes.
`--cfg simd_scalar` emits scalar operations. The interpreter uses the Rust
scalar evaluator and explicit modular integer arithmetic.

`library/std/memory.tep` owns byte storage and controls the readable prefix.
`library/core/buffer.tep` borrows a caller-provided array. The hosted
allocation registry takes a snapshot of the default callback pair under
a mutex. It records base, extent and release routine for each allocation
and invokes callbacks outside the lock. The registry is linear in live
explicit blocks for queries and release. The Rust oracle uses distinct
virtual bases with byte initialization tracking. Its negative tests never
execute invalid addresses on the host. Rust unsafe code remains forbidden.

### ABI and platform integration

`emit/ffi.rs` emits named C bridges and address-taken thunks for void and
narrow callback types. Variadic imports lower at the call site after default
promotions. `tests/ffi/representation.c` defines independent C types and
compares them with generated headers and observed tep behavior.

`tools/tep/src/target.rs` loads a trusted TOML board file. The driver selects
core and omits hosted entry generation. `tep_llvm::compile_image` uses a
freestanding Clang object, separately assembles startup and links with
`ld.lld` using the specified script and entry. The backend disables the
red zone, validates the panic export and emits `x86_intrcc` interrupt
wrappers. The startup in `examples/systems/kernel/boot.S` enters long mode,
sets up a stack and installs the PIT gate. tep handles the timer, keyboard,
page allocator and console. `scripts/kernel.py` builds GRUB images entirely
in temporary directories and checks QEMU TCG output without host boot access.

## Native scalar path

`tep_frontend` lexes original bytes and preserves trivia separately from AST nodes.
The formatter re-lexes and checks the complete token stream, including layout, before
offering a write. The recursive-descent parser recovers at sibling boundaries. Any error
blocks lowering. Syntax fixtures are also extracted from the handbook at test time.

`tep_compiler` collects signatures, checks lexical scopes and builds a typed graph
during expression checking. Inference variables unify with occurs checks and late
integer/float defaults. A second pass validates operations and converts literal spellings
to width-checked bit patterns. The graph has explicit locals, instructions and terminating
edges. Short-circuiting, loop advancement and returns are branches. The interpreter
walks that graph with independent Rust checked arithmetic and a step budget.

`tep_llvm` builds LLVM IR text. Stack slots live in the entry block. LLVM's signed and
unsigned overflow intrinsics and explicit control-flow checks preserve panic semantics.
Clang produces PIC objects and links them with the hosted primitive object embedded in
the compiler by build.rs. The hosted primitives include terminal, file, UTF-8, buffer allocation and panic services. No tep
source is translated to C. Select Clang with TEP_CLANG. No system-wide install is needed.

The driver stages output on the same filesystem. Receipts containing content digests
protect unrelated and edited files. File-mode run builds into a private temporary directory.

## Ownership and representation

Concrete record and enum metadata lives in World. The core prelude supplies ordinary
generic Option and Result declarations. Borrow checking is a forward worklist over the
CFG with backward liveness. Missing move paths are unioned at joins. Locations carried by
references have a storage root, projections, a loan identity and reborrow parents. Direct
fields separate, indices overlap. Exit checks include owner storage and signature origins.
A lifetime proof failure must block emission.

Cleanup elaboration follows verification. Direct fields of plain records and tuples have
independent drop flags. Each transfer clears the source flag and completed initialization
sets the destination flag. Overwriting or ending a place conditionally invokes specialized
drop glue. A destructor runs before field cleanup. A match tests tags before projecting
payloads and commits moves on guard success. The initial private enum layout uses a
discriminant and separate aligned slots for each payload. This favors simple checking over
compact size. Explicit integer representations stay scalar.

## Reproducing this checkpoint

Use a native x86-64 Linux environment with Cargo and Rust 1.91 or newer, Clang,
LLVM tools (`opt` and `llvm-ar`), binutils, GCC and libc development headers.
The tested versions are in [PROGRESS.md](PROGRESS.md). The initial Cargo fetch
may need the network. The current tep resolver supports paths, named filesystem registries and Git sources.

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
tep version --verbose
tep run examples/first_even.tep
(cd examples/scores && tep test --frozen && tep run --frozen)
tep build tests/ffi/count.tep --emit staticlib --out-dir target/ffi
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked --release
scripts/sanitize.sh
scripts/freestanding.sh
python3 benchmarks/count/run.py
python3 benchmarks/abstractions/run.py
```

The sanitizer script uses Clang's Linux sanitizer libraries and verifies the
IR before instrumenting it. The freestanding script supplies a minimal Linux
x86-64 entry point and abort service for a core-only archive. The benchmarks
need Python 3 and Linux procfs. The byte-count experiment stores samples under
`target/count`. The [abstraction experiment](benchmarks/abstractions/README.md)
overwrites `benchmarks/abstractions/linux-x86_64.json` with the new observations.

## Resolution and specialization

The driver discovers the dependency graph and imports, snapshots every loaded
file and gives module members unique keys. Each file has a table mapping its
visible names to keys. The compiler collects nominal declarations before their
fields, checks recursion limits, resolves impls, then checks signatures and bodies.
The resolved world and typed control-flow graph serve the high-level checking
and MIR roles. There is no independently serialized HIR. The `typed` view
lists inferred local types and `mir` shows elaborated blocks.

Constants are evaluated with a bounded, effect-free expression evaluator
using the scalar oracle's arithmetic. A shared expansion stack detects cycles
across types, aliases and array length constants. Generic templates are checked
under declared bounds even when unused. The worklist in `check/specialize.rs`
interns substitutions per function, rechecks each concrete body, and rewrites
calls to static symbols. Rechecking resolves methods and concrete drop paths.

## Storage and library boundaries

`layout.rs` implements the current target's scalar alignment, field offsets,
stride, trailing padding and checked object extents. Keep it synchronized with
`tep_llvm/src/emit`. Use the GCC probe in `tools/tep/tests/ffi.rs` after any
representation change. Headers order nested record definitions by value
dependency. Imported calls are unsafe. Exported wrappers translate C void and
narrow integer conventions. Native record parameters by value are rejected.

Strings and vectors use a pointer, length and capacity. A borrowed view is
a pointer and length. Boxes own one allocation. The compiler assigns drop
flags before code generation. Owners referenced by a live borrowed container
remain reachable for loan conflict checks. A destructor observing a stored
borrow counts as a use even if the name is otherwise dead. A shared field
loaded indirectly is reborrowed for at most the container's loan.

`library/core/prelude.tep` and `library/core/text.tep` are parsed by the
compiler. Most higher-level library facilities still use checked builtins.
The C helpers live in `runtime/host.c`, `alloc.inc` and `text.inc`. Core-only
archives omit these helpers. Their final link must provide any needed platform
symbols, including a nonreturning `tep_rt_panic` if panic paths remain.

## Tooling and invariants

The driver uses semver requirements and a sorted local graph. Changes to the
dependency table preserve TOML comments. Staging and rollback cover ordinary
write errors. A power failure between two renames can still require a lockfile
refresh. Frozen builds refuse drift. The driver repeats frontend checks and
caches completed native output by IR, profile, output kind, runtime and Clang
version. External library links bypass reuse. No distribution or persistent
per-function cache is implied.

The language server checks in-memory versions without publishing edits or
executing programs. The renderer escapes user text before writing standalone
HTML. See the [CLI notes](docs/tools/cli.md) for the implemented scope.
Keep the workspace's Rust unsafe-code prohibition, preserve source byte spans
and review each C pointer or allocation operation against the corresponding
tep invariant. Update all three project trackers with each verified milestone.

## Checked interpreter

`tep interpret` executes the elaborated graph in Rust. A frame gets its own
range of monotonically allocated storage IDs. Abstract references name a
storage ID and field or active-variant projections. Reads of noncopyable
values clear their slots. Separate heap IDs represent boxes, strings and
vectors, and are removed when their owning values are destroyed. A normal
entry-point return must balance logical allocations and releases.

Tests check observed user destructor order and deliberately corrupt the
cleanup plan to test the oracle. This is an execution check on the lowered
program. Both paths still rely on the same frontend and static loan analysis.
Logical allocation counters include empty owners and exclude interpreter
scratch buffers. UTF-8 byte images and selected text views are materialized
in the interpreter. Refer to the benchmark harness for native measurements.
The interpreter rejects unsupported operations with diagnostics and never
participates in native code generation.

## Abstraction checkpoint

The initial baseline was reproduced before editing. For the new measurements run
`python3 benchmarks/abstractions/run.py`. The [experiment](benchmarks/abstractions/README.md)
includes native control implementations and allocation counts.

### Borrow analysis and execution

An Origin has a referent path and a separate path inside the value carrying
the reference. Aggregation prefixes the latter with fields, variant payloads
or the conservative element index. Projection removes the matching prefix.
Whole and partial moves retire the transferred origins. Direct writes replace
the corresponding subtree. The signature region maps in `resolve/regions.rs`
are used at calls and checked against each return. Shared generic substitutions
are keyed by formal identity so two equal concrete reference types do not
silently acquire each other's provenance. Split halves carry distinct path
components under one exclusive loan. Native splitting emits a bounds guard
and two pointer-length pairs.

The interpreter recomputes future uses on the elaborated graph. While
executing a frame, it collects runtime permissions from live values and
retains caller permissions across calls. Each loan records a fresh identity,
a parent, a generation, an optional concrete interval and a source span.
Frame storage expires at End. Growth changes the backing generation even
if the logical ID is unchanged. Text and byte snapshots keep a connection
to the dynamic source where available. The test-only buffer limit enables
deterministic failure during simulated growth. The sanitizer script also
wraps realloc in an isolated native link and checks the returned item's drop.
The oracle follows ownership edges through box contents, vector elements,
record fields and active enum payloads. It limits a child's access to the
parent projection or slice interval, even after the opposite half of a
split expires. Element and range lookups create narrower permissions.
These checks share liveness, type data and lowering with the compiler.
Arbitrary borrowed indirections, complete view provenance and validation
of malformed graphs remain open.

### Specialization and calling conventions

Uniform impl parameters become method parameters. Trait methods have separate
keys per interface. The compiler installs abstract signatures for bounds,
resolves named associated types, and checks body obligations before concrete
rechecking. The instance worklist caches substitutions and carries call-site
labels through its bounded expansion.

Function items lower to typed pointer constants and indirect calls. A closure
body becomes a separate checked function. Its free bindings are classified
from MIR reads and borrows, then its projected uses are adjusted to receive
owned values or references. The environment uses ordinary aggregate storage,
move paths and field cleanup. Calls pass the projected fields and explicit
arguments to the lifted function. Noncapturing closures use function pointers.
Borrowed trait objects use a data pointer plus a pointer to an immutable table
in declaration order. The virtual instruction loads a method slot and passes
the data pointer as the concrete receiver. Inspect `examples/dispatch.tep`
with `tep build examples/dispatch.tep --emit ir`.

The prelude defines the two iterator interfaces. Custom loops check the
associated item relationship before lowering next and the Option branch.
Immediate adapter chains use per-stage locals and a single loop with cleanup
edges on skips, short circuit and exhaustion. Only collect allocates an output
vector. The core library now includes `outcomes.tep` and, when allocation is
enabled, `strings.tep`. Unused internal helper bodies are pruned after checking.

## 0.3.0-dev.1 development changes

### Borrowing and owned traversal

`borrowck/live.rs` retains direct field and variant prefixes with a witness
span for each live path. The fixed point uses may-liveness at joins. Index,
dereference and destructor boundaries stay conservative. `resolve/regions.rs`
recurses through supported aggregates and substitutes names at each level.
The interpreter walks active permissions through reference targets with
cycle detection. Projected move generations can invalidate an enclosing view
while preserving unrelated siblings. The checker and interpreter still share
MIR and liveness. Neither provides an independent soundness proof.

`IntoCursor` transfers the original vector allocation to a private local
marked as a cursor. Only the backend uses its former capacity word as a
consumed count. The allocation base and original length remain unchanged.
`CursorNext` loads one item and advances the cursor before user code runs.
The cursor never escapes into a general Vec operation. Cleanup walks the
remaining suffix and frees the original base. The interpreter represents
consumption with empty slots and a separate cursor map. See
`check/iterate.rs`, `check/flow.rs`, `interpreter/memory.rs` and
`tep_llvm/src/emit/{alloc,cleanup}.rs`. Stored chains lower to an inferred
private aggregate of the source and evaluated stage arguments. The terminal
moves those fields back into fused lowering.

### Library and host boundary

The driver in `tools/tep/src/modules.rs` resolves module imports into source
snapshots with distinct IDs. Only bundled files receive privileged receiver
implementations and internal host aliases. Resolution keeps generic parameters
lexically scoped and records package identities for implementation ownership.
Collections use ordinary checked tep. Their allocation strategy and invariants
are in [collections](docs/systems/collections.md).

`check/host.rs` selects fixed signatures for hosted operations.
`tep_llvm/src/emit/runtime.rs` lowers slices as a pointer and count.
A C function borrows these spans for one call. It returns an errno and writes
an owned success value through a zero-initialized output slot. Partial results
are released in C before returning an error. Process capture uses a private
tuple of u64 and two TepBuffers, tied to the current x86-64 layout.
`runtime/io.inc`, `process.inc` and `net.inc` contain OS-specific code.
The generated main registers argv for the lifetime of a hosted executable
when needed. It maps a failed Result entry to stderr and status 1.
File and socket descriptors are private fields of noncopyable tep owners
with Drop. A writer must explicitly flush to observe a pending error.
These are private runtime contracts and can change.

### Packages and validation

Workspace locks are per member. Native reuse requires a matching
artifact receipt including graph identity, IR, profile and toolchain.
See [validation](docs/project/validation.md).

## 0.3.0-dev.2 development changes

### Independent oracle, coherence, regions, and `Box[dyn Trait]`

`compiler/tep_compiler/src/interpreter/loans.rs` now mints and checks dynamic
permissions strictly forward during execution (including every loop trip),
removing the interpreter's dependence on static backward liveness. Twenty
tests in `compiler/tep_compiler/tests/oracle.rs` corrupt checked MIR to verify
that the oracle catches invalid drops, permissions, virtual signatures, and
aliasing writes independently.

`compiler/tep_compiler/src/traits.rs` tracks implementations through `ImplDef`
records with overlap/coherence checks and projection resolution.
`compiler/tep_compiler/src/resolve/regions.rs` extends named-region
substitution through nested records, enums, and `impl` blocks. Owned trait
objects (`Box[dyn Trait]`) share the immutable vtable format with borrowed
`&dyn Trait` objects; `compiler/tep_llvm/src/emit/mod.rs` places the concrete
drop glue pointer at vtable slot 0 (`ptr {drop_fn}`) so dropping a boxed trait
object dispatches cleanly without knowing the erased concrete type.
`compiler/tep_compiler/src/ffi.rs` permits nested raw pointers up to depth 16
and emits `const`-correct pointer-to-pointer spellings in generated C headers
(used by `taskapi` for `sqlite3 **` handles).

### Collections, iterators, and pure-tep calendar time

`library/alloc/vec.tep` exposes nominal `VecIntoIter[T]` and escaping adapter
types (`Map`, `Filter`, `FilterMap`, `Take`, `Skip`, `SkipWhile`, `TakeWhile`,
`Enumerate`, `Inspect`, `Chain`, `Zip`, `Rev`, `StepBy`, `Flatten`, `FlatMap`,
`Copied`), plus iterative bottom-up stable merge sort (SymMerge), introsort
(insertion sort <= 16 with iterative heapsort fallback), `binary_search`,
`partition_point`, `dedup`, `drain`, and `extend_from_slice`.

`library/alloc/collections.tep` replaces separate-chaining buckets with a flat
open-addressing `HashMap[K, V]` / `HashSet[T]` using `Slot[K, V]`, SplitMix64
`mix_hash`, 0.75 load factor, and backward-shift deletion, plus an `Entry` API
and single-allocation preflight on rehash (`FAIL_AT=2` in `scripts/sanitize.sh`).
`library/std/time.tep` implements pure-tep Gregorian calendar arithmetic using
Howard Hinnant's formulas (`Date`, `Time`, `DateTime`, `Timestamp`, `UtcOffset`)
with strict ISO 8601 parsing and formatting.

### Runtime I/O, bounded capture, HTTP/1.1, and lazy OpenSSL TLS

`runtime/process.inc` captures child stdout and stderr using nonblocking
`pipe2(O_CLOEXEC | O_NONBLOCK)` and `poll(2)` with configurable byte limits and
deadlines instead of unbounded temporary files, and exposes `Child` handles
(`spawn`, `try_wait`, `wait`, `wait_timeout`, `kill`). `library/std/http.tep`
adds strict header validation, smuggling checks, `Limits`, `Url`, `Router`,
`Response`, and `Client`, while keeping `parse_request` and `respond`.

`runtime/tls.inc` and `library/std/tls.tep` provide TLS 1.2+ by lazily loading
OpenSSL 4.1.1-compatible `libssl` and `libcrypto` via `dlopen`/`dlsym` (no
`-lssl`/`-lcrypto` link dependency on binaries that do not use TLS). It never
calls `dlclose` so ASan/LSan symbolization remains intact, and client contexts
always enforce `SSL_VERIFY_PEER` with hostname or IP verification.

### Incremental caching, cross-package LSP, docs, and `taskapi`

`tools/tep/src/cache.rs` stores receipted pre-frontend BLAKE3 fingerprints
keyed by compiler version, host object digest, Clang version, dependency graph,
profile, emit kind, target paths, and source file digests, allowing unchanged
project builds to skip parsing, checking, IR emission, and Clang entirely.
`tools/tep/src/lsp/index.rs` builds a read-only checked workspace index
powering cross-file and cross-package `definition`, `hover`, `references`,
`workspace/symbol`, `prepareRename`, and dot completion. `tools/tep/src/doc.rs`
adds submodule docs, source links, trait impl listings, virtual workspace index
pages, and executable `tep test --doc` examples. The ninth application package,
`examples/apps/taskapi`, links `libsqlite3` via `@link("sqlite3")` and runs
through `scripts/apps.py` in both `--release` and `--sanitize` (with `-lsqlite3`).

## 0.4.0-dev.1 implementation notes

### Safety boundaries

The checker infers structural `Send`, `Sync` and `'static` in
`compiler/tep_compiler/src/concurrency.rs`. Each query has a depth and visit
budget, an active set for cycles and a memo table. A user declaration with the
same name as a library handle must use ordinary field layout, drop and marker
rules. The compiler checks the defining file before assigning runtime behavior.

`check/thread.rs` and the generic bounds checker validate both the callable and
its output. The borrow checker checks scoped captures at the caller, before a
library specialization can hide them behind function inputs. Scoped handles
carry the scope loan and capture origins. Their destructor joins and drops any
unclaimed result. The scope retains a registry for final cleanup. A failed
native spawn leaves the environment owned by the caller, including failures
before the first allocation. The generated error path drops the captures.
A successful spawn transfers ownership to the trampoline.

Lock guards and semaphore permits retain the native allocation. An async
lock future acquires a reference before its first poll and transfers it to
the guard when ready. Cancellation unlinks the waiter or releases an already
granted lock. The last reference destroys the payload. Select registrations
retain the channel allocation independently of sender and receiver counts.
The last one-shot endpoint drops any unread payload outside the channel mutex.

### Futures, scheduling and parallel work

The frontend produces async declarations and prefix await expressions.
`check/calls.rs` records borrowed argument types before loan analysis. The
frame keeps all argument origins until it is consumed, including when the
eventual output contains no references. `async_lower.rs` analyzes reachable
suspension points and drop liveness and propagates future traits to a fixed
point after specialization. It checks conversion to a uniform future and task
spawn against the final metadata.

The LLVM emitter in `emit/async_sm.rs` allocates a fixed-address frame with a
resume state, parameters, locals and drop flags. The private handle contains
state and vtable pointers. Slot zero drops initialized state and frees the
frame. Slot one polls with a context and output address. A pending poll
returns zero. A ready poll writes its result and returns one. The MIR
interpreter tracks future ownership and drives pure async bodies sequentially.
It supplies no race oracle for pthreads, epoll or concurrent scheduling.

The C implementation remains behind the hosted boundary in `runtime/host.c`.
`thread.inc`, `sync.inc` and `channel.inc` implement POSIX operations, atomics
and queued transfers. `async.inc` owns ready queues, reference-counted wakers,
a monotonic timer heap, eventfd and epoll. The runtime handle stays on one
thread because a current-thread runtime can own non-transferable local tasks.
The multithreaded executor can schedule transferable tasks on up to 64 workers.
`async_io.inc` retains descriptors with `F_DUPFD_CLOEXEC` for socket operations
and blocking file jobs. A pending close owns its original descriptor even if
cancelled before polling. TLS operations retain registered OpenSSL objects.
The blocking worker pool also supports DNS and process operations.

`check/parallel.rs` checks pipeline stages and capture requirements, and
`emit/par.rs` builds native worker callbacks. `par.inc` provides work-stealing
deques, fork-join, disjoint chunks and parallel merge sort. Hosted objects
use separate function and data sections. Linker garbage collection keeps
unused async functions out of synchronous executables. Core-only builds
do not require any POSIX services. Workspace Rust still forbids unsafe code.

### Integration

The package driver discovers imported submodule tests and checks single-file
build receipts before running the frontend. See [validation](docs/project/validation.md)
for the repeatable test commands. The [SQLite service](examples/apps/taskapi/README.md)
uses one acceptor, four HTTP workers and an owner thread for all database work.
A bounded channel and one-shot replies keep SQLite pointers and transactions
on that thread. The model also works with an in-memory database. Serialization
of routing and database work limits request throughput.
