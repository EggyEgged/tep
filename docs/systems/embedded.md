# Embedded and freestanding tep

[Handbook](../../README.md) · [Memory](memory.md) · [Builds](../tools/cli.md)

A freestanding target supplies startup, termination and platform services explicitly. The same safe language should express the computational core of a hosted utility and a device loop. The experimental x86-64 target includes an emulated PC platform, linker script, switch trace and educational kernel.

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

## Cortex-M, AArch64 and RISC-V in QEMU

The [pulse counter](../../examples/systems/boards/README.md) runs on
`thumbv7m-none-eabi`, `aarch64-unknown-none` and
`riscv64imac-unknown-none-elf`. The same source selects UART registers
and exception handling with `@cfg`. Cortex-M uses PendSV, AArch64 an
assembly vector and C export for EL1 SVC, and RISC-V a machine software
interrupt. Their linker scripts define the memory regions and stack bounds.

```sh
cargo build --locked
target/debug/tep build examples/systems/boards/pulses.tep \
    --target examples/systems/boards/cortex_m.toml -o target/pulses.elf
python3 scripts/boards.py
```

A bare triple alone is useful for checking or emitting code. To start a
complete image, supply a trusted TOML with `triple`, `startup`,
`linker_script`, `entry` and an optional `panic_handler`. Paths resolve
relative to the TOML. The driver assembles startup separately and links
without a host CRT. The default core budget excludes dynamic allocation.

The [heap example](../../examples/systems/boards/aarch64_heap.toml)
also sets `heap_provider` to a C file. Its `uintptr_t tep_heap_start(void)`
and `uintptr_t tep_heap_end(void)` return stable bounds of an exclusive
writable region, with an **exclusive** end address. Startup must initialize
BSS. The allocator rounds the base up to 16 bytes. No interrupt handler or
second CPU may enter this allocator. The sample repeatedly grows and drops
vectors and checks a failed reservation. Arbitrary allocation APIs, floating
formatting and compiler helper routines may require further platform code.

Use the supplied scripts only in isolated emulators. They attach no host
disks and perform no bootloader or firmware installation.

## Build and boot the x86-64 demonstrations

Use trusted source files and target descriptions. From the repository root with
Clang, LLVM, LLD, binutils, GRUB's i386-pc tools and QEMU installed, run

```sh
cargo build --locked
target/debug/tep build examples/systems/kernel/kernel.tep \
    --target examples/systems/kernel/qemu.toml -o target/kernel.elf
scripts/kernel.py
scripts/kernel.py --interactive
```

[The test](../../scripts/kernel.py) builds fresh dev and release ELF files,
verifies LLVM IR, checks static linkage and builds a GRUB Multiboot image in a
temporary directory. It runs QEMU with TCG, one vCPU, no network or host disks,
and a disposable snapshot of the generated image. Override `GRUB_PC` for
distributions storing i386-pc modules outside `/usr/lib/grub/i386-pc`.
Set `TEP` to use an already-built driver. Interactive mode requires a graphical
QEMU frontend and VGA support. Type into the QEMU window, press Enter and
watch VGA or serial output. Close the window to stop the guest.

The [kernel](../../examples/systems/kernel/kernel.tep) reads translated PS/2
make codes when the periodic timer wakes the CPU. Try `help`, `ticks`,
`alloc`, and `free`. Four page-aligned frames are reserved at link time.
The allocator stamps each with the current tick count and releases the most
recently allocated page first. `panic` deliberately exercises the panic
handler and halts the guest. The test injects keystrokes through QEMU,
checks the VGA banner and attributes, confirms that ticks advance, fills
the pool, checks exhaustion and reuse, and
observes panic output. A [second image](../../examples/systems/embedded/embedded.tep)
runs a debouncing state machine using stack storage and reports both transition
ticks through the emulated debug exit port. The [CPU probe](../../examples/systems/cpu.tep)
boots as a third guest. It prints CPUID words on the debug console and
checks feature queries against individual bits before exiting.

### Target and platform contracts

* `--target` accepts a TOML path on `build` and `check`. See the
  [board description](../../examples/systems/kernel/qemu.toml). The PC
  triple is `x86_64-unknown-none-elf`, with little-endian 64-bit pointers and
  System V C calls. The driver checks against core, disables hosted main
  generation and the red zone, and omits all default libraries. An image
  requires assembly `startup` and a `linker_script` relative to the description,
  plus the `entry` symbol. Use `--emit ir`, `asm` or `obj` to inspect the module
  before linking. `tep run` rejects board targets.
* `panic_handler` optionally names a zero-argument C export returning unit.
  A generated wrapper traps if it returns. Otherwise startup must supply
  `tep_rt_panic` for live panic paths. The linker reports missing dependencies
  such as compiler-emitted memory operations. Custom scripts and startup code
  are trusted build inputs. Editing either forces a fresh link.
* `@section(".kernel.start")` selects the ELF section for a non-generic
  synchronous top-level unsafe function and its exported wrapper. Linker garbage
  collection still applies. Use `KEEP` where the linker cannot see references.
* `@interrupt("pit_handler")` on a public unsafe zero-argument function returning
  unit emits an LLVM `x86_intrcc` wrapper with an interrupt frame, register
  preservation and `iretq`. This supports ring-zero interrupts without an error
  code. Do not install it as an exception handler accepting an error code.
  Startup owns the GDT, stack, page tables and IDT. IRQ code must respect
  interrupt masking, device acknowledgments, register state and reentrancy.
  Use only the baseline CPU with the included example. Its startup enables SSE,
  without enabling AVX or extended state management.
* The demo maps only the first 2 MiB, enables only IRQ0, assumes a single CPU
  and does not recover from CPU faults. The VGA writer uses [core.mmio](../../library/core/mmio.tep)
  to bound a register index before a volatile 16-bit store. Tick access uses aligned volatile loads and
  stores and masks interrupts during foreground reads. Volatile operations
  alone do not synchronize CPUs. These examples are exclusively for emulation.
