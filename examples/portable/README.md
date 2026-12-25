# Portable programs

Build tep and put it on PATH as shown in the [cross-compilation guide](../../docs/tools/cross-compilation.md). Run commands from the repository root. The same source runs on each compatible target. Foreign commands need the [corresponding toolchain and runner](../../docs/project/platforms.md).

| Example | Run or inspect |
| --- | --- |
| [Calculator](../apps/calc/src/main.tep) | `printf '3.5*(2+4)\nquit\n' \| tep run -p calc --manifest-path examples/apps/tep.toml --frozen` |
| [Bounded file processing](files.tep) | `tep run examples/portable/files.tep -- examples/scores/scores.txt` |
| [JSON formatter](../apps/jsonfmt/src/main.tep) | `printf '{"a":1}\n' \| tep run -p jsonfmt --manifest-path examples/apps/tep.toml --frozen` |
| [Browser calculator](browser/src/lib.tep) | Build the browser package and enter two 32-bit integers. The result crosses the imported callback. |
| [Julia set explorer](browser/index.html) | Change both sliders to recompute complex escape times in tep. See the [browser instructions](../../docs/systems/webassembly.md). |
| [Standalone WASI](files.tep) | `tep run examples/portable/files.tep --target wasm32-wasip1 --runner "node scripts/wasi.mjs --dir examples/scores" -- scores.txt` |
| [ARM64 Linux vector dot product](../systems/simd.tep) | `tep run examples/systems/simd.tep --target aarch64-unknown-linux-gnu --target-cpu neon --runner "qemu-aarch64 -L /usr/aarch64-linux-gnu"` |
| [RISC-V Linux ownership and virtual dispatch](ownership.tep) | `tep run examples/portable/ownership.tep --target riscv64-unknown-linux-gnu --runner "qemu-riscv64 -L /usr/riscv64-linux-gnu"` |
| [ARM microcontroller](../systems/boards/README.md) | `scripts/boards.py --board cortex_m` checks exception delivery and UART output in QEMU. |
| [Shared library](shared/stats.tep) | `python3 scripts/targets.py --hosted x86_64-pc-linux-gnu --cc gcc` also compiles and runs the [C caller](shared/client.c). |

The [brightness example](tone.tep) adds a byte to each sample in a grayscale ramp, clipping values at 255. Use [the SIMD validation commands](../../docs/project/validation.md) to test NEON, RVV and Wasm SIMD. The native CLI uses 45 by default or the first argument’s byte length modulo 256. The Wasm export takes a brightness and lane index directly.

## Build C libraries

```sh
tep build examples/portable/shared/stats.tep --emit cdylib --out-dir target/ffi
gcc -std=c11 -I target/ffi examples/portable/shared/client.c target/ffi/stats.so -o target/ffi/client
target/ffi/client
tep build --manifest-path examples/portable/corelib/tep.toml --release --frozen \
    --target x86_64-pc-windows-msvc --target aarch64-pc-windows-msvc
```

The hosted library borrows the input bytes, calls a C function for each sample and returns a count and sum through an output pointer. Keep the callback alive and the output pointer exclusive for the whole call. The separate [midpoint export](corelib/src/lib.tep) needs no CRT in release mode. Unoptimized code can retain a panic edge for the shift. A core library must supply any live runtime symbols at final link.

For a Windows static library, run the following with Zig 0.15.2 on PATH and a dedicated Wine prefix as described in [platform services](../../docs/systems/platform-runtime.md).

```sh
tep build examples/portable/shared/stats.tep --target x86_64-pc-windows-gnu \
    --linker zig --emit staticlib --release --out-dir target/win-static
zig cc -target x86_64-windows-gnu -std=c11 -I target/win-static \
    examples/portable/shared/client.c target/win-static/stats.a \
    -lws2_32 -lbcrypt -lshell32 -lpthread -o target/win-static/client.exe
wine target/win-static/client.exe
```
