# Platform services in 0.6.0-dev.1

The [hosted interfaces](hosted.md) describe the Linux contracts. The compiler
builds [host.c](../../runtime/host.c) with the selected target C toolchain.
A hosted executable needs the matching C library at run time. A native
library may also require the final C linker to supply its platform libraries.
Core-only code can omit these services.

## Capability matrix

The table describes the adapters in this tree. A row identifies what the
implementation calls. Execution evidence and target limitations are separate.
Windows entries below describe **64-bit MinGW** builds. MSVC-compatible
objects and core DLLs have different requirements from a hosted MinGW build.

| Service | Linux / glibc | Windows / MinGW | Darwin | WASI Preview 1 |
| --- | --- | --- | --- | --- |
| Owned buffers, boxes, explicit aligned storage | libc and pthread registry | CRT, aligned allocator and SRW lock | libc and pthread registry | wasi-libc, single-threaded registry |
| Text and byte files, directories, metadata, seek | POSIX | Wide paths, Win32 and CRT descriptors | POSIX | wasi-libc within preopens |
| Standard streams | C stdio | CRT stdio | C stdio | Inherited descriptors |
| Process arguments and environment | argv, environ | Unicode command line and environment block | argv, process environment | Host-provided arguments and variables |
| Clocks, calendar time, random bytes | POSIX, getrandom | Performance counter, FILETIME, BCrypt | POSIX, arc4random_buf | Host clocks and random_get, no local offset |
| Threads, sync, channels and parallel work | pthreads and C atomics | winpthreads and C atomics | pthreads with relative timed waits | Unavailable |
| Child processes | posix_spawn and poll | CreateProcessW and bounded pipes | posix_spawn and poll | Unavailable |
| Synchronous TCP and UDP | POSIX sockets | Winsock 2 | POSIX sockets | Unavailable |
| TLS and HTTPS | Dynamically loaded OpenSSL | Unavailable | OpenSSL dylibs required | Unavailable |
| Async tasks and timers | epoll and eventfd | I/O completion port wakeups | kqueue and EVFILT_USER | Unavailable |
| Async files and processes | Blocking worker pool | Blocking worker pool | Blocking worker pool | Unavailable |
| Async sockets | epoll | Unavailable | kqueue | Unavailable |
| Native shared library loading | dlopen | LoadLibraryExW | dlopen | Unavailable |

Browser modules and bare-metal images use separate startup and allocation
contracts. They do not acquire filesystem, process or socket privileges by
including portable code. Runtime selection depends on the compilation target,
even when the compiler itself runs on Linux.

## Boundaries and exclusions

- A byte span uses a pointer and a target-sized length. The owned buffer adds
  a target-sized capacity. Descriptor tokens, process status and nanosecond
  timestamps keep their declared fixed widths. The platform maps common
  `IoError` predicates to its own errno values. Avoid testing numeric errno
  constants from another OS.
- On Windows, OS path and environment conversions reject embedded NUL or
  malformed Unicode. File handles use binary mode. Standard streams inherit
  the CRT's newline translation and console encoding. Use UTF-8 for console
  input and output. Reparse points count as links for recursive traversal.
  Metadata mode reflects the read-only attribute. POSIX permissions, creating
  symbolic links and reading link targets are unavailable. Temporary files
  use an exclusive random name, and atomic replacement uses a sibling file.
- Windows child commands use CRT argument quoting and an explicit inherited
  handle list. The executable and arguments must be trusted as usual.
  Custom child environments and byte-fed stdin return an unsupported-operation
  error. Inherited input and null input are available. The I/O completion
  port receives scheduler and worker wakeups. File and process work runs on
  the blocking pool. Cancellation cannot undo a submitted write or spawn.
- The Windows linker needs Winsock, BCrypt and Shell32. Threaded builds need
  MinGW winpthreads with relative condition-variable waits. Zig 0.15.2 was
  used here. Separate MinGW installations may need their own runtime DLLs.
  Native Windows, ARM64 Windows execution and an MSVC CRT build still need
  validation.
- Darwin socket readiness uses edge-triggered read and write filters with a
  generation token. Process creation uses close-on-exec by default. Library
  availability, signal delivery, TLS trust roots, socket behavior, and timing
  need macOS tests with an Apple SDK and a deployment target that provides
  the required interfaces. A Mach-O build alone gives no execution evidence.
- WASI file access depends on granted directories and rights. This adapter
  omits executable and temporary path lookup, temporary creation, atomic
  replacement, canonicalization, permission changes and local time-zone
  lookup. Missing platform services can surface as a linker diagnostic if
  the frontend cannot identify the restriction earlier. See the target
  guides for runner setup.

## Unsafe native loading

`std.dynamic` owns one native loader reference. Opening a library can execute
native initialization code. Dropping the last reference may unload code and
run finalizers. Use a trusted absolute path for an application library.
Windows uses default safe DLL search directories and adds the requested DLL's
directory for absolute names. Linux and Darwin request immediate, local
symbol resolution.

```tep
import std.dynamic

fn probe(path: &str, name: &str) -> bool:
    unsafe:
        let lib = dynamic.Library.open(path).expect("library")
        return lib.symbol(name).is_some()
```

Empty names, embedded NULs, loader errors and null symbol addresses produce
`None`. A symbol is a raw address. The caller must know its exact ABI and
ensure every user of the address, including callbacks and worker threads,
has stopped before the library owner is dropped. No typed function-pointer
cast or lifetime tracking is implied by this API.

## Reproduce the Windows checks from Linux

Use a locally installed Zig, Clang, LLVM opt and Wine. Set `TEP_ZIG` to the
Zig executable if needed. Run in temporary storage so the test can create
and remove its own files. Wine creates its own prefix on first use.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
work=$(mktemp -d)
export WINEPREFIX="$work/wine" WINEDEBUG=-all
export WINEDLLOVERRIDES='mscoree,mshtml,winemenubuilder,explorer=d'
for source in tests/runtime/windows/smoke.tep tests/runtime/dynamic.tep \
              examples/async_basic.tep \
              examples/concurrency/{threads,channels,par_iter}.tep
do
    tep build "$source" --target x86_64-pc-windows-gnu --out-dir "$work" || break
    (cd "$work" && wine "$(basename "$source" .tep).exe") || break
done
```

Repeat with `--release`. The [Windows smoke test](../../tests/runtime/windows/smoke.tep)
uses a Unicode filename, asynchronous file operations, atomic replacement,
the not-found predicate, environment, entropy, time, a native thread, TCP and UDP
loopback exchanges and a subprocess that echoes a quoted Unicode argument.
It checks that unsupported child environment customization fails. The
[loader test](../../tests/runtime/dynamic.tep) probes a system library and
checks missing and empty names. Run it with `tep run tests/runtime/dynamic.tep`
on Linux. The [async UDP regression](../../tests/runtime/udp_boundary.tep)
checks oversized, exact-size and empty datagrams on POSIX systems. The four
other programs exercise owned thread results, parking, messages, parallel
iteration and async control flow. These are Wine compatibility checks on
x86-64 Linux. Native Windows execution remains unverified.
