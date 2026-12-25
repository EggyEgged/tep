# Native driver experiments

[Raw trials and commands](../results/linux-x64-dev2/backend.json.gz) ·
[Summary CSV](../results/linux-x64-dev2/backend.csv) · [Runner](backend.py)

## Isolating the driver

The matched block uses the unmodified `dc2dc0a` checkout and the same checkout
with the driver changes, module probes, trivia keys and backend phase hooks.
Both used Cargo release with `CARGO_PROFILE_RELEASE_LTO=false` and
`CARGO_PROFILE_RELEASE_INCREMENTAL=true`. This isolates the driver while
the semantic engine, ownership checker and lexer were being developed.
The final workspace measurements include those other changes and use
the normal release profile. The private driver snapshots were local build
artifacts. Digests identify the exact binaries in each block.

The Linux launch helper pins execution to CPU 4 on the i5-13420H and times
fork through wait using a monotonic clock. Each block randomizes tool order
with seed 913, drops two warmups and retains 20 observations per tool. Each
trial uses a new output path and warm OS pages. The sequence builds the
release hello program, builds again, appends an ordinary comment after its
last newline, then changes the printed string. Every executable runs outside
the compilation timer. Its stdout must match, and unchanged and comment
edit binaries must equal the first build byte-for-byte.

| Matched boundary | dev.1 ms | Driver isolate ms | Ratio | Conservative interval | Peak KiB before → after |
|---|---:|---:|---:|---:|---:|
| Fresh output | 94.93 | 87.28 | 1.09× | 1.05–1.16× | 78,956 → 78,970 |
| Unchanged | 11.22 | 2.57 | 4.37× | 4.06–4.62× | 53,456 → 8,196 |
| Trailing comment | 54.29 | 2.54 | 21.38× | 20.42–22.84× | 53,464 → 8,324 |
| Changed output | 94.86 | 86.31 | 1.10× | 1.05–1.17× | 78,946 → 78,948 |

The intervals divide opposite endpoints of two 99% sign intervals, giving
at least 98% coverage per comparison by the union bound. The RSS column
is median Linux wait4 peak, the maximum individual process in each tree.
It cannot estimate simultaneous resident pages summed across processes.
The CSV also includes p95 and p99. With 20 observations the upper tail
is descriptive only.

## Decisions and remaining costs

1. `clang --version` occupied 9.63 ms against 11.22 ms for the whole
   receipt path. Removing that subprocess suggested a practical budget
   around 1.6 ms before additional validation. The first pass moved
   discovery to compiler construction, checked the installation on each
   invocation, validated metadata from a single read, tracked path probes
   and preserved receipts. It also reused outputs across proven trivia
   edits. The first exploratory block went from 12.11 to 4.03 ms unchanged.
2. The first installation check also streamed 5.77 MB because the linker
   listed archives via `/usr/bin/../lib64`. Rechecking direct tool contents
   and using the same trusted package file identities for all indirect
   inputs reduced that to about 2.3 MB. At the dev.1 measured 29.55 GB/s
   this costs at least 0.08 ms for one streaming pass before hashing and
   metadata. A second interleaved block gave 11.26 → 3.93 → 2.58 ms.
   The first two exploratory blocks compared normal dev.1 thin LTO with
   local driver builds without LTO. The matched comparison above controls
   that difference. A separate 25-run skill helper check measured 11.32
   → 2.79 ms for unchanged output, with matching stdout and a separate
   successful binary comparison.
3. A single Clang compile-and-link driver invocation took 38.00 ms.
   Explicit integrated cc1 took 38.26 ms. Object and link controls took
   13.54 and 25.29 ms separately. The small difference does not justify
   a second code path. GCC driving the link took 17.25 ms and Clang with
   LLD took 20.87 ms. GCC happened to emit identical bytes here. LLD
   changed the binary layout. Neither result establishes compatibility
   for all platforms, libraries and runtime search policies. The driver
   keeps the selected platform linker, O3 and the debug pruning pass.
   The separate global DCE control took 7.92 ms on hello IR without
   debug metadata. The controls exclude frontend work and measure only
   this external toolchain. An integrated backend could have different costs.

## Cache safety and portability

- The driver build script hashes compiler sources, libraries, runtime and
  lockfile. On a compatible native Linux source build it asks the system
  loader for tool dependencies and probes the linker's dependency file.
  The fast path requires the same system tools, direct tool contents,
  root-owned non-group-writable and non-world-writable package files,
  device and inode identities, sizes and nanosecond change times. This
  assumes a trusted system installation. A hostile filesystem or privileged
  system administrator falls outside that trust boundary.
- A missing probe, changed installation or distribution moved to a different
  host disables linked-product reuse. Portable object and assembly builds
  retain version and driver discovery. Opaque wrappers, explicit external
  libraries, boards, SDKs, alternate library searches and custom linkers
  bypass affected fast paths. The default host uses the embedded prebuilt
  runtime. Other SDKs can change transitive headers, so their runtime
  objects are private to each build. Cross links can therefore take longer.
- The cache validates source digests, successful and missing import probes,
  outputs, companion headers and metadata. Ordinary printable ASCII comment
  replacements of the same byte length and trailing blank or comment
  lines can preserve the key. A changed file must lex cleanly. Warnings,
  macros, format literals, documentation comments, a BOM or files over
  128 KiB prevent trivia reuse for affected inputs. Changes to code spans
  invalidate this shortcut. Other inputs use full checking.
- Unix publishers lock the containing directory briefly around validation
  and replacement. Staging and compilation remain outside the lock.
  Corrupt cache metadata is ignored and left untouched. An interrupted
  output/receipt pair or an edited output fails closed. The user-visible
  artifact and receipt are separate renames, so crashes can still require
  inspection. This coordination does not extend to unrelated external
  writers.

## Reproduction

Use distinct driver basenames and fresh output names. The script takes two
or more archived or current drivers. The following repeats the design with
the current full compiler and the saved dev.1 binary. Run in isolation
from builds and other benchmarks.

```bash
mkdir -p target/dev2
flock target/dev2/hardware.lock python3 benchmarks/v09/dev2/backend.py \
  target/dev2/backend-local.json target/dev2/tep1 target/release/tep
cargo test -p tep --locked --bin tep --test incremental --test packages --test cross
```

The matched driver isolate passed the three cache unit tests, four
incremental tests, nine package tests and three cross tests. The subsequent
changes to stage runtime objects privately and require intermediate probes
to remain regular files belong to the final workspace validation.
