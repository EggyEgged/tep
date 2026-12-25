# Cross-compiling with tep

The [platform matrix](../project/platforms.md) separates code generation, linking and execution. The development host used here is x86-64 Linux. A target names the ABI of the program being built. A board file also describes how that program starts.

## First build

Use stable Rust 1.91 or newer, a native C development environment, Clang/LLVM 23, LLD and LLVM tools on PATH. The driver still builds its native runtime at Cargo build time. Keep Clang, opt, llvm-ar and the linkers from the same LLVM installation.

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
tep version --verbose
tep target list
tep target info aarch64-unknown-linux-gnu
tep check examples/portable/ownership.tep --target i686-unknown-linux-gnu
tep build examples/portable/ownership.tep --target aarch64-unknown-linux-gnu --emit obj
llvm-readobj --file-headers examples/portable/build/aarch64-unknown-linux-gnu/dev/ownership.o
```

A description is always selectable. `--emit ir`, `--emit asm` and `--emit obj` require no foreign libc. An object can contain unresolved references. For a hosted binary, install the target C development files and driver or select a local compiler with a bundled libc.

## AArch64 Linux

With a GNU cross compiler, a matching glibc sysroot and QEMU user mode installed, adjust the paths below to your installation. A distribution GCC usually already knows its sysroot. QEMU's `-L` tells the *guest loader* where to find the shared libraries.

```sh
tep target add aarch64-unknown-linux-gnu --linker aarch64-linux-gnu-gcc \
    --runner "qemu-aarch64 -L /usr/aarch64-linux-gnu"
tep build examples/hello.tep --target aarch64-unknown-linux-gnu --release -v
tep run examples/portable/ownership.tep --target aarch64-unknown-linux-gnu
tep test --manifest-path examples/apps/tep.toml -p calc --frozen --target aarch64-unknown-linux-gnu
tep target remove aarch64-unknown-linux-gnu
```

`target add` exercises Clang object generation and compiles the hosted runtime where applicable. It records the local selection in a receipted TOML file under `$TEP_HOME/targets` (default `~/.tep/targets`). It does not install anything, test a final executable link or validate the runner. Removal forgets the registration and leaves installed tools alone. The compiler never downloads a toolchain.

## Tool selection and troubleshooting

Command flags override the package's selected target table, then local registration, then discovery. A runner is an executable followed by whitespace-separated arguments. No shell expansion or quoting inside the runner string is performed. Use a wrapper for paths containing spaces or complex options. Only build trusted manifests, boards, C libraries and toolchains. A manifest may select executable tools. The language server uses source settings without launching them.

* `TEP_CLANG` selects the Clang executable used to consume LLVM IR. The `--linker` argument normally selects a **C compiler driver** for both runtime source and final linking. A board uses a raw LLD-compatible ELF linker. `--sysroot DIR` passes a target installation to the C driver. Supply the headers, start files, target libraries and compiler helpers together. A host-only GCC cannot target a foreign ABI.
* Linux discovery tries `aarch64-linux-gnu-gcc`, `i686-linux-gnu-gcc`, `arm-linux-gnueabihf-gcc` or `riscv64-linux-gnu-gcc`. MinGW uses `ARCH-w64-mingw32-gcc`. With no explicit sysroot, Linux GNU, Windows GNU and WASI also accept `TEP_ZIG` or `zig` on PATH. Otherwise the driver tries target Clang. The [Zig distribution](https://ziglang.org/download/) used here was 0.15.2. The Linux Zig driver targets glibc 2.36 and ARMv7 hard float on 32-bit ARM. Select another C driver for a different deployment floor.
* [Debian packages](https://packages.debian.org/) supplied the guest glibc 2.41, AArch64 SQLite and QEMU user-mode binaries in this run. Choose the guest package architecture arm64, armhf, i386 or riscv64. Use matching loader and libc versions. On a multilib host, an i386 guest may also need `-E LD_LIBRARY_PATH=/lib/i386-linux-gnu`. QEMU user mode runs foreign Linux programs with access to the host filesystem. Use trusted programs only.
* For Windows, use a MinGW toolchain with winpthreads or Zig. Use `--runner wine` for local x64 compatibility testing. The MSVC triples support COFF objects and runtime-free DLLs via lld-link. Hosted MSVC linking needs a Windows SDK, CRT and Clang environment and remains unverified. See [platform services](../systems/platform-runtime.md) for the Win32 subset.
* For Darwin, point `SDKROOT` or `--sysroot` at a legitimately installed macOS SDK. Discovery can use `xcrun --sdk macosx --show-sdk-path`. A cross Clang needs ld64.lld. Explicit `--linker zig` uses Zig's Darwin headers and text stubs for experimental links. Test with the intended Apple SDK, deployment target and signing configuration on a Mac before distribution.
* `WASI_SDK_PATH` may point at a local [WASI SDK](https://github.com/WebAssembly/wasi-sdk/releases) with `bin/clang`. See [WebAssembly](../systems/webassembly.md) for the Node and browser examples. Board startup, interrupt constraints and optional heap regions are in [embedded development](../systems/embedded.md).
* If runtime compilation fails, check the selected C driver's target, libc and headers. Undefined symbols at final link can indicate missing platform services, target compiler helpers or a native dependency such as SQLite. A wrapper can add a target-specific library search path. No host executable is substituted. Cross-test compilation without execution uses `tep test --no-run`.

## One project, several targets

```sh
tep build --manifest-path examples/apps/tep.toml -p calc --frozen --release \
    --target aarch64-unknown-linux-gnu --target riscv64-unknown-linux-gnu \
    --target wasm32-wasip1 -v
```

Project products live under `build/TRIPLE/PROFILE/{bin,lib}`, or under the workspace's `build/MEMBER` first. A cross-built standalone file also gets a target and profile directory beside the source. Native file builds retain the previous sibling output. With several targets, `--out-dir DIR` adds one directory per selection and `-o` is rejected. Use `-v` to see the actual destinations. Headers accompany C libraries. The output suffixes include .exe, .dll, .so, .dylib, .wasm, .a and .o.

A package can specify defaults and target-specific dependencies in its `tep.toml`. This fragment assumes a local library at `../arm_math`.

```toml
[build]
target = "aarch64-unknown-linux-gnu"

[target.aarch64-unknown-linux-gnu]
cpu = "neon"
profile = "release"
cfg = ["fast_path"]
linker = "aarch64-linux-gnu-gcc"
runner = "qemu-aarch64 -L /usr/aarch64-linux-gnu"

[target.aarch64-unknown-linux-gnu.dependencies]
arm_math = { path = "../arm_math", version = "^0.1" }

[target.wasm32-wasip1]
profile = "size"
```

Use canonical triples as table keys. Gate matching imports with [conditional declarations](../reference/constants.md). Only the selected dependency graph is traversed. Graphs with conditional dependencies use `tep.TRIPLE.lock` so platforms do not rewrite one another's resolution. Run `tep update --target TRIPLE` for each, then use `--frozen`. Other graphs keep `tep.lock`. Workspace members retain their own manifests. The editor uses the package default and its cfg and CPU. `tep doc --target TRIPLE` filters inactive API declarations and puts cross-target pages under `build/TRIPLE/doc`. Source views still show the original file.

The incremental cache separates targets and includes the driver and runtime identity, selected CPU, flags, profile, dependency graph and source digests. Board links and explicit sysroots bypass early artifact reuse. Browser builds regenerate the receipted JS companion if needed. External `@link` libraries force relinking. Compiler wrappers, implicit SDKs and environment-dependent linker searches cannot be completely fingerprinted. After replacing an installation in place, use fresh output and a fresh `XDG_CACHE_HOME` if necessary. See [validation](../project/validation.md) for repeatable checks.
