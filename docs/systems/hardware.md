# SIMD, inline assembly and device access

[Handbook](../../README.md) · [Memory](memory.md) · [Layouts](layout.md) · [Freestanding](embedded.md)

The [target description](../tools/cross-compilation.md) sets the minimum
instruction set. See the [verification matrix](../project/platforms.md)
for the targets exercised in this checkpoint. The vector API
works without assembly in application code. CPU-specific operations live in
the architecture modules. Test privileged operations only inside the
[disposable QEMU guest](../../scripts/kernel.py).

## Compute with fixed-size vectors

```tep
import core.simd

fn main():
    let values: simd.I32x4 = [3, -1, 5, 2]
    let zero = simd.splat4(0)
    let clipped = simd.select4(simd.lt(values, zero), zero, values)
    print(simd.sum(clipped))
```

This prints 10. A vector uses fixed-array storage and its normal alignment.
The named aliases in [core.simd](../../library/core/simd.tep) are `F32x4`,
`F64x2`, `I32x4`, `U32x4`, `U8x16` and `Mask4`. The compiler accepts 2, 4,
8 or 16 lanes of matching fixed-width integers up to 64 bits or floats.
A mask has one ordinary boolean per lane in memory. These types have no
special C vector ABI.

| Call | Result and checks |
| --- | --- |
| `simd.add(a, b)`, `sub`, `mul` | Corresponding lanes. Integer results wrap at the lane width. Ordinary scalar arithmetic keeps its existing overflow checks. |
| `simd.saturating_add(a, b)`, `simd.saturating_sub(a, b)` | Fixed-width integer lanes only. Each result clamps to the element's minimum or maximum on overflow. |
| `simd.div(a, b)` | Floating-point division only. |
| `simd.lt(a, b)`, `eq` | Boolean lanes. Comparison uses the lane's signedness. Floating comparisons are false on NaN. |
| `simd.shuffle(a, [3, 2, 1, 0])` | A four-lane reversal. Provide exactly one in-range literal source index per result lane. Repetition is allowed. |
| `simd.sum(a)` | Horizontal sum, starting at lane zero in increasing order. Integer sums wrap. |
| `simd.load4(src, start)`, `store4(dst, start, lanes)` | Checked four-element transfers from a shared slice or to an exclusive slice. A failed range check occurs before any store. |
| `a[i]`, `simd.replace4(a, i, value)` | Checked extraction or an updated four-lane value. Ordinary mutable indexing also works. |
| `simd.splat4(value)`, `select4(mask, yes, no)` | Repeat a value or choose four results lane by lane. |

Try the [dot product](../../examples/systems/simd.tep), which handles a
tail shorter than four elements. Floating-point rounding can differ from a
scalar dot product that adds products in sequence. Both versions below use
the same lane accumulation order.

```sh
tep run examples/systems/simd.tep
tep run examples/systems/simd.tep --cfg simd_scalar
tep interpret examples/systems/simd.tep
tep build examples/systems/simd.tep --emit ir --target-cpu x86-64-v2
```

The fallback flag asks the backend to emit individual operations. LLVM may
still vectorize them. The interpreter evaluates scalar lanes independently.
For saturating operations LLVM selects native vector instructions when the
lane type and selected CPU support them, including NEON and WebAssembly SIMD.

`--target-cpu` sets the minimum CPU for the whole module. Only deploy the
result where those instructions are available. The compiler accepts
`baseline` on all targets and the following explicit selections.

| Target | Selection |
| --- | --- |
| x86-64 | `x86-64`, `x86-64-v2`, `x86-64-v3` or `x86-64-v4` |
| AArch64 | `neon`, also in the baseline |
| wasm32 | `simd128` |
| RISC-V 64 Linux | `rv64gcv` |

## Inspect the CPU

After `import core.arch`, use `arch.has("simd128")` in a wasm32 program
to test the **compiled** feature set. This takes a string literal and
rejects unknown features for the selected architecture. For conditional
declarations use `@cfg("target_feature=simd128")`. These queries provide
no runtime dispatch. Use a runtime check in the embedding before loading
a module that requires SIMD.

On x86-64 import `core.arch.x86_64` for a **runtime** check. The safe
query `x86_64.has("sse2")` reads CPUID
leaf 1. Other accepted names are `tsc`, `sse3`, `ssse3`, `sse4.1`,
`sse4.2`, `popcnt`, `aes` and `rdrand`. The name must be a string literal.
These flags describe the processor presented to the program. They do not
grant I/O privileges or prove that a kernel saves extended register state.
The [CPU utility](../../examples/systems/cpu.tep) reads the full signature
and feature words. The kernel checks SSE2 under emulation.

## Use LLVM inline assembly

Import `core.arch`. Inside `unsafe:`, call
`arch.asm(template, constraints, input1, ...)`. Both strings must be literals.
On x86 the template uses LLVM's AT&T syntax. Number outputs first and inputs next,
beginning at `$0`. Use `$$` for an immediate dollar sign. A statement with
no output returns unit. For one output, supply an explicit result type.
For two through eight, supply a tuple of matching result types.

```tep
import core.arch

fn signature() -> (u32, u32, u32, u32):
    unsafe:
        # Leaf 1, subleaf 0. CPUID replaces all four result registers.
        return arch.asm("cpuid", "={ax},={bx},={cx},={dx},0,2", 1, 0)
```

* Constraints are comma-separated without spaces. Begin output constraints
  with `=`, or `=&` for an early write. Use general registers `r`. x86 also
  accepts `q` and fixed names such as `{ax}`, `{al}`, `{dx}`, `{eax}` and
  (on x86-64) `{r8}`. Operands are integers up to pointer width or thin
  raw pointers. Use a numbered input to tie it to an output, as in the example.
* Put extra clobbers last, for example `~{cx}`. Every operation is emitted
  with side effects and a conservative memory clobber. ARM also clobbers
  condition codes. x86 additionally clobbers flags, direction and floating
  status. Register-only purity, memory operands and jumps into tep
  control flow are unsupported. LLVM and the assembler check instruction
  spellings and final register constraints during native compilation.
* The caller must ensure all outputs are initialized, required CPU state is
  enabled, memory is accessible with appropriate permissions, and control
  returns normally with the stack and ABI intact. Incorrect assembly can
  corrupt the program even when it type checks.

Inline assembly is unavailable on WebAssembly. ARM and RISC-V accept a
restricted instruction set, including simple integer operations, `nop`
and `wfi`. ARM also accepts `dmb`, `dsb` and `isb`. RISC-V accepts `fence`
and selected CSR instructions. Some require privileged CPU state. The
[checker](../../compiler/tep_compiler/src/check/systems.rs) validates
register classes and this subset. The assembler still checks encoding and
operands. Arbitrary x86 assembly remains the caller's responsibility,
including the CPU feature requirements of each instruction.

`arch.compiler_barrier()` emits a compiler memory barrier. `arch.fence()`
emits a sequentially consistent LLVM fence. Neither licenses a data race.
Use [atomics and synchronization](concurrency.md) for shared memory.

## Access a device

`ptr.read_volatile(p)` and `ptr.write_volatile(p, value)` require an unsafe
block and aligned integer pointers of up to 64 bits. Writes require mutable
pointers. They preserve the device access, without an atomicity or ordering
guarantee for other memory.

[core.mmio.Bank16](../../library/core/mmio.tep) wraps a bank of ordinary
read/write 16-bit registers. Its unsafe constructor checks arithmetic and
alignment. The platform supplies a stable, exclusive mapping for the
bank's lifetime and guarantees all bit patterns and read/write sequences
are legal. Safe methods check indices. Use a device-specific interface for
read-to-clear registers, DMA or shared mappings. The
[VGA text writer](../../examples/systems/kernel/kernel.tep) uses a bank
of 2,000 cells inside the emulator.
