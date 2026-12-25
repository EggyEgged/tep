# Platform evidence for 0.6.0-dev.1

The compiler ran on **x86-64 Linux**. This is a development checkpoint. Each column reports a separate observation. A dash means no successful check is recorded. No row establishes complete platform support.

* **Desc** means a built-in ABI description. **IR** means the emitted C export probe passed LLVM verification. **Obj** means the probe object had the expected architecture and exported symbol. These checks run on the build host with [scripts/targets.py](../../scripts/targets.py).
* **Link** identifies a product actually linked. A DLL alone leaves command startup unverified. **Services** summarizes the runtime included in that build. See [platform services](../systems/platform-runtime.md) for API-level exclusions.
* **Native** means the program ran on its target OS and CPU. **Runner** distinguishes QEMU TCG or user-mode emulation, Wine compatibility testing and Wasm engines. A browser executing Wasm counts as an engine test.
* **C calls** requires an executed C caller. Layout assertions compiled by Clang for every triple are a separate check. JS calls and assembly startup do not establish a native C ABI.

| Target | Desc | IR | Obj | Link | Services | Native | Runner | C calls | Main limit |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| x86_64-pc-linux-gnu | Yes | Yes | Yes | ELF, .a, .so | Linux std | Yes | — | Yes | One Linux host |
| aarch64-unknown-linux-gnu | Yes | Yes | Yes | ELF, .a, .so | Linux std | — | QEMU user | Yes | Guest glibc and SQLite must match |
| i686-unknown-linux-gnu | Yes | Yes | Yes | ELF, .a, .so | Linux std | — | QEMU user | Yes | 32-bit size limits, 4-byte scalar i64 alignment |
| riscv64-unknown-linux-gnu | Yes | Yes | Yes | ELF, .a, .so | Linux std | — | QEMU user | Yes | RVV requires an explicit CPU selection |
| armv7-unknown-linux-gnueabihf | Yes | Yes | Yes | ELF, .a, .so | Linux std | — | QEMU user | Yes | Hard float, no 16-byte explicit alignment |
| x86_64-pc-windows-gnu | Yes | Yes | Yes | EXE, .a, DLL | MinGW subset | — | Wine x64 | Yes | No TLS or async sockets |
| aarch64-pc-windows-gnu | Yes | Yes | Yes | EXE, .a, DLL | MinGW subset | — | — | — | No Windows ARM64 runner |
| x86_64-pc-windows-msvc | Yes | Yes | Yes | Core DLL only | Core | — | — | — | Hosted SDK and CRT unverified |
| aarch64-pc-windows-msvc | Yes | Yes | Yes | Core DLL only | Core | — | — | — | Hosted SDK and CRT unverified |
| x86_64-apple-darwin | Yes | Yes | Yes | Mach-O, .a, dylib | Darwin adapter | — | — | — | Zig stubs, no Apple SDK run |
| aarch64-apple-darwin | Yes | Yes | Yes | Mach-O, .a, dylib | Darwin adapter | — | — | — | Zig stubs, no Apple SDK run |
| wasm32-unknown-unknown | Yes | Yes | Yes | Wasm module | Core, buffers, host imports | — | Node, headless Helium | — | No ambient OS services |
| wasm32-wasip1 | Yes | Yes | Yes | Wasm command, .a | wasi-libc subset | — | Node WASI | Yes | Preview 1, preopened files only |
| x86_64-unknown-none-elf | Yes | Yes | Yes | ELF kernel | Core | — | QEMU PC | — | GRUB, ring-zero PIT gate |
| thumbv7m-none-eabi | Yes | Yes | Yes | ELF | Core | — | QEMU MPS2 AN385 | — | PendSV, no FPU context |
| aarch64-unknown-none | Yes | Yes | Yes | ELF | Core, optional alloc | — | QEMU virt | — | Controlled EL1 SVC, single CPU |
| riscv64imac-unknown-none-elf | Yes | Yes | Yes | ELF | Core | — | QEMU virt | — | One machine-mode hart, integer state |

## What ran

* All four foreign Linux ABIs ran the same ownership, file processing, calculator and JSON programs. Thread, atomic, parallel sort and async-channel outputs matched native execution. An independent [C client](../../examples/portable/shared/client.c) exercised target-sized fields, a fixed-width result, narrow signed callback values, null handling and dynamic linking on all five Linux targets and Windows x64 under Wine.
* The full AArch64 Linux release suite passed under QEMU with glibc 2.41 and guest SQLite. All 15 packages and 41 inline tests passed, including the service integration run with 64 HTTP checks, concurrent CRUD, rollback, restart persistence, bad configuration and database handling, and log checks.
* The [brightness adjustment](../../examples/portable/tone.tep) produced saturating byte instructions on AArch64 (`uqadd`), RV64 with V enabled (`vsaddu.vx`) and Wasm SIMD (`i8x16.add_sat_u`). QEMU ran the two Linux programs with three brightness values each. Node checked all 256 brightness values across 16 lanes.
* The existing C transform/variadic test ran on all four cross-Linux targets and WASI. The independent packed, aligned and union representation probe also ran on AArch64, i686, RV64 and WASI. ARMv7 rejects the probe's 16-byte alignment.
* Wine ran the [Windows platform test](../../tests/runtime/windows/smoke.tep), dynamic loading, basic async, threads, channels and parallel iteration in both profiles. The Windows ARM64 and both Darwin drivers linked file processing, ownership, threads, JSON and the C shared library. The independent C client also linked with a static tep archive on both MinGW and both Darwin targets. The x64 Windows static client passed under Wine. There was no native Windows or Apple machine in this run.
* Node ran the Preview 1 file utility with a directory grant, calculator, JSON formatter and ownership probe. The [browser test](../../examples/portable/browser/test.mjs) checked JS imports, exports, arithmetic traps, UTF-8, binary buffers and memory reuse. A headless Chromium-based browser loaded the local explorer, rendered the first image and received the addition callback.
* [Fourteen new board boots](../../scripts/boards.py) cover normal and panic sequences on three boards in both profiles, plus AArch64 heap growth, failure and reuse in both profiles. The existing [PC suite](../../scripts/kernel.py) exercised six images across two profiles. No physical device was used.

## What remains

Validate hardware-specific instruction support and the loader, TLS, thread and async adapters on real target operating systems. Run independent Windows ARM64, Apple and MSVC C drivers. Extend the Windows event loop to sockets and add certificate-verified TLS there. Add component-model bindings separately from Preview 1. Big-endian storage, by-value C records, arbitrary exception frames, SMP, floating-point context preservation and broad board HAL coverage remain open. See [cross-compilation](../tools/cross-compilation.md), [WebAssembly](../systems/webassembly.md) and [validation](validation.md).
