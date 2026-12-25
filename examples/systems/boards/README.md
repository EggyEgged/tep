# Count exceptions on three emulated boards

[One tep program](pulses.tep) requests one event at a time. The handler
increments a volatile counter in guest RAM. The caller observes each
increment, prints the sequence to an emulated UART and computes its sum.
Changing the selected TOML file chooses the CPU, startup code and address
map. The driver selects the core library and checks the interrupt ABI.

| Board | Startup and memory map | Event | Serial device |
| --- | --- | --- | --- |
| [Cortex-M3](cortex_m.toml) | [Reset vectors](cortex_m.S), [MPS2 AN385](cortex_m.ld) | Write PENDSVSET to request PendSV. The hardware supplies an exception frame. | CMSDK UART0 |
| [AArch64](aarch64.toml) | [EL1 entry](aarch64.S), [virt](aarch64.ld) | An SVC from the pulse routine enters the SP_EL1 synchronous vector, calls a C ABI export and returns via ERET. | PL011 |
| [RV64IMAC](riscv64.toml) | [M-mode entry](riscv64.S), [virt](riscv64.ld) | Set hart 0's CLINT software interrupt bit. Check the cause, clear the bit in tep, then return via MRET. | 16550 |

## Run the tests

From the repository root, use Clang with the corresponding LLVM targets,
LLD, opt, llvm-readelf, llvm-nm, Python 3 and QEMU system emulation.
No target libc, guest disk, boot ROM installation or cross GCC is needed.

```sh
cargo build --locked
scripts/boards.py --board cortex_m
scripts/boards.py
```

The script builds temporary ELF images, verifies their IR, target and
symbols, and boots one virtual CPU per run under TCG. It compares the
UART output with an independently computed sequence and sum. The dev
build requests six events. The release build selects thirteen with
`--cfg long_trace`. A second run of each profile adds `--cfg test_panic`
and checks that the configured handler writes `panic` instead of `done`.
After the last line, the script terminates the idle emulator.

To see the Cortex-M trace directly, run these commands from the root.
Use Ctrl-C to stop the emulation after `done`.

```sh
target/debug/tep build examples/systems/boards/pulses.tep \
  --target examples/systems/boards/cortex_m.toml -o target/pulses.elf
qemu-system-arm -M mps2-an385 -accel tcg -smp 1 -nodefaults \
  -display none -monitor none -nic none -serial stdio -kernel target/pulses.elf
```

## Opt into a bounded heap

The [alternate AArch64 specification](aarch64_heap.toml) selects the
alloc layer. Its [heap provider](heap.c) publishes a 4 KiB RAM region.
The foreground code grows, consumes and drops a `Vec[u32]` in each of
64 rounds. It requests more space than the heap can supply and checks
that the original samples are still readable after each failed growth.
Even the payloads alone total 8 KiB across all rounds. Reusing freed
storage is essential. The test checks the sum of all 2,048 samples.

```sh
target/debug/tep build examples/systems/boards/pulses.tep \
  --target examples/systems/boards/aarch64_heap.toml --cfg heap_demo \
  -o target/pulses-heap.elf
scripts/boards.py --board aarch64
```

The script runs both versions and checks for the allocator symbol
only in the opt-in image. The entry code assumes zeroed BSS from
the ELF loader. No handler, including the panic handler, allocates.

## Scope of the example

Only use these address maps in the listed emulators. Each startup
depends on the emulator's ELF loader, reserves at least 16 KiB of stack
and exports the address of one aligned RAM word. The tep entry point
initializes it before generating events. The linker scripts bound the
memory regions. The three default specifications omit the heap.
All the examples run without an OS runtime.

The volatile transfers assume a single core and one non-nesting
interrupt source. General multicore synchronization needs atomics.
AArch64 accepts SVC only from a normal C call, so the callback may
clobber caller-saved registers. General exceptions at arbitrary program
points require a separate context-saving stub. The machine-mode RISC-V
example uses integer registers only. These tests do not exercise floating
point or vector context switching, real devices, or booting from flash.
