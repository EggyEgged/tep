# Changelog

## Unreleased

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
