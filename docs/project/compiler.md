# Compiler architecture and implementation plan

[Handbook](../../README.md) · [Grammar](../reference/grammar.md) · [Validation](validation.md) · [Milestones](roadmap.md)

The proposed first compiler is a native ahead-of-time toolchain. Use a memory-safe implementation language for the initial frontend, with Rust as the working choice. Keep backend-specific details behind a lowering interface. Start with LLVM for optimized native output and a small interpreter for checked intermediate code. Both choices are proposals subject to a build-time and maintenance experiment. Self-hosting is a later decision.

## Current implementation

The Rust workspace implements the frontend, typed control flow, checked
interpreter, LLVM emitter and driver. The design below retains the broader
plan. The [implementation notes](../../IMPLEMENTATION.md) distinguish
shipped paths. In dev.5, library method identity and concrete types flow
from resolution through specialization. The emitter uses them for native
integer sorting. A separate MIR use analysis confines short formatting
buffers to a frame only when the owner, capacity and destruction cannot
escape. See [proofs and fallbacks](../performance/ALGORITHMS.md).

Dev.6 uses the analyzed suspension points to reduce frame storage and
inline eligible child futures, preserves per-operation atomic ordering in
LLVM, and specializes parallel primitives with known integer semantics.
See [storage and runtime contracts](../../IMPLEMENTATION.md#090-dev6--suspension-sharing-and-io)
and the [measurement record](../performance/DEV6.md).

## End-to-end pipeline

```text
source + manifest + target
    |
    v
package graph --> module graph --> tokens and layout --> syntax tree
                                                            |
                                         resolved declarations and bodies
                                                            |
                                             typed high-level representation
                                                            |
                                   control-flow graph with explicit places
                                                            |
                           moves, loans, regions, drops and validity checks
                                                            |
                                     checked intermediate representation
                                            /                       \
                                reference interpreter          specialization
                                                                     |
                                                        target layout and ABI
                                                                     |
                                                        backend IR and objects
                                                                     |
                                                         linker and artifacts
```

Errors stop executable production. A failed body should still supply enough structured information to the editor to inspect independent definitions. No optimization or backend choice may change whether a source program is accepted.

## Frontend units

| Unit | Input | Output and invariant |
| --- | --- | --- |
| Source database | File bytes and revision | Immutable snapshots with stable byte spans and line maps |
| Lexer | Snapshot | Token kinds, raw spellings, comments, literal data and indentation transitions |
| Parser | Tokens | Lossless syntax tree with recoverable missing nodes |
| Declaration collector | Module tree | Item IDs, visibility and unresolved signatures |
| Resolver | Imports and item scopes | Every name tied to one declaration or an error node |
| Type checker | Resolved bodies | Typed expressions, receiver adjustments and trait obligations |
| Pattern checker | Typed patterns | Coverage witnesses and ordered tests independent of code generation |
| Flow builder | Typed bodies | Basic blocks, places, uses, exits and source origins |

Use recursive descent for items and statements and a binding-power parser for expressions. Keep comments and literal spelling for the formatter. Assign stable declaration identities from package, module and declaration paths. Store lexical locals in body-local arenas to avoid invalidating unrelated files after a single edit.

Signatures are collected before checking bodies. Type checking uses unification with occurs checks, deferred numeric defaulting and an explicit worklist for trait obligations. Preserve the source reason for every constraint. An error type can absorb follow-on errors during editing but cannot enter a successful compilation unit.

### Pattern lowering

Represent a match as an ordered matrix of constructors and guard predicates. Find missing constructors and recursively report uncovered fields. Ignore guards when proving coverage. After checking, build a decision tree that shares pure shape tests but preserves source order for guards. Do not move a payload until its guard has succeeded. Projecting an inactive payload is invalid even if optimized machine code would ignore its value.

## Flow representation

Each function has typed locals, places, statements, blocks and terminators. A place has a base local and zero or more projections such as field, dereference, index or active enum variant. Operands distinguish `Copy`, `Move` and constants. A loan records a place, access mode, origin span and region variable.

Lower short-circuit logic, loops, guards and `?` into explicit branches. Calls and checks have explicit successor edges. A panic edge terminates without running ordinary cleanup. A failure propagated by `?` uses an ordinary return edge with cleanup.

```tep
fn read_count(text: &str) -> Result[u32, ParseIntError]:
    let n = text.parse_u32()?
    return Ok(n)
```

Assume `ParseIntError` is imported from `core.num`. A simplified control-flow representation follows.

```text
entry:
    tmp = call parse_u32(copy text)
    switch tag(tmp) -> Ok: success, Err: failure
success:
    n = copy tmp.Ok.0
    result = construct Ok(copy n)
    goto return
failure:
    cause = move tmp.Err.0
    result = construct Err(move cause)
    goto return
return:
    cleanup remaining initialized locals
    return move result
```

The actual representation must preserve source spans for the question mark, call and return. It must distinguish an already moved payload from a still-live field. No hidden exception machinery is needed.

## Ownership analysis

1. **Build move paths.** Create a tree of trackable fields for each owned local. Treat indexed sequences conservatively as one move path. Keep a separate overlap relation for references and dereferences.
2. **Compute initialization.** Forward dataflow intersects definitely initialized paths at joins and unions possibly initialized paths. Transfer moves, assignments and destruction. Iterate loop edges until stable. Reject reads outside the definite set.
3. **Gather loans and origins.** Insert explicit shared and exclusive borrow operations, receiver adjustments, reborrows and temporary lifetime extensions. Associate returned references with signature constraints.
4. **Solve regions.** Seed live points from reference uses, including destructors. Propagate through assignments, function results, aggregates, captures and outlives constraints. Check the region fits the owner's storage and permitted access. Handle reborrows as children of active permissions.
5. **Check conflicts.** At each program point compare new reads, writes, moves and borrows against overlapping live loans. Distinguish access through a valid child loan from an unrelated path. Track the path to a future use for diagnostics.
6. **Elaborate cleanup.** Generate cleanup blocks for normal exits. Insert conditional drop flags only where a value might be initialized on some incoming paths. Track partially constructed fields separately from completed aggregates.
7. **Verify.** Recheck that all reads have a valid owner, no cleanup duplicates a move, every ordinary exit accounts for remaining initialized owners and every unsafe operation has source authorization.

A conservative implementation may reject some valid programs during development. Every such rejection needs a tracked example. Conformance requires accepting programs explicitly guaranteed by the language reference. Reducing false positives must never turn an unresolved lifetime proof into acceptance.

## Generic code and ABI lowering

Type-check generic bodies without assuming future concrete callers. Record normalized obligations and required implementation metadata in the package interface. For a final artifact, traverse reachable roots and instantiate concrete substitutions. Deduplicate by definition identity and canonical type arguments. Detect recursive instantiation that grows the type indefinitely and report its chain.

Compute object layout with the selected target data model. Cache layout by target and normalized type. Reject recursive layouts without indirection, integer size overflow and unsupported foreign classifications. Generate dynamic dispatch tables only for required trait objects. Treat each native interface as toolchain-private. Emit a C header only for validated exported declarations.

The backend receives explicit integer overflow behavior, signedness, alignment, valid branch conditions, calling conventions and cleanup. Do not attach optimizer assumptions about pointer uniqueness or numeric overflow unless the source semantics justify them for that exact operation. Target-independent checked arithmetic may become a machine instruction and conditional branch, or disappear after a proof.

### Early optimization order

1. Constant fold defined operations, keeping the correct failure path for an invalid runtime operation.
2. Remove unreachable blocks and unused pure values, preserving destructor effects and evaluation order.
3. Simplify enum tests and inline small generic functions under a code-size budget.
4. Eliminate redundant slice checks using proven loop bounds and dominating checks.
5. Compare generated assembly and linked artifact size before enabling further transforms by default.

Measure checking, specialization, optimization and linking separately. A faster executable can come with unacceptable incremental compile cost. [Validation](validation.md) defines the comparison workloads.

## Runtime and packaging boundary

`core` supplies primitive contracts and minimal compiler helper symbols. `alloc` adds an allocator interface. `std` adds entry adaptation, environment handling, I/O and supported thread primitives. The compiler emits required runtime capabilities in artifact metadata. The linker driver verifies that a matching provider exists exactly once.

Separate the build driver, package resolver, frontend database, checked interpreter, native backend, library sources, formatter, document generator, language server and test harness into independently testable components. The compiler should accept a fully resolved graph without network access. The package tool should resolve a graph without loading the code generator.

## Bootstrap strategy

Begin with a pinned external compiler and backend, then compile small tep fixtures and a subset of the standard library. Keep an interpreter-based oracle for the stable subset. Add a second target only after the first passes ABI and cleanup tests. Document all host prerequisites and record toolchain identities with artifacts.

A later self-hosting experiment must build a second-generation compiler, rebuild with that compiler, compare outputs under normalized inputs and run the full conformance suite. Self-hosting is not required to validate the language or release the first usable compiler.
