# Systems examples

Build with `cargo build --locked` and set `export PATH="$PWD/target/debug:$PATH"`
at the repository root. Use `--release` for optimized native programs.
The hardware examples run only in an emulated PC. See the
[board guide](../../docs/systems/embedded.md) for GRUB and QEMU requirements.

| Example | How to try it | What to check |
| --- | --- | --- |
| [Aligned allocator](allocator.tep) | `tep run examples/systems/allocator.tep` | Reject an oversized request, release through the original callback, reuse a pool slot and reset stack storage |
| [SIMD numerical routine](simd.tep) | `tep run examples/systems/simd.tep` | Dot product with scalar tail, masked minimum, shuffle and partial replacement. Compare with `--cfg simd_scalar` and `tep interpret` |
| [BMP reader](binary.tep) | `tep run examples/systems/binary.tep -- file.bmp` | Supply a bottom-up uncompressed 24-bit BMP. Use `cargo test -p tep --test compile_time bmp_parser` for generated valid and malformed inputs |
| [Allocation-free switch](embedded/embedded.tep) | `scripts/kernel.py` | Two debounced edges encoded by their sample numbers in the emulated exit status |
| [C byte transformer](native/README.md) | `cargo test --locked -p tep --test ffi` | Static and shared links, a host-owned opaque handle, callbacks in both directions and a variadic call |
| [CPU information](cpu.tep) | `scripts/kernel.py` | CPUID signature and feature words in the emulated debug console. Use `tep build examples/systems/cpu.tep --emit ir` to inspect the hosted variant |
| [Generated lookup table](lookup.tep) | `tep run examples/systems/lookup.tep` | Compile-time population counts checked against run-time computation |
| [Educational kernel](kernel/kernel.tep) | `scripts/kernel.py --interactive` | Type `help`, `ticks`, `alloc`, `free`, then `panic`. Close the QEMU window to quit |
| [Data layout](layout.tep) | `tep interpret examples/systems/layout.tep` | Packed data, alignment, union bytes, bitfields and a 64-bit discriminant |

The noninteractive kernel script creates temporary images using GRUB tooling.
It checks IR, static linkage and guest output. It uses QEMU TCG, snapshot
mode, one virtual CPU and no network. No root privileges or host boot changes
are required. These examples are experimental and make no hardware support
claim beyond this guest.
