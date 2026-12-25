# WebAssembly development

[Cross-compilation](../tools/cross-compilation.md) · [Platform evidence](../project/platforms.md)

Choose `wasm32-unknown-unknown` to expose functions to JavaScript or another embedding. Choose `wasm32-wasip1` for a command with a WASI Preview 1 host. Both use little-endian 32-bit pointers, lengths and capacities. A fixed-width `u64` stays 64 bits.

## Browser and Node

Install Clang, opt and wasm-ld, build tep and put it on PATH. From the repository root run the following commands.

```sh
cd examples/portable/browser
tep build --target wasm32-unknown-unknown --release --frozen
node test.mjs
python3 -m http.server --bind 127.0.0.1 8000
```

Open [the local explorer](http://127.0.0.1:8000/). Change either integer, then move the sliders. Each pixel calls the [tep escape-time function](../../examples/portable/browser/src/lib.tep). The same module adds the integers and calls the imported JavaScript observer. The manifest sets the default target so `tep build --release` also works. Stop the server with Ctrl+C.

For a smaller file, save this as `sum.tep`.

```tep
@export("add")
pub extern "C" fn add(a: i32, b: i32) -> i32:
    return a + b
```

Build with `tep build sum.tep --target wasm32-unknown-unknown --release --out-dir web`. A JavaScript module in `web` can load the output directly.

```js
import {instantiate, functions} from "./sum.mjs";
const {exports: api} = await instantiate(new URL("./sum.wasm", import.meta.url));
console.log(functions, api.add(19, 23));
```

Browser builds link without a command entry point. Use public C exports, with explicit symbol names. Plain bodyless C imports appear under `env` by their declared names. Pass an object of implementations as the second argument to `instantiate`. Host calls require an unsafe block. The embedding must uphold the declared ABI and any pointer, aliasing or lifetime promises. Use JS BigInt for 64-bit integer parameters and results. Validate JS inputs before conversion to a Wasm integer. Arithmetic overflow and panic trap without unwinding. A host should discard a trapped instance before resuming stateful work.

## Memory contract

The module exports `memory`, `tep_alloc` and `tep_free`. The generated module exposes a list of exported tep function names, the WebAssembly instance and helpers for UTF-8 and byte spans. A length counts bytes, including embedded zeroes. The [Node test](../../examples/portable/browser/test.mjs) checks multibyte text, nested growth, allocation reuse, a host import and a checked arithmetic trap.

* `withString(text, fn)` and `withBytes(bytes, fn)` copy into a module allocation, synchronously call `fn(pointer, length)`, and release in a finally block. Never retain or free the temporary pointer, return a borrowed view, or suspend the callback. Use `readBytes` or `readString` inside the callback to copy a result before returning. UTF-8 decoding is strict.
* Raw allocation returns zero on failure. Release a live allocation base exactly once in the same instance. Passing null to free is permitted. Never free static data, a borrowed address or a tep owner's storage. Memory growth can detach existing JS views. Reacquire views after any call that could allocate. Prefer scalar and pointer/count interfaces to exposing compiler-private aggregates.
* The single-threaded allocator reuses and coalesces freed blocks. Without a host import, the browser target supplies no clocks, console, filesystem, network or OS threads. A reachable unsupported operation gets an E0622 diagnostic when identified by the checker. Explicit aligned storage, floating-point text conversions and libm are outside this runtime. Some wide arithmetic needs compiler helper symbols. Unknown runtime symbols fail the final link.

## WASI command

Install wasi-libc and its compiler support through a local WASI SDK or Zig. From the repository root, use Node with Preview 1 support. The example grants only the scores directory to the guest and reads a bounded UTF-8 file.

```sh
tep build examples/portable/files.tep --target wasm32-wasip1 --release -o target/files.wasm
node scripts/wasi.mjs --dir examples/scores target/files.wasm scores.txt
printf '3.5*(2+4)\nquit\n' | tep run --manifest-path examples/apps/tep.toml \
    -p calc --frozen --target wasm32-wasip1 --runner "node scripts/wasi.mjs"
```

The file report is `4 lines, 10 bytes, longest line 2 bytes`. Without a preopen, file access fails. The runner supplies an empty environment by default. Node's WASI API is experimental. Use trusted input modules and do not rely on this example as a security sandbox. An installed `wasmtime` on PATH is the automatic WASI runner. Pass explicit rights through a runner for operations requiring them.

The compiler emits a command CRT entry for wasi-libc. Filesystem operations can return `IoError`, and an error returned from main sets a failing status. Threads, async scheduling, networking, process creation and some path operations are unavailable. See [runtime limitations](platform-runtime.md). Preview 2 component bindings and the canonical ABI require separate adapter work. This compiler emits core Wasm modules only.
