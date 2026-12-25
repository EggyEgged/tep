# Install the 0.8 development build

Use a trusted checkout or an archive you built locally. There is no public
download service. The compiler embeds its standard library and runtime
sources. It needs external tools to produce native executables.

## Linux x86-64

Use Rust 1.91 or newer with Cargo for a source build. Install Clang and LLVM
23 including `opt`, `llvm-ar` and LLD, a C linker, libc headers and the
ordinary host startup files. Use GDB with Python support for native debugging.
The following commands run from the checkout and keep tep files under
`target`. The exports affect only the current shell.

```sh
cargo build --release --locked -p tep
export TEP_HOME="$PWD/target/my-tep"
export XDG_CACHE_HOME="$PWD/target/my-cache"
target/release/tep toolchain install 0.8.0-dev.1
export PATH="$TEP_HOME/bin:$PATH"
tep toolchain verify
tep doctor
tep version --verbose
tep run examples/hello.tep
```

For an existing distribution, change to its directory, check the SHA-256
against your trusted build record, and unpack the archive. The adjacent
checksum is useful for checking transfer errors. It is unsigned.

```sh
sha256sum -c tep-0.8.0-dev.1-linux-x64.zip.sha256
unzip tep-0.8.0-dev.1-linux-x64.zip
./tep-0.8.0-dev.1-linux-x64/install.sh "$PWD/local-tep"
./local-tep/bin/tep doctor
```

The archive installer adds the handbook, playground and VSIX. Install the
VSIX separately through **Extensions → Install from VSIX** in VS Code.
The scripts leave shell startup files and global installations alone.

## Windows and macOS

The Windows x64 GNU and Apple Silicon packages are experimental Linux
cross-builds. The Windows binary passed basic interpreter and toolchain
operations under Wine. Neither package has been verified on native hardware. Run on a corresponding native machine before relying on
them. On macOS use `sh install.sh "$HOME/tep-dev"` from the extracted
directory with a matching SDK and LLVM tools on PATH. On Windows use
PowerShell from the extracted archive.

```powershell
.\install.ps1 -Prefix "$HOME\tep-dev"
& "$HOME\tep-dev\bin\tep.exe" doctor
```

The Windows driver targets MinGW, requires its runtime and linker, and
expects LLVM tools discoverable by name. Archives have no signing or
notarization. Respect the host's software verification policy. Windows
may prevent deleting a running executable. Invoke uninstall from the
original distribution executable with `TEP_HOME` set to the prefix.

## Version selection and components

The installer copies a launcher into `bin` and compilers under
`toolchains/NAME`. Invoke the launcher to dispatch commands. A compiler
run directly from Cargo's target directory always runs its own version.
Selection searches the current directory and ancestors for a plain
`tep-toolchain` file, then uses the prefix default. Commit a project pin
when your contributors have access to that build.

```sh
tep toolchain list
tep toolchain install experimental
tep toolchain use experimental
tep toolchain rollback
tep toolchain use 0.8.0-dev.1 --project
tep toolchain remove experimental
tep component list
tep component add docs --from docs
tep component add vscode --from editors/vscode/tep.vsix
tep component remove vscode
tep target add wasm32-unknown-unknown
tep target info wasm32-unknown-unknown
tep target remove wasm32-unknown-unknown
```

`experimental` can install the invoking compiler. Other versions and
channels need a trusted executable via `--from PATH` or a local
`TEP_DIST/NAME/tep` (`tep.exe` on Windows). Channels are local labels.
`stable` requires a non-prerelease version. Use `nightly` only with a
build you supply. `tep toolchain check` compares the local distribution
directory with installed digests and reports candidates. No automatic
download, scheduler, or remote release index is involved. The check
runs the supplied compiler's version command. Never set `TEP_DIST` to
an untrusted location. Install a different version before switching.
Rollback restores the previous default. A project pin still takes precedence.

`tep target add` probes a real object and the runtime where available.
It records local linker and runner settings without downloading an SDK.
Refer to [cross-compilation](cross-compilation.md). `tep doctor` checks
Clang, LLVM opt and a native compile/run. `tep toolchain verify` verifies
recorded content against local receipts. Protect write access to the whole
prefix. Receipts are corruption checks and carry no publisher identity.

Run `tep toolchain uninstall` to remove managed compilers, components
and launcher. This preserves caches, registry data, project pins,
target registrations and unrelated files. Remove registrations first
if needed. An externally edited managed file can interrupt cleanup.
Inspect it and keep a backup before resolving a conflicting receipt.

## Build the distributions

Build the native compiler above, then prepare the standalone playground
with Rust's wasm32-wasip1 target, and run the VSIX packaging steps in
[editor setup](editor.md). From the repository root run

```sh
scripts/playground.sh
node tools/playground/test.cjs
python3 scripts/dist.py linux-x64
```

The packaging script takes already-built binaries, checks their formats
with `file`, writes sorted ZIP entries with fixed timestamps, verifies each
ZIP and writes SHA-256 sidecars to `target/dist`. For cross builds use
[the cross-build notes](../../distribution/README.md). Package only
profiles actually built. The command `python3 scripts/dist.py linux-x64
windows-x64 macos-arm64` expects all three. Platform verification is
tracked in [PROGRESS.md](../../PROGRESS.md).
