# Building local distributions

These are developer bundles for trusted local testing. They contain one
compiler and launcher binary, the handbook and selected sources, a VSIX,
the static WebAssembly playground and a prefix installer. The SHA-256
file next to each ZIP covers the whole archive. Keep a copy from the
build machine. No online catalog, signing service or SDK is bundled.
See [installing the bundles](../docs/tools/install.md) for prerequisites.

| Bundle | Rust target | Validation required |
| --- | --- | --- |
| linux-x64 | x86_64-unknown-linux-gnu | Linux build, install and run |
| macos-arm64 | aarch64-apple-darwin | Cross-build on Linux, pending native SDK, install, launch, signing and debugger checks |
| windows-x64 | x86_64-pc-windows-gnu | Cross-build on Linux, pending native PowerShell, MinGW, install and debugger checks |

## Rebuild

Use an x86-64 Linux checkout with Cargo, LLVM 23 including llvm-dlltool,
Zig 0.15.2, Python 3.11+, Node, npm, unzip, file and sha256sum. The Rust
standard libraries for the three targets below must match rustc. The
development run used rustc 1.100.1. Use a matching local Rust installation
or pass an unpacked target sysroot with `--sysroot PATH` to the cross
script and `TEP_WASM_SYSROOT` to the playground script. A sysroot contains
`lib/rustlib/TRIPLE/lib`. The scripts never install a target globally.

```sh
cargo build --locked --release -p tep
scripts/playground.sh
node tools/playground/test.cjs
(cd editors/vscode && npm ci --ignore-scripts && npm test && npm run package)
python3 scripts/cross-driver.py x86_64-pc-windows-gnu
python3 scripts/cross-driver.py aarch64-apple-darwin
python3 scripts/dist.py linux-x64 windows-x64 macos-arm64
(cd target/dist && sha256sum -c ./*.zip.sha256)
scripts/test-dist.sh
```

Set `TEP_ZIG` to an executable path if Zig is outside PATH. The cross
driver script writes wrappers under `target/cross-driver` for Cargo and
the embedded C runtime object. On Windows it selects Zig's GNU C runtime,
unwinder and synchronization import library. For macOS the experimental
link uses Zig's libSystem stubs. Without Xcode, rustc warns that xcrun
cannot find the SDK. Check load commands on a Mac and rebuild with
the real SDK before relying on those artifacts. The packaging script
checks file formats and runs the Linux binary's version command. It
cannot validate the behavior or version of a foreign executable. Build
all three from the same revision in a clean checkout.

The smoke test uses a temporary prefix, inspects installed components,
builds and tests a fresh project and uninstalls. Run native verification
from each extracted directory on the corresponding OS. Include a path
with spaces, version switching, project pinning, compilation, the editor,
debugging, archive extraction, removal and a second clean install.
The current results and gaps are in [PROGRESS.md](../PROGRESS.md).
