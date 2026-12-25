# Command line and builds

[Handbook](../../README.md) · [Packages](packages.md) · [Diagnostics](diagnostics.md)

The `tep` executable owns the developer workflow. This page sets the target contracts. See [implementation status](../../PROGRESS.md) for available commands and restrictions.

## Using the experimental driver

The verified driver host is x86-64 Linux. Run `tep target list` to discover
the built-in triples and `tep target info TRIPLE` to inspect an ABI. The
[cross-compilation guide](cross-compilation.md) explains local registration,
the C driver, sysroots, runners, repeated `--target` builds and the package
settings used by documentation and editor diagnostics.
Use `tep help` and `tep help COMMAND` to check implemented options.
For core-only board images, pass `--target path/to/board.toml` to `build` or
`check`. See [freestanding builds](../systems/embedded.md#build-and-boot-the-x86-64-demonstrations).
For x86-64 use `--target-cpu x86-64` or `x86-64-v2`, `x86-64-v3`, `x86-64-v4` on
`build` or hosted `run` to select a minimum CPU for LLVM code generation.
Ensure the destination supports all selected instructions and register state.
This flag does not insert runtime dispatch. See [hardware support](../systems/hardware.md) for neon, rv64gcv and simd128.
In a package, `tep add math --path ../math --requirement '^0.1'` adds a local
library and `tep remove math` removes it. The path is relative to the invoking
directory and is recorded relative to the manifest. Resolution precedes both edits.
Use `-p NAME` or `--package NAME` at a [virtual workspace](packages.md#workspaces)
root to select a member. Use [the registry guide](packages.md) for
`tep registry init`, `tep add NAME`, search, publication, withdrawal,
vendoring and verification. See [installation](install.md) for toolchains
and [the ecosystem guide](ecosystem.md) for templates, interactive sessions,
test attributes, timeouts, coverage, benchmarks and watch mode.

`tep expand FILE` prints a standalone file after local [macro](../reference/macros.md)
substitution. Use `tep expand` in a package for imported macros. Expansion
does not run the program or print generated derive bodies. Use `tep check`
for semantic checks.
`tep doc` includes generated implementation signatures. The editor shares
the parser and compiler diagnostics, including expansion sites. Renaming
template fragments across expansions is outside the supported editor subset.

`tep fmt --width 72 FILE` changes the preferred breaking width for argument
lists (32–512, default 96). The formatter preserves tokens and comments,
and long literals can exceed this width. Add `--check` to avoid writes.
`tep lint --missing-docs` adds W0902 for undocumented public declarations
and methods in the target file. `--deny-warnings` makes warnings fail CI.

`tep doc` checks the library root, or the executable root when no library exists,
and writes `build/doc/index.html` (plus submodule pages, source links, trait
impl listings, and a virtual workspace index page in 0.3.0-dev.2). In file mode
it uses the named source. Use `--out-dir` to choose another directory. The page
includes public signatures, documentation comments, public fields, variants,
trait members and public inherent methods. The local search field filters
declarations by all typed words. Re-exports are shown as imports.
`tep test --doc` compiles and runs ```` ```tep ```` examples extracted from
documentation comments. Use `tep doc --versioned` for a single package
and `tep doc --serve --open` to browse generated pages on loopback.

`tep lsp` uses framed JSON-RPC on standard input and output with UTF-16 positions.
It accepts full and incremental document updates and provides diagnostics, formatting, declaration
and dot completion, document symbols, `workspace/symbol`, hover,
`textDocument/references`, `textDocument/prepareRename`, and definition lookup
powered by a read-only checked workspace index (`tools/tep/src/lsp/index.rs`)
covering cross-file and cross-package declarations.
For existing local files the server checks the package entry with unsaved
buffers overlaid on disk sources, including path dependencies. It publishes
versioned diagnostics for open files reachable from that entry. It never
writes a lockfile, builds native code or runs a project. Unresolved projects
and new files can fall back to syntax diagnostics. Rename checks ordinary functions and unshadowed locals in affected targets.
The [editor guide](editor.md) covers the limits of rename, extraction,
hints, selection, semantic tokens, imports and macro inspection.
The [TextMate grammar](../../editors/tep.tmLanguage.json) provides syntax highlighting.

## From one file to a package

```sh
tep check hello.tep
tep run hello.tep
tep build hello.tep --release
tep new inventory
cd inventory
tep check
tep test
tep run -- sample.txt
tep build --release
```

File mode selects exactly the named source and the toolchain libraries. It ignores enclosing manifests, never resolves project dependencies and places temporary compiler products in a user cache. An explicit file build writes the named executable beside the source unless `--out-dir` overrides it. Refuse to overwrite a source or unrelated user file.

Without a source argument, discover the nearest `tep.toml` walking up from the working directory, stopping at a filesystem root. `--manifest-path` selects a manifest directly. Resolve the workspace as described in [packages](packages.md). Commands report which package and target are selected when several candidates exist.

## Command contracts

The rest of this chapter includes design goals. Run `tep help COMMAND`
for the precise flags currently available. In particular `tep update`
refreshes the selected project graph. Test JSON is a stream of events.
For the supported debugging commands see [native debugging](debugger.md).

| Command | Effect |
| --- | --- |
| `tep version --verbose` | Print toolchain, backend, host, supported editions and build identity |
| `tep help build` | Show syntax, examples, defaults and exit statuses |
| `tep new NAME` | Create a new directory, manifest, executable source and ignore rules |
| `tep init --lib` | Initialize a library in place without overwriting existing files |
| `tep check` | Resolve dependencies, parse, type-check and check ownership without native linking |
| `tep build` | Compile and link selected artifacts, skip fresh work |
| `tep run` | Build and run one executable, passing arguments after `--` unchanged |
| `tep test` | Discover, build and run selected tests |
| `tep fmt` | Format selected source files, preserving comments |
| `tep lint` | Report semantic and policy warnings after checking |
| `tep doc` | Generate browsable public API documentation locally |
| `tep add NAME`, `tep remove NAME` | Edit direct dependencies and resolve the lockfile transactionally |
| `tep fetch` | Populate dependency cache without building |
| `tep update` | Reconsider versions in the selected graph |
| `tep tree` | Explain resolved dependencies, versions, features and duplicate packages |
| `tep clean` | Remove only products recorded under the selected build directory |
| `tep lsp` | Serve editor requests over standard input and output |

`tep build --emit` accepts `tokens`, `ast`, `typed`, `mir`, `ir`, `asm`, `obj`, `header` or `link-map` where applicable. Each stops at the necessary stage unless combined with an ordinary artifact request. Internal textual formats are diagnostic aids and may change between toolchain versions.

### Shared options

- `--package NAME` selects a workspace member. `--workspace` selects all eligible members. `--bin NAME` and `--lib` narrow targets.
- `--target TRIPLE` selects a target description. `--profile NAME` selects build policy. `--release` abbreviates `--profile release`.
- `--features a,b` enables declared additive capabilities. `--no-default-features` disables the selected root's default request.
- `--locked` prevents lockfile changes. `--offline` prevents network use. `--frozen` combines both. Missing cached inputs then cause an actionable error.
- `--jobs N` limits parallelism. `--message-format json` emits structured events. `--color auto|always|never` controls human output.
- `--out-dir PATH` selects a destination. `--verbose` shows resolution choices, build actions and cache misses.

Reject flags that conflict or do not apply to the selected command. Unknown flags must not be forwarded to a child before `--`.

## Profiles

| Profile | Optimization goal | Debug information | Typical use |
| --- | --- | --- | --- |
| `dev` | Fast compilation, local simplification | Full | Edit and run |
| `test` | Short test iteration | Full | Unit and integration tests |
| `release` | Throughput, inlining and dead-code elimination | Line tables by default | Shipping or measuring |
| `size` | Minimize linked image size | Separate when supported | Constrained targets |

All profiles keep checked arithmetic, bounds checks, assertions and abort-on-panic semantics. A proven redundant check may disappear. An optimizer cannot change a defined error into undefined behavior. Link-time optimization and CPU tuning are separate options. Portable release builds must not inherit host-specific instructions without an explicit request.

See [native build modes](../performance/MODES.md) for release O2 and O3,
host CPU tuning, ThinLTO, full LTO and LLVM profile collection and use.
The guide also describes the development linker and cache restrictions.

### Output tree

```text
build/
    <target>/
        dev/
            bin/
            lib/
            deps/
            incremental/
        release/
            bin/
            lib/
    doc/
```

Generated headers accompany C library artifacts. Write completed outputs by atomic replacement when supported. A failed build must never mark an incomplete artifact fresh. A prior executable may remain on disk, but `tep run` never launches it after a build failure.

### Compile-time flags

Repeat `--cfg NAME` to enable [conditional declarations](../reference/constants.md). For example, `tep check app.tep --cfg wide --cfg trace` enables both flags. Built-in target facts use a reserved `target_` prefix. Changing the flag list invalidates the pre-frontend cache.

### Incremental builds

Cache keys include the compiler and library build identities, source content, dependency interfaces and required generic bodies, target, active features, profile, code generation flags and relevant native link inputs. Keep diagnostic spans tied to the current source. An implementation-only edit can reuse downstream checking when the exported interface is unchanged. Recompile downstream specializations when their generic bodies change.

In 0.3.0-dev.2, project builds use a receipted pre-frontend BLAKE3
fingerprint cache (`tools/tep/src/cache.rs`) keyed by compiler version, host
object digest, Clang version, dependency graph, profile, emit kind, target
paths, and source digests. An unchanged rebuild skips parsing, checking, IR
emission, and Clang (15.97 ms warm vs 307.04 ms cold on `examples/apps/jsonfmt`).
In 0.4.0-dev.1 single-file builds also check a receipt before running the frontend. Metadata lives under `$XDG_CACHE_HOME/tep/incremental`, falling back to `$HOME/.cache/tep/incremental` or the temporary directory. The output and its receipt must both match. Package tests discover inline tests in imported submodules.

For cross-compilation validate the target library, linker and ABI configuration before expensive code generation. A build can succeed without a runner. `run` and `test` on a non-host target require a configured runner or `test --no-run`. Never silently run a host substitute.

## Testing

```tep
fn square(n: i32) -> i32:
    return n * n

test "a negative squared is positive":
    assert(square(-3) == 9)
```

Inline tests can access private module members. Each `tests/*.tep` integration file is a separate consumer of the public library. Test labels must be unique within a module. A test passes on normal completion and fails on panic, abnormal termination or a harness failure. Tests are absent from ordinary artifacts.

```sh
tep test --filter negative
tep test --no-run
tep test --release
tep test --doc
tep fmt --check
tep lint --deny-warnings
tep build --release --frozen
```

The hosted harness isolates execution by process so one panic cannot hide later failures. Capture standard streams and show them on failure. Sort reported results by qualified name regardless of execution order. Print any random seed used. Documentation tests run fenced `tep` blocks in documentation comments. Use `tep,no_run` to check without executing or `tep,ignore` to skip a fragment. Ordinary handbook fragments are examples and need individual fixtures before execution.

## Editor and automation contract

The language server shares the frontend and package graph with `check`. It should support diagnostics on unsaved files, hover types, go to definition, references, completion, rename, formatting, quick fixes and optional inlay hints for moves and inferred types. Skip native compilation during ordinary editing. Cancel stale requests and never apply an edit to a different source version.

| Status | Meaning for tool commands |
| --- | --- |
| 0 | Success |
| 1 | Source, test, lint or formatting failure |
| 2 | Usage, manifest or configuration failure |
| 3 | Resolution, input/output or external tool failure |
| 4 | Internal compiler failure, include a report identifier |

After successful launch `run` forwards the child's exit status where the host permits. JSON output distinguishes a child exit from a tool failure. In human mode diagnostics go to standard error. Keep a running program's output streams separate from build progress.
