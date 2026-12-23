# Embedded and freestanding tep

[Handbook](../../README.md) · [Memory](memory.md) · [Builds](../tools/cli.md)

A freestanding target supplies startup, termination and platform services explicitly. The same safe language should express the computational core of a hosted utility and a device loop. The first demonstration needs a target board or emulator, a linker script and a small platform package. No board support is currently supplied.

## Pick a library budget

| Configuration | Available | Deliberately absent |
| --- | --- | --- |
| `core` | Primitive operations, arrays, slices, references, traits, options, results and iterators | Heap, filesystem, process, thread and terminal services |
| `alloc` | Core plus owned dynamic storage with a supplied allocator | Assumed OS services |
| `std` | Hosted runtime, file and terminal APIs, environment and supported concurrency | Guaranteed real-time response |

A `core` build rejects `Vec`, `String`, formatted string construction and `print`. Contextually typed fixed arrays work. A string literal is a static view and needs no allocator. Numeric code still checks overflow and bounds. A driver can handle a known hardware wrap with a named wrapping operation.

## Example · a debounced switch

The switch is sampled once per tick. Require three consecutive samples disagreeing with the accepted level before reporting a transition. Initial state is low. No timers, storage allocation or hardware addresses are hidden inside this state machine.

```tep
pub enum Edge:
    Rising
    Falling

pub struct Switch:
    high: bool
    pending: u8

impl Switch:
    pub fn new() -> Self:
        return Switch(high=false, pending=0)

    pub fn sample(&mut self, level: bool) -> Option[Edge]:
        if level == self.high:
            self.pending = 0
            return None

        self.pending += 1
        if self.pending < 3:
            return None

        self.pending = 0
        self.high = level
        if level:
            return Some(Edge.Rising)
        return Some(Edge.Falling)
```

Private fields prevent construction with an arbitrary counter. At method entry the counter is 0, 1 or 2. It reaches at most 3 before resetting, so the checked addition cannot overflow. That invariant is both a review aid and a potential optimization opportunity.

| Sample number | Input | Accepted after sample | Pending | Output |
| --- | --- | --- | --- | --- |
| 1 | high | low | 1 | None |
| 2 | low | low | 0 | None |
| 3 | high | low | 1 | None |
| 4 | high | low | 2 | None |
| 5 | high | high | 0 | Rising |
| 6 | low | high | 1 | None |
| 7 | low | high | 2 | None |
| 8 | low | low | 0 | Falling |

Compile the state machine as a library and run the trace on a hosted test runner. Then repeat on the target. Measuring elapsed time belongs to the sampling driver. A missed tick does not magically count as a sample.

## Platform boundary

```toml
[package]
name = "switch_driver"
version = "0.1.0"
edition = "1"

[build]
runtime = "core"
kind = "staticlib"
```

A static library can be linked by an existing firmware project. For a complete image the platform integration must provide all of the following.

1. A target description with instruction set, endianness, alignment, ABI, supported atomic widths, stack convention and required compiler helper symbols.
2. Startup that establishes the stack, copies initialized data, clears zeroed storage, initializes required hardware and transfers control through an agreed entry symbol.
3. A linker script assigning executable, constant, writable and reserved regions. Check overlap, alignment, entry address and memory budgets after linking.
4. A nonreturning panic handler. It may record a small failure code and halt or invoke a documented platform reset path. It cannot rely on heap allocation.
5. Matching allocator hooks if `alloc` is selected. Interrupt entry stubs, critical-section primitives and device-specific synchronization stay in the platform package.

A library need not define the final image's startup or panic symbol. Diagnose missing or multiply defined providers at final link. Do not assume the hosted `main` convention on a bare target.

## Device access

Treat memory-mapped registers as device resources, outside ordinary reference rules. An audited platform function validates the peripheral mapping, transfer width, alignment and access direction. Its unsafe implementation uses a target-defined volatile operation. Public wrappers should expose legal device operations and restrict simultaneous ownership.

Read-to-clear and write-one-to-clear registers may make a read-modify-write sequence incorrect. Keep distinct methods for distinct device effects. A volatile access must reach the device as specified but gives no inter-thread lock or general ordering fence. Use platform synchronization for interrupt and DMA interactions.

A DMA buffer must stay live and at a stable address until hardware completion. Exclude ordinary CPU access while a device may write it. A safe driver cannot depend entirely on the caller dropping a guard. Retain ownership in the driver until completion or restrict the buffer to storage that cannot be reclaimed early.

## Acceptance checklist

- Build the library without heap symbols, startup imports from a hosted runtime or unused terminal support.
- Record text, read-only, initialized and zeroed section sizes. Interpret stack reports conservatively across recursion, interrupts and indirect calls.
- Inspect generated code for unrequested integer helpers, duplicated bounds checks, large stack frames and unintended copies.
- Run the trace, a long constant input and repeated transitions. Verify identical results in development and optimized profiles.
- Test the panic route and platform startup in an emulator before hardware trials. Publish actual target names and measured budgets only after a reproducible run.
