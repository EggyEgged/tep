# Design brief

[Handbook](../../README.md) · [Decisions](decisions.md) · [Release gates](roadmap.md)

## The job

Someone writing a little utility should be able to run a single file without setting up a project. Someone shipping a parser inside a larger application should be able to reuse its parsing loop with caller-owned storage, no operating system and no allocator. Someone reviewing that loop should be able to find every place where unchecked operations can occur.

The design borrows the short edit cycle, indentation and collection literals familiar to Python users, the small surface and straightforward functions familiar to Lua users, and the ownership, sum types and generic abstraction expected by Rust users. It targets the jobs for which teams choose C or Rust, including libraries, tools, services and firmware.

### One algorithm, three callers

```tep
pub fn count_byte(data: &[u8], wanted: u8) -> usize:
    var hits: usize = 0
    for byte in data:
        if *byte == wanted:
            hits += 1
    return hits
```

A file reader lends a vector. A firmware driver lends its initialized buffer. A C adapter validates its pointer contract and constructs a slice. All three call this function. Its result is bounded by the slice length. There is no copy of the input, allocation or retained reference. A first optimizer experiment should determine whether the generated code exploits those facts.

## Priorities when goals conflict

1. **Preserve soundness in safe code.** Bad input may yield a typed failure or a specified panic. Safe programs must never need the programmer to prevent an invalid dereference or data race.
2. **Keep behavior local.** A call has one target after type checking, arguments evaluate in order, and a value leaving scope has a defined cleanup order. A reader can follow ownership from the signatures.
3. **Make the common path short.** Infer local types, supply a small prelude, allow one-file execution and avoid mandatory class hierarchies or project metadata.
4. **Expose costs that matter.** Borrowing, cloning, heap ownership, dynamic dispatch, synchronization and conversion have visible spellings or named library contracts. Optimizers may remove costs while preserving behavior.
5. **Pay for target services selectively.** A pure computation should link without a collector, event loop, thread system, allocator or filesystem.
6. **Prefer one portable toolchain workflow.** Building, formatting, testing, documenting and resolving dependencies share project discovery and target selection.

Concise syntax loses to clear ownership when a call would otherwise hide a deep copy. A faster lowering loses to a defined overflow check unless the compiler proves it redundant. A convenience function can allocate in the hosted library if its contract says so.

## User stories and evidence

| User | Representative task | What counts as success |
| --- | --- | --- |
| First-time programmer | Read scores and summarize them | One file, one command, a useful diagnostic on a missing case |
| Library author | Publish a generic bounded queue | Private representation, documented costs, tests, usable generated API docs |
| Systems engineer | Replace a byte-processing C function | Unchanged C caller, binary layout probes, equivalent results on valid inputs |
| Rust team | Port an enum-driven parser | Preserve exhaustive handling and borrowed input without unsafe code |
| Firmware developer | Run a state machine without a heap | Link map shows only selected facilities, measured stack budget |
| Maintainer | Upgrade one dependency | Reviewable lockfile difference and a reproducible frozen build |

The [validation plan](validation.md) gives experiments. A design can satisfy a paper example and still fail a usability test.

## What “simple” means here

The learning sequence matters. A first program needs functions, bindings, literals, calls and indentation. Loops over ranges introduce values. A second pass introduces shared views. Mutation needs one more concept, an exclusive view. Explicit lifetime names first appear when several input views could supply one output. Raw pointer contracts are confined to systems work.

The compiler must teach these steps in that order where possible. For example, a moved value diagnostic should suggest borrowing the argument if the callee only reads it. Introducing reference counting as the first repair would obscure ownership and add a runtime cost.

| Surface choice | Behavior that remains visible |
| --- | --- |
| `let x = compute()` | Type inferred once, binding immutable |
| `var x = compute()` | Same static type throughout the binding's life |
| `for item in items` | A by-value collection may be consumed |
| `for item in &items` | Shared access for the traversal |
| `read()?` | Early return with the same error type |
| `value.clone()` | A second owned value, possibly expensive |
| `&dyn Render` | Indirect dispatch through a borrowed interface |
| `unsafe:` | Local proof obligation for unchecked operations |

## Limits of the first stable design

- Static types, ahead-of-time compilation and an ordinary native executable are the default. A REPL, a JIT and a dynamic object model would require separate designs.
- No tracing collector, null references, implicit integer promotion, source-level exceptions, unchecked indexing in safe code or ambient global mutable state.
- No inheritance, specialization, variadic generics, user syntax extensions, procedural macros, stable native ABI or arbitrary build scripts.
- Structured threads and blocking I/O come first. Async functions, generators, pinning, cancellation and executors need a separate lifetime and cleanup design.
- A clean C interface is feasible for a subset of types. Bitfields, compiler-specific extensions, preprocessor behavior and C++ object models may require a shim.
- Performance depends on workload, backend and target. No universal speed ratio, constant-time guarantee or hard real-time guarantee follows from the syntax.

## What would cause a redesign?

If idiomatic programs frequently need explicit lifetime parameters inside local code, revisit inference and library signatures. If a common systems workload needs pervasive raw operations, add a checked abstraction and rerun the port. If bounds checks dominate a hot loop, inspect the intermediate representation before adding new unsafe syntax. If the reference allows two plausible ownership outcomes, add a distinguishing test before implementing either.

A request for a feature should include the smallest motivating program, observable semantics, diagnostic behavior, allocation and dispatch costs, and its interaction with freestanding builds. [Decision procedure](decisions.md) describes how those requests enter the draft.
