# Skipping an empty GlobalDCE pass

[Runner](dce.py) · [Summary CSV](../results/linux-x64-dev2/dce.csv) · [Tool measurements and artifact checks](../results/linux-x64-dev2/dce.json.gz) ·
[Initial experiment](../results/linux-x64-dev2/dce-pilot.json.gz)

The [native driver study](backend.md) put the cost of a separate
`opt -passes=globaldce` near 8 ms. A second experiment used actual Linux
dev builds with DWARF. Its four small live programs spent 8.42–9.04 ms
in `opt`. Skipping it saved 8.58–8.90 ms between process medians. Even
the slightly slower parsing of textual IR left most of that gain intact.

## When the pass can be skipped

The compiler still checks and emits the whole program. For a Linux host
debug executable in the dev or test profile, the driver recognizes a
restricted subset of its own LLVM output up to 512 KiB. The only supported
definitions are the executable entry, internal tep functions and private
string constants. The driver records direct calls and string references,
then removes the definitions reachable from the entry using an explicit
worklist. Any remaining definition requires LLVM pruning. This handles
both live recursion and disconnected recursive components without
recursive traversal. Unsupported symbol uses, indirect calls and other
globals take the normal path. Large inputs avoid the extra scan.

This test is sufficient for the emitter's supported forms. It does not
try to resolve function pointers or infer whether a branch can be taken.
An extra opt invocation is safe when recognition fails. Shared libraries,
other targets and release and size optimizations keep their existing
behavior. Clang still uses the same target, PIC, section and optimization
flags. The linker still garbage collects sections.

## Checks

The runner intercepts the real compiler invocations to save the debug IR,
runtime object, selected object and selected executable. Plain `--emit ir`
would lose the debug metadata. It replays both paths separately and
compares bytes, disassembly, debug info, line tables, stdout, stderr and
exit status. Every selected object and executable must match the usual
opt plus Clang output and pass `llvm-dwarfdump --verify`.

| Inputs | Compiler choice | Observation |
|---|---|---|
| hello, add, two, many, recursive, checked, generic, match_expr | Direct Clang | The two paths produced byte-identical objects and executables, including debug information. |
| closures, functions | Keep opt | Both paths happened to match. Function addresses require the conservative path. |
| dead, cycle | Keep opt | Forcing direct Clang changed the object, retained discarded debug subprograms and changed line tables. |

For the last two inputs even the linked machine instructions and program
output matched. Link-time section removal left one invalid subprogram
range for the unused helper and two for the dead recursive pair. This
is why simply deleting the LLVM pass would break debugging.

## Measurement

The final run used Linux x86-64, Clang 23.1.7, CPU 4, seed 73595 and
two discarded warmups followed by 20 randomized pairs per case. Each
process measurement uses the small native launcher from the v0.9 harness,
from fork to wait. The first path sums the two elapsed times per trial.
The controls time external tools only. The IR scan, compiler frontend,
link, test wrappers and output comparisons are outside these numbers.
Every timed object must equal the corresponding checked object.

| Input | opt + Clang ms | Direct ms | Saved ms | Ratio | Interval |
|---|---:|---:|---:|---:|---:|
| hello | 21.19 | 12.95 | 8.24 | 1.64× | 1.59–1.69× |
| two | 22.00 | 13.34 | 8.66 | 1.65× | 1.57–1.73× |
| many | 22.41 | 13.40 | 9.01 | 1.67× | 1.60–1.74× |
| recursive | 22.88 | 13.74 | 9.14 | 1.66× | 1.56–1.72× |
| dead | 21.44 | 13.12 | 8.32 | 1.63× | 1.57–1.73× |

Each ratio interval divides opposite endpoints of 99% sign intervals
for the two medians, giving at least 98% coverage per comparison by the
union bound. Raw pairs contain nanoseconds and peak KiB. For the combined
path peak means the higher peak of the two sequential processes.
The dead helper is a negative control. Its apparent speedup cannot be
used with correct DWARF.

## Reproduce

Run on a Linux x86-64 host with Clang, opt, llvm-objdump, llvm-dwarfdump
and GCC installed. Pick an available CPU and a fresh result path.

```bash
mkdir -p target/dev2
flock target/dev2/hardware.lock cargo build --locked --release -p tep
flock target/dev2/hardware.lock python3 benchmarks/v09/dev2/dce.py \
  target/release/tep target/dev2/dce-local.json.gz --cpu 4
```
