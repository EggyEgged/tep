# Release plan

[Handbook](../../README.md) · [Decisions](decisions.md) · [Validation](validation.md)

The experimental compiler runs the M2 native path and exercises parts of M3 through M7. See the [implementation tracker](../../PROGRESS.md) for measured results and open gates. Milestones describe dependencies and exit criteria, with no promised dates. A subset compiler must diagnose unsupported syntax explicitly. It must never accept an unsupported safety feature by ignoring it.

## Current development track

Version 0.8.0-dev.1 exercises the ecosystem preview on Linux x86-64.
See the [checkpoint report](../../PROGRESS.md#08-checkpoint) for the
evidence and remaining portability work. Version 0.9 is the optimization
milestone. The [compiler](../performance/DEV2.md), [native code](../performance/DEV3.md),
[runtime](../performance/DEV4.md), [algorithm](../performance/DEV5.md) and
[concurrency](../performance/DEV6.md) studies now cover seven tep revisions.
The [remaining plan](../performance/OPTIMIZATION_PLAN.md) prioritizes
deployment and footprint in dev.7 and independent competitive validation
in dev.8.
Preserve each compiler baseline and retain the correctness,
sanitizer, editor and cross-target suites as regression gates.
The M numbers below identify engineering gates independently of version
numbers.

## Milestone overview

| Stage | Demonstrable result | Critical dependency |
| --- | --- | --- |
| M0 · Design corpus | Linked specification and disagreements cataloged | None |
| M1 · Frontend | Parse and format representative files | Layout and grammar |
| M2 · Executable scalar subset | One source file becomes a native executable | Typed control flow and first backend |
| M3 · Safe data | Owned records, enums, slices and borrow diagnostics | Move and region analysis |
| M4 · General abstractions | Generic library and typed error propagation | Traits, specialization and drop elaboration |
| M5 · Developer preview | Build and test the report tool from a package | Allocator, hosted I/O and project driver |
| M6 · Systems preview | Replace a C routine and link a core-only image | Layout, unsafe contracts and target support |
| M7 · Ecosystem preview | Multi-package builds and owned concurrency | Resolver, thread model and tooling |
| M8 · Release candidate | Published conformance and workload evidence | Stabilized contracts and independent reviews |
| 1.0 · Supported release | Versioned language, tools, library and target policy | All blocking gates cleared |

## M0 · Resolve specification risks

- Walk every complete guide program through name resolution, inference and ownership on paper. Mark fragments, candidate capabilities and negative cases explicitly.
- Review layout tokenization, string interpolation, operator grouping, lifetime elision and method lookup. Add distinguishing cases where alternative readings are plausible.
- Define the supported subset matrix and select the first host, implementation language and backend after a minimal experiment in a separate implementation phase.
- Define a change proposal process and list decisions that can invalidate the unsafe or concurrency model.

**Exit gate** · A reviewer can derive expected behavior for the seed fixtures. Remaining questions have a named decision point and an explicit restriction until settled. This documentation draft supplies the starting material. Independent review remains pending.

## M1 · Parse before generating code

Implement source snapshots, lossless lexing, indentation, recursive descent parsing, expression precedence, recovery and a tree printer. Generate test trees for all handbook syntax forms. Build formatting from the same source representation and maintain original byte positions for diagnostics.

**Exit gate** · Accept well-formed syntax fixtures. Reject invalid delimiters, layout and malformed literals without crashes. Formatting twice yields identical text with unchanged normalized syntax. Preserve all comments.

## M2 · Make the smallest native path work

Implement unit, booleans, a small set of integers, static text, direct functions, locals, control flow, integer ranges and checked arithmetic. Lower to explicit blocks. Provide a checked interpreter, one target backend, a minimal host entry adapter and one-file `check`, `build` and `run`.

**Exit gate** · Compile the first hello program, a branch, a loop and a recursive function. Check the first arithmetic boundary cases across the interpreter and native profiles. Verify child exit status, diagnostic locations and failed-build behavior. No unsafe or heap-backed user operations yet.

## M3 · Put ownership on the critical path

Add records, tuples, fixed arrays, enums, pattern coverage, partial moves, exclusive and shared references, slices, lifetime signatures, drop order and borrow-aware control flow. Begin with concrete types and compiler-owned test resources. Introduce user destruction only after ordinary cleanup is deterministic.

**Exit gate** · Run the state machine, fixed-array traversal and concrete enum fixtures. Reject escaping references, access after moves and overlapping loans. Demonstrate the cleanup log from [validation](validation.md), including early returns. Do not proceed to a public owning-container API with unresolved aliasing defects.

## M4 · Build reusable abstractions

Add parameterized types, bounds, coherence, projections, static specialization, closures, iteration, `Option`, `Result` and `?`. Implement the first allocation-backed types behind an audited internal primitive layer. Validate dynamic trait objects separately. Expand the interpreter to track allocation ownership.

**Exit gate** · Run the handbook's opening example and borrowed decoder. Establish that iterator traversal over a slice introduces no allocation. Reject ambiguous bounds and invalid generic bodies even when unused. Test failed allocations and partial construction.

## M5 · Developer preview

Add package roots, visibility, inline and integration tests, local path dependencies, diagnostic JSON, formatting, a basic language server, documentation generation, UTF-8 parsing, host files and streams. Stabilize a preview manifest and one target's toolchain distribution.

**Exit gate** · A clean environment can run the score-reporting guide using the documented commands and reproduce its output and failures. A private function edit invalidates only the expected checks. Crashing tests do not suppress later test results. Publish a list of unsupported features.

## M6 · Systems preview

Expose reviewed raw operations and foreign declarations. Produce a static library, generated C header and layout probes. Provide a target descriptor, a core-only library build, a minimal platform integration and an inspectable link map. Add a second data model to expose pointer-width assumptions.

**Exit gate** · An unchanged C harness calls the exported routine and passes its boundary cases. A tep caller invokes a C library through a safe wrapper. The switch runs in a hosted harness and a freestanding environment without allocation symbols. Resolve the raw access model before stabilizing unsafe APIs.

## M7 · Ecosystem preview

Implement deterministic resolution, workspaces, immutable package artifacts, lockfiles, frozen builds and dependency explanations. Validate using a controlled local index before operating a public service. Complete the planned collection library, owned threads, channels, mutexes, atomic subset and package-aware editor features.

**Exit gate** · Repeat a frozen build with a populated cache and no network. Demonstrate conflict explanations, a safe dependency upgrade and a rollback. Verify thread transfer rejection and run the scheduler suite. Keep scoped threads experimental unless the lifetime design has passed review.

## M8 and 1.0 · Stabilization

Freeze syntax and public contracts for a candidate. Run every complete manual example, the negative fixture suite and the ABI matrix. Publish versioned benchmark data and at least one C and one Rust migration report. Ask reviewers outside the implementation team to inspect unsafe primitives, cleanup, generic soundness, packaging behavior and documentation accuracy.

Block release on safe-code memory unsoundness, silent miscompilation, unreported ABI mismatches, dependency substitutions, broken frozen builds, driver data loss or a missing mandatory target test. Track lower-severity defects with reproducible examples and documented workarounds.

### Target policy

| Level | Requirement |
| --- | --- |
| Supported host | Build tools, compiler, libraries, editor integration and complete CI on every release |
| Supported deployment target | Cross-build, link, run representative programs and verify ABI on a runner |
| Experimental target | May build, restrictions documented, no stable support promise |

First proposed host is x86-64 Linux. AArch64 Linux and a 32-bit freestanding target provide follow-up coverage. macOS and Windows require their own distribution, linking, path and ABI work before promotion. No target currently has supported status.

### After stabilization

Maintain a public compatibility ledger for source, library, manifest, lockfile and diagnostic protocol changes. Keep the native object ABI rebuildable with each toolchain. Use editions for coordinated source changes and provide migration diagnostics. Prioritize measured gaps in real ports. Async, richer compile-time evaluation, self-hosting and wider platform support compete for future milestones on their own evidence.
