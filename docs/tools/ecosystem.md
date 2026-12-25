# From a new package to a local delivery

Start with [installation](install.md), [editor setup](editor.md) and the
[local registry tutorial](packages.md). Each command below uses the same
compiler that processes ordinary source files. Trust the project before
running it. Builds may invoke a linker, tests execute native binaries and
debugger sessions can execute arbitrary project code.

## Choose a starting point

Use `tep new my_app --template cli` for a new directory, or `tep init
--template cli` inside an existing directory. Choose a lowercase identifier
such as `my_app`. The generator checks planned paths for collisions first.

| Template | What you get | Try it |
| --- | --- | --- |
| basic | Greeting with a test | `tep run` |
| lib | Public square function, also `--lib` | `tep test && tep doc` |
| cli | One positional argument | `tep run -- Ada` |
| rest | Async JSON server on loopback | `tep run`, then GET /status on port 8080 |
| http | One-request loopback server | Visit the printed URL |
| wasm | Browser export and Node test | `tep build && node test.mjs` |
| native | Static C library and header | `tep build --release` |
| async | Await a future and test early drop | `tep run && tep test` |
| embedded | Cortex-M vectors, UART and interrupts | `tep build` |
| kernel | x86-64 startup, linker script and shell | `tep build` |
| workspace | Library and consumer | `tep build --workspace -j 2 && tep run -p app` |

Hosted templates use `tep test`. For both board projects use
`tep test --target x86_64-pc-linux-gnu` on Linux for the host logic check.
The interrupt code needs [board emulation](../systems/embedded.md).
The board manifest specifies a triple plus `board = "board.toml"` for its
startup and link files. The source archive format excludes platform files,
so distribute these complete project directories separately.

## Interactive work

Run `tep repl`. Type the lines after the prompt. Press Enter on an empty
line after the function body. Use Tab for names and Up for history.

```text
>>> let x = 10
>>> x * 5
50
>>> fn square(n: i32) -> i32:
...     return n * n
...
>>> square(12)
144
>>> :type x
i32
```

Use `:load path.tep` to load declarations from one source file. Its main
becomes `loaded_main()`. Use `:history`, `:clear`, `:reset`, `:help` or
`:quit`. History lives in memory. The session rechecks all declarations
and statements in a synthetic main and replays the bounded MIR interpreter
on successful submissions. The same move and borrow checker sees earlier
statements. A diagnostic rolls back the candidate. `:type` only checks.
Output suppresses an unchanged prefix. Replaying long sessions costs time,
and destructors run at the end of each replay. No external process, socket,
native FFI or durable state should be expected. Imports are limited to
single-file compiler inputs. Display uses the language's print support.

For a browser session run `tep playground --open` after installing the
component. A development build can serve `target/playground` from this
checkout or accept `--dir PATH`. The server listens on IPv4 loopback
and serves four static files. Submitted code stays in the browser. A
disposable worker runs the Rust parser, checker, formatter and interpreter
compiled to WebAssembly. Its host supplies input and captured output,
a zero clock and empty environment. It receives no filesystem or network
capability. Limits are 65,535 input bytes including the request mode, 128
MiB Wasm memory, 1 MiB response, a million interpreter steps and five
seconds per worker after compiler loading. Saved snippets use browser
local storage per origin. Pick a fixed `--port` to reuse them.

## Verify behavior

Place inline tests beside functions. Add consumer files under `tests/`.
A fixture is a zero-argument function. The harness introduces the local
name `fixture` with the returned value. It runs inside each case so ordinary
ownership and destruction rules apply. Here is a complete test file.

```tep
fn offset() -> i32:
    return 10

@fixture("offset")
@cases("-1,0,3")
test "add a positive offset":
    assert(sample + fixture > sample)

@property("42")
test "twice an integer is even":
    assert((sample * 2) % 2 == 0)

@should_panic
test "precondition":
    panic("outside range")

@snapshot
test "output":
    print("ready")
```

`@cases` accepts up to 64 distinct decimal i32 values. Each makes an
isolated case. `@property` runs one case with 64 i32 inputs including
0, −1 and 1 plus a repeatable sequence of signed 16-bit values from a u32
seed. Reports include the seed. There is no shrinking. `@should_panic`
requires a failed process and the tep panic prefix. `@should_fail` accepts
another unsuccessful exit too. Timeouts and compilation errors always fail.

```sh
tep test --update-snapshots
tep test --filter offset
tep test -j 4 --timeout 10 --coverage
tep test --message-format json
tep test --doc
tep test --watch
```

Review changes to the adjacent `.snap` files before committing. Snapshots
compare stdout bytes. Test compilation is sequential, execution may run
in parallel. Use distinct fixture paths and ports. Timeouts in seconds
apply to each direct child, not its descendants. Report capture rejects
streams over 8 MiB after execution. Isolation here protects other tests
from a panic. It does not sandbox hostile code. Coverage counts emitted
user functions entered on a native 64-bit target. Generic specializations
can count separately. It does not measure branches, lines, uninstantiated
items or dependencies. JSON mode emits one event per line.

Write Markdown on `##` lines above a public declaration. Include fenced
`tep` examples. Test them with `tep test --doc`. Plain statements are
wrapped in main, and the package library is imported when available.
Use `tep,no_run` for compilation only and `tep,ignore` for fragments.
`tep doc --versioned --serve --open` writes versioned pages under
`build/doc` and serves them locally. For a whole workspace omit
`--versioned`. The API includes source pages, trait implementations,
loaded dependencies and search. Copy examples into the REPL or editor.
Browsing never executes the documentation.

## Build and measure

Set `profile = "release"` under `[workspace]` for a shared default.
An explicit CLI choice overrides the selected target profile, which
overrides the workspace profile. `tep build --workspace -j 4 --timings -v`
reports target progress, elapsed time and artifact reuse. `tep watch`
rebuilds on source or manifest changes. `tep clean` removes matching
receipted outputs. Use `--reproducible` to replace build-machine paths in
panic sites and DWARF with `/tep/...`. Use matching compiler, libraries,
toolchain and target. Remap the virtual source root in your debugger.
External inputs and linker metadata can still change binary bytes.

`tep bench --warmup 3 --samples 20 --message-format json` builds the
executable once, uses release by default and times complete processes
with empty stdin and discarded stdout. Pass arguments after `--`.
The JSON includes timings in milliseconds, median, mean, population
standard deviation and the change from the last median. A baseline
lives in `build/bench/PROFILE` and is keyed by arguments and configuration.
A positive change means longer wall time. Avoid benchmarking programs
with destructive side effects. This measures startup too. Performance
tuning and controlled comparative measurements belong to 0.9.

## Reproduce a local delivery

Run `python3 scripts/ecosystem.py` after a release build. The exercise uses
[the weather station sources](../../examples/ecosystem/README.md), a fresh
prefix, two library publications and two generated consumers. It checks
rollback, documentation examples, a live unsaved LSP diagnostic, GDB locals,
API serving, a release executable, an AArch64 object, archive verification
and a frozen run after disconnecting the local registry and cache.
By default it removes the disposable environment. Pass `--keep NEW_DIRECTORY`
to retain the local applications and read-only sample data after validation.
For a real editor exercise use the
[VSIX integration test](editor.md#reproduce-the-tests) separately.
