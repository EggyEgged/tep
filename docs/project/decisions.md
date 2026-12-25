# Decision log and open questions

[Handbook](../../README.md) · [Design brief](design.md) · [Roadmap](roadmap.md)

A **draft choice** supplies one rule for writing examples and building prototypes. A **candidate** is illustrative and cannot be assumed by portable code. An **open issue** needs evidence before the specified gate. No entry is stable yet.

## Draft choices

| ID | Choice | Rationale and consequence |
| --- | --- | --- |
| D01 | Indented suites after a colon | Keeps the common path short. Layout becomes part of parsing and diagnostics. |
| D02 | `fn`, `let`, `var` and explicit returns | A reader can distinguish binding, assignment and exit. Some programs need more lines. |
| D03 | Static signatures with inferred locals | Enables separate checking and useful generated documentation. Ambiguous literals require annotations. |
| D04 | Move by default with structural copy eligibility | Prevents accidental deep copies. Moving an owner requires learning when to borrow it. |
| D05 | Shared `&` and exclusive `&mut` with nonlexical loan endings | Expresses access in the type system. The compiler must explain future uses and scope cleanup separately. |
| D06 | Require named lifetimes only for ambiguous relations and borrowed fields | Most helpers stay concise. Interfaces that retain views must spell out their source. |
| D07 | Explicit `Option`, `Result` and exact-error `?` | Failure is visible in signatures. Error translation sometimes needs an extra call. |
| D08 | Abort on panic | Small runtime and clear foreign boundary. Cleanup and recovery must use ordinary results. |
| D09 | Checked arithmetic across profiles | Development and shipping behavior agree. Measure remaining checks and provide explicit wrapping operations. |
| D10 | Static generic dispatch by default, explicit `dyn` | Common code can specialize. Watch code size, compile time and interface metadata. |
| D11 | UTF-8 views and owned strings with byte lengths | Works well with byte-oriented systems. Scalar and grapheme counts need different operations. |
| D12 | C as the first stable external ABI | Supports incremental integration. Restricts the usable boundary types and requires per-target tests. |
| D13 | Core, allocation and hosted layers | Freestanding builds can omit unwanted services. Every library operation needs a layer classification. |
| D14 | One driver, deterministic manifests and explicit lock updates | Makes build inputs reviewable. The driver must coordinate caches, workspaces and dependency identities. |
| D15 | No arbitrary package build scripts in edition 1 | Keeps the build graph inspectable. Native or generated sources may require an external preparation step. |
| D16 | ASCII identifiers for the first grammar | Simplifies early lexical tooling. Review accessibility and internationalization before stabilization. |
| D17 | File-local templates and fixed compiler derives | Typed syntax fragments and fresh identifiers keep expansion inspectable. Derives can use declaration structure before signature resolution. |
| D18 | Closed defaults and explicit labels | Evaluate supplied arguments in written order. Construct omitted owners afresh so calls cannot share a mutable default. |
| D19 | Map an Option with `.?`, propagate with `?` | Keeps the existing meaning of `value?.field`. A lazy `??` produces a payload without introducing null. |
| D20 | One trait argument tuple per receiver | Normalizing to associated types retains the existing coherence rules. Overloads selected only by trait arguments remain excluded. |
| D21 | Explicit allocation for dynamic builders | Vector comprehensions and rest parameters use the allocation layer. Fixed arrays and compile-time queries remain available on core-only targets. |

## Open issues with decision gates

### Q01 · How much borrowing complexity is visible in everyday code?

**Gate M3.** Try ten small ports covering parsing, linked data, vector mutation, graph traversal and borrowed return values. Count temporary bindings, explicit lifetime parameters and cases rejected despite a clear safety argument. Evaluate a two-phase method borrow and constant-index disjointness separately. Until a change is adopted, receiver loans start before arguments and all indexed paths overlap.

### Q02 · Which alias guarantees can the backend use?

**Gate M6.** Specify how raw pointers interact with reborrowing, interior mutation, pointer round trips and invalidation. Compare candidate models on small examples with observable outcomes. Validate each unsafe library implementation against the chosen model. Until then, omit aggressive alias annotations and keep address reconstruction unavailable.

### Q03 · How should users express fallible allocation?

**Gate M4.** Compare returning the input on failure with borrowing an insertion slot. Test nested collection construction and recovery under a failing allocator. The working API returns the item on an unsuccessful `try_push`. Infallible convenience operations panic. Resolve zero-sized capacity and allocator identity tests before freezing the API.

### Q04 · How can scoped worker lifetimes be represented?

**Gate M7 for inclusion.** A worker may borrow its caller only when the scope reliably joins all workers. Investigate a higher-ranked callback type and a dedicated library primitive. Require a proof covering forgotten handles, nested scopes and cancellation of worker creation. If unresolved, ship owned workers only.

### Q05 · Which backend should the first release support?

**Gate M2.** Compare clean build cost, incremental latency, debug information, cross-target coverage, checked arithmetic lowering and integration maintenance. Prototype a tiny native path and a checked interpreter. LLVM and a Rust implementation are working choices. Avoid exposing backend flags as language semantics.

### Q06 · How far should constant evaluation go?

**Gate M4 for initial restrictions.** Compile representative buffer layouts, enum tables and bounded numerical expressions. Measure where primitive constants force duplicated source. General compile-time functions, const generics and metaprogramming remain later work until termination, resource accounting and diagnostics are defined.

### Q07 · Can package features stay additive?

**Gate M7.** Resolve a diamond graph with default features disabled on one edge, two incompatible major versions and a native library shared by two packages. Confirm deterministic results and explain every activated feature. Require separate package identities when a feature would alter an existing ABI.

### Q08 · What does a credible replacement claim require?

**Gate M8.** Select representative projects with existing C and Rust implementations. Determine portability, ecosystem, performance, observability and maintenance requirements before porting. Report failures and retained shims as well as successful replacements. Avoid an unqualified claim while targets or workloads remain untested.

### Q09 · How much of the library must be stable?

**Gate M5 for preview, M8 for release.** Inventory the operations used by the complete guides, ABI tests and migration pilots. Mark every module stable, experimental or deferred. Review behavior on targets without filesystems, threads, atomic pointers or a general allocator. A documented example must identify any capability outside its stated baseline.

## Proposing a change

Create a Markdown proposal with a short descriptive title and an identifier. A proposal should contain the following sections.

1. **Problem** — describe a real program and its current behavior.
2. **Example** — show the smallest successful and rejected forms.
3. **Semantics** — give grammar changes, typing rules, evaluation order, moves, lifetime effects and cleanup.
4. **Interactions** — cover traits, diagnostics, constant evaluation, C boundaries, concurrency and library layers where relevant.
5. **Cost** — estimate runtime work, allocations, code size, compile time and implementation complexity.
6. **Alternatives** — apply the same user stories and measurements to each option.
7. **Validation** — identify fixtures, expected outcomes and what evidence would disprove the proposal.
8. **Compatibility** — describe necessary migration, edition and tooling changes.
9. **Disposition** — record status, rationale, outstanding risks and the next gate.

When adopting a decision, update the owning reference page, at least one example, the relevant diagnostics and the validation matrix together. Keep old decisions linked to their replacements. A design change is incomplete while the tutorial still teaches the superseded rule.

## Prototype choices · 2026-12-23

These choices scope the current implementation. The draft contracts above remain the design target.

| Area | Implementation and reason | Revisit when |
| --- | --- | --- |
| Frontend | Share the parser, source offsets and tokens between the compiler, formatter and editor. Keep the checked declaration table and typed local graph together while one backend consumes them. | Cross-module incremental checking requires a persistent high-level representation. |
| Native output | Emit LLVM IR directly and use the host Clang driver. LLVM tools are required at build time. | A second target needs a different ABI, toolchain or data layout. |
| Layout | Use declaration order, native alignment and one slot per enum payload. Give named types and aliases layout queries. Require explicit C representation for foreign record pointers. | Compare alternative enum layouts and test by-value ABI classification. |
| Ownership | Reject indirect stores of borrowed values and complex signature lifetimes until the checker can retain separate origins. Require whole-value initialization after moving an object with a destructor. | Field-sensitive regions and independently checked drop traces are available. |
| Libraries | Keep the prelude and unsigned text parser in tep. Lower buffer operations, UTF-8 traversal and host I/O through narrow compiler and runtime interfaces. | Generic implementations, closures and fallible resources can express more library code in tep. |
| Packages | Resolve the complete local graph and stage updates before replacing files. Reuse exact native artifacts and relink externally linked programs when the selected library cannot be fingerprinted. | Dependency interface caching and a registry are implemented. |
