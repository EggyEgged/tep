# dev.5 application and codec experiments

[Release study](DEV5.md) · [API guide](../systems/structured.md) · [Pilot traces](../../benchmarks/v09/results/linux-x64-dev5/apps-pilots.json.gz) · [Differential runner](../../benchmarks/v09/dev5/apps_oracle.py)

The experiments below guided implementation. They ran on CPU 8 of the
development machine while other builds were active. Their baselines
varied with load. Use the separate release study for final timings,
memory comparisons and win counts.

## Where the work went

The initial rank combined removable work, confidence in the diagnosis
and the chance of introducing an observable change.

1. Replace owned CSV tables with callbacks on borrowed fields. The
   32,768-row input has 98,304 fields, yet the output needs just three
   accumulators. In 1,832 SIGPROF samples, 368 fell in buffer construction
   and reserve, 788 in shared or unsymbolized code and 387 in main.
   Library samples alone do not identify a particular allocator.
2. Validate and reformat JSON directly. On 4,096 records, 291 of 689
   samples fell in the recursive parser and 91 in tree emission. The
   formatter needs token boundaries and the grammar stack. It never
   looks up a member by name.
3. Combine a borrowed word iterator with ASCII-folded lookup. The
   32,768-line corpus contains 517 distinct keys. In 3,080 samples,
   488 fell in reserve, 851 in shared or unsymbolized code, 115 in
   the line scanner and 1,376 in main.
4. Bypass document construction for flat typed integer arrays. For 128
   integers, dev.4 made 291 allocation requests and peaked at 16,813
   requested bytes. The decoded vector alone requires 1,024 bytes on
   this host. The workload also owns input and compact output.
5. Test lower-cost line input for calc. It already evaluates expressions
   directly, with bounded recursion and no expression tree. Each of
   4,096 requests still requires an observable prompt, read and result.

Dividing the 863,386 CSV input bytes, 543,120 JSON bytes and 1,101,255
word bytes by the [historical streaming rate](BOTTLENECKS.md) of
29.55 GB/s gives 29, 18 and 37 µs for one read of each input. Those
are illustrative transfer budgets. Real processes also launch, fetch
and validate the file, carry state across tokens, convert numbers or
probe a map and emit results. A scan alone cannot predict CLI time.

## Application pilots

Each row compares the portable executable from the archived dev.4 run
with a development build on the largest dev.4 fixture. The optimize
helper used two warmups, nine runs, exact stdout checks and its 95%
bootstrap interval. The helper's inherited process RSS is unsuitable for
these small executables. Use the independent RSS pass for that metric.

| Application | dev.4 median | Candidate median | Ratio and interval |
|---|---:|---:|---:|
| csvstats, borrowed visitor | 18.46 ms | 7.58 ms | 2.44× [2.38, 2.47] |
| jsonfmt, direct formatting | 10.70 ms | 5.49 ms | 1.95× [1.76, 2.04] |
| wordfreq, iterator and folded lookup | 34.19 ms | 12.38 ms | 2.76× [2.74, 2.86] |

Follow-up SIGPROF runs on the same fixtures used 100 processes each.

* **CSV.** The initial candidate spent 139 of 421 samples in decimal
  parsing, 64 in the callback and 165 in main. The visitor passes views
  directly for unquoted fields and simple quoted fields. Doubled quotes
  require decoding. One scratch buffer serves successive fields.
  The next pilot, with a block ASCII validation experiment, took
  7.97 ms against a 24.40 ms baseline. Such baseline drift precludes
  attributing a timing benefit to that experiment. The release runtime
  shares its UTF-8 validator. The general owned table now uses the
  same scanner, with a capacity hint after the first valid row.
* **JSON.** The formatting profile placed 54 of 85 samples in
  `Reader.value` and 12 in `flush_to`. These few samples indicate where
  further profiling should focus. The scanner copies spans between
  whitespace edits and keeps scalar spellings, including escapes. The
  grammar and node count are shared with `parse`. Inputs still have to
  fit the 4 MiB document limit and the formatted output is buffered.
* **Words.** Follow-up samples concentrated in main, 845 of 857,
  including inlined scanning and probing. Repeated words no longer
  require an owned lowercase key. The table and input must still coexist.
  The example retains the original five-pass ranking and tie behavior.
* **Calculator.** A private Linux trial replaced per-byte stdio locking
  with one stream lock and unlocked reads, leaving prompt and result
  flushes in place. In 20 shuffled runs after three warmups the original,
  current runtime and trial medians were 12.898, 12.715 and 12.601 ms.
  This 0.9% incremental difference has no demonstrated separation. The
  trial would also change how concurrent readers share stdin. It was
  discarded. The application still passes ownership of each line to its
  parser. The interactive protocol prevents deferring prompts to EOF.

## Typed JSON and owned CSV pilots

The existing library kernels include construction, checksums and drops.
These portable runs used input seed 913, two warmup rounds and 11
shuffled measured rounds of 256 calls. Timings below are medians in µs.
Each stage had its own paired dev.4 reference. The table uses the second
reference and shows both candidate medians. Heap figures come from
separate instrumented binaries. The pilot did not yield usable hardware
counters.

| Kernel and N | dev.4 | Stage 1 | Stage 2 | Requests, dev.4 → 1 → 2 | Peak live bytes, dev.4 → 1 → 2 |
|---|---:|---:|---:|---:|---:|
| JSON 128 | 20.93 | 7.04 | 6.64 | 291 → 28 → 15 | 16,813 → 2,560 → 2,308 |
| JSON 256 | 41.38 | 13.12 | 12.86 | 550 → 31 → 16 | 33,565 → 5,120 → 4,612 |
| JSON 512 | 81.17 | 25.51 | 25.14 | 1,065 → 34 → 17 | 67,067 → 10,240 → 9,220 |
| CSV 128 | 41.48 | 40.03 | 39.75 | 595 → 533 → 533 | 16,920 → 16,856 → 16,856 |
| CSV 256 | 84.46 | 81.29 | 79.77 | 1,173 → 1,047 → 1,047 | 33,816 → 33,688 → 33,688 |
| CSV 512 | 169.04 | 159.28 | 159.27 | 2,327 → 2,073 → 2,073 | 67,608 → 67,352 → 67,352 |

Stage 1 decoded integer tokens directly into the typed vector and wrote
integers into the final output with `String.push_display`. The short
profile produced no samples after this change, so the follow-up used
4,096 calls per process for 30 processes. Of 781 samples, 316 fell in
the vector and scalar fast paths, 145 in the kernel and 45 in reserve.
Stage 2 counted commas after the first successful integer to reserve
exact vector space and used a lower bound on the remaining output size.
The main benefit over stage 1 was eliminating another 13 requests
at 128 elements. The resulting 2,308-byte peak is 1,284 bytes above
the decoded vector alone, including both text buffers.

At most 99,999 integer elements of at most 20 bytes plus punctuation
fit below 4 MiB and satisfy the 100,000-node cap. Any unsupported syntax,
out-of-range value, mixed type or uncertain parse returns to the general
parser before reporting errors. Existing user implementations keep their
ordinary callbacks. Input validation precedes custom deserialization,
and ordinary serialization preserves deferred array limit checks.

The owned CSV result still needs a vector per row and a string per
nonempty field. In 504 stage 1 samples, 198 fell in shared code, 100
in buffer setup and 79 in writing. Stage 2 passes a capacity hint at
each row boundary, avoiding a fixed cutoff for wide tables. The larger
structural gain requires the visitor API when the application can consume
fields immediately. A chunk decoder also handles partial records,
including split CRLF, escaped quotes and embedded newlines. It releases
staging buffers after fields or records longer than 64 KiB. A single
unfinished record still needs space proportional to its size.

## Reproduction and checks

```sh
python3 benchmarks/v09/dev5/apps_oracle.py
python3 tests/runtime/text_differential.py --base target/dev5/base/target/release/tep
cargo test --locked -p tep --test streams
target/release/tep run --release tests/runtime/typed_limits.tep
```

The app oracle rebuilds each example from its own source tree and compares
exit status, stdout and stderr. The development run matched 79 calculator,
149 CSV, 328 JSON and 79 word-count cases, including large files and
invalid UTF-8, plus 1,110 integer inputs. The text oracle matched 23,133
inputs. [Chunk tests](../../tests/runtime/borrowed_codecs.tep) exercise
every UTF-8 split of a multiline record. [Callback tests](../../tests/runtime/custom_json.tep)
check exact order and failure behavior. [Limit tests](../../tests/runtime/json_array_limits.tep)
exercise delayed size and depth errors and serializer precedence. The
[integer limit test](../../tests/runtime/typed_limits.tep) checks 99,999
versus 100,000 items and exactly 4 MiB versus one extra byte.

The pilot archive contains raw kernel timings, sampler histograms, command
summaries and the discarded line-input trial summary. Development runs
overlapped other work. The release study preserves the final samples
separately.

## Follow-up on the release links

The [application supplement](../../benchmarks/v09/reports/linux-x64-dev5/SUPPLEMENT.md)
includes the large native IR heap runs and separate portable profiles.
In the calculator, 16,384 expressions need six successive input capacities
from 1 through 32. The final quit line adds three more requests.
The result is 98,307 allocations even though the expression parser
itself borrows the owner and has no per-node heap. Of 683 samples,
514 were in shared or unsymbolized code. That count alone cannot tell
how much libc time went to input, allocation, output or formatting.

The [line experiment](../../benchmarks/v09/dev5/line_probe.py) delayed
allocation until the entire short line had been staged, then reproduced
the ordinary power-of-two capacity including a possible final CR.
The same native application IR and prompt flushing gave 18.44 → 14.34 ms
in 20 shuffled rounds. The [archive](../../benchmarks/v09/results/linux-x64-dev5/line-probe.json.gz)
also records the decisive failure case. If the first allocation fails
while reading `abc\nXYZ\n`, the existing API leaves b as the next byte
and the trial leaves X. The trial was rejected. A new API accepting
caller-owned capacity can define what happens on partial input.

The release JSON CLI produced just two SIGPROF samples in 60 launches.
No reliable hotspot inference is possible from those two samples.
The earlier pilot and the separate repeated typed JSON kernel supply
the more informative observations.
