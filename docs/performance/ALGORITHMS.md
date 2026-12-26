# Algorithm choices in tep 0.9.0-dev.5

[Release results](DEV5.md) · [Collection proofs](DEV5_COLLECTIONS.md) · [Numeric proofs](DEV5_FORMAT.md) · [Codec and CLI experiments](DEV5_APPS.md) · [Memory](MEMORY.md) · [Regression ledger](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md)

## Where removing work helped

The starting point was the working dev.4 compiler and its existing
library, including uncommitted changes. The [inventory](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md#competitive-gaps-by-kernel)
accounts for each of the old time comparisons. Its [underlying data](../../benchmarks/v09/results/linux-x64-dev5/gaps.csv)
also tracks old heap outcomes, current absolute differences and counters.
The ranking below prioritizes work that can be removed across ordinary
calls. Confidence refers to the proposed mechanism. Risk includes
lifetime, failure and ordering changes. Later alternatives in a row
have less evidence or require a broader contract.

| Measured cost in dev.4 | First choice | Expected effect, confidence, implementation risk | Other candidates in priority order |
|---|---|---|---|
| 778 requests per 256 interpolations | Prove a bounded nonescaping owner | Remove all 778, high, high | Write directly to the tail, split wide conversion, pre-size owned strings |
| 192.65 µs to sort and compact 4,096 integers in the paired study | Specialize by type and range | Replace comparisons with linear work on narrow ranges, high, medium | Detect runs, partition broad keys, specialize deduplication, test block or SIMD partitions |
| 291 requests for 128 JSON integers | Decode into the destination vector | Remove per-node owners, high, high | Serialize directly, reuse token spans, scan structural bytes in groups |
| Three aggregates over 98,304 CSV fields | Borrow fields into a visitor | Avoid most of the table's memory, high, medium | Share scratch, reserve row width, stage one incomplete record, vectorize long quoted spans |
| 517 distinct words in 32,768 lines | Fold a borrowed query before insertion | Allocate keys only on misses, high, medium | Tokenize borrowed bytes, cache the computed hash, group metadata probes, fuse ranking passes |
| 234,893 instructions for UTF-8 construction and validation | Validate blocks without decoding scalars | One mask check per ASCII block, high, medium | Share file validation, inline reserved copies, specialize short copies, widen vector units |
| 195,612 instructions per 2,048 integer parses | Use a length bound for decimal arithmetic | Delete per-digit overflow checks for ≤19 digits, high, low | Precompute radix cutoffs, validate ASCII by subtraction, process digit groups |
| 65,536 B of slots per 1,024 hash keys | Lower proven vacant construction to bulk writes | Fewer instructions with the same layout, high, medium | Borrow queries, split metadata, vectorize probe groups, reconsider displacement |
| 4,096 prompts with visible flushes | Keep the expression parser single pass | No temporary expression tree, high, low | Improve decimal conversion, test locking once per line, batch output only where flushing is unobservable |

The local floor for an unused allocation is zero. The byte-volume
examples use an illustrative streaming rate of 30 GB/s, close to the
earlier host measurement. Reading 6,144 bytes once would then cost
0.205 µs. At an optimistic 64 B per cycle and 4.6 GHz, an L1-resident
scan alone would take about 21 ns. Building and checking the same
bytes costs more. Decoding all 2,048 integers must visit every valid
digit and maintain the accumulation order. Even one instruction per
input at six instructions per cycle and 4.6 GHz would take 74 ns,
an intentionally loose lower bound. The measured 130,766 instructions
would require 4.74 µs at that ideal issue rate before dependencies,
branch costs and frequency changes. Real forecasts must include the
consumer and allocations. The linked studies give separate budgets
for sorting, table setup, formatting and the applications.

## Text, search and scalar conversion

The [pilot archive](../../benchmarks/v09/results/linux-x64-dev5/text-pilots.json.gz)
contains shuffled 11-round samples after two warmups. Each round times
100 calls to the portable driver on logical CPU 6 with seed 913. The
first-call time is separate. The last four fields, when present, are
cycles, instructions, branch misses and cache misses per call. Profiles
use a separate 25,000-call SIGPROF process. Private development builds
and changing background load limit these samples to diagnosis. The
[main study](DEV5.md) provides the release estimates.

| Pilot action | Workload | dev.4 µs | Previous candidate µs | Trial µs | Decision |
|---|---|---:|---:|---:|---|
| Block validator | UTF-8 1,024 | 10.151 | 10.151 | 7.559 | Keep |
| Decimal length proof | Integer 2,048 | 10.878 | 10.855 | 8.946 | Keep |
| First-byte filter and substring helper | Find 1,024 | 3.601 | 3.580 | 1.949 | Keep |
| Inline copy after reserve proof | UTF-8 1,024 | 10.265 | 7.719 | 5.873 | Keep |
| Temporary local string header | Build 4,096 | 18.155 | 18.747 | 19.424 | Discard |
| Two four-byte moves for lengths 4–8 | Build 1,024 | 4.733 | 4.825 | 3.891 | Keep |
| Same copy | Find 1,024 | 3.571 | 2.143 | 1.080 | Keep |
| Same copy | Replace 1,024 | 11.799 | 12.813 | 8.021 | Keep |
| Separate two-, four- and eight-byte gates | Replace 4,096 | 45.335 | 31.212 | 33.163 | Discard |
| Single ASCII delimiter | Split 1,024 | 6.481 | 5.595 | 4.419 | Keep |

### Validate, then transfer ownership

The old conversion expanded a scalar decoder in emitted IR. A validity
check needs no scalar result. [The runtime](../../runtime/text.inc)
compares continuation positions to those implied by two-, three- and
four-byte leads. Carry represents up to three required continuations
in the next block. C0, C1 and F5–FF are invalid. E0, ED, F0 and F4
constrain the second byte to exclude overlong encodings, surrogates
and values beyond U+10FFFF. A block needs 16 accessible bytes plus one
for lookahead. The last bytes use the checked decoder. SSE2 is gated
by the compile target. The scalar path skips complete ASCII words via
an unaligned-safe memcpy. Ownership conversion still frees a rejected
buffer and returns the original owner on success. A known valid string
can count scalars by counting non-continuations.

The first version removed 62,602 instructions per small batch invocation.
Yet 42 of 184 profile samples still landed in the append routine. A
guarded inline copy removed another 36,866 instructions. The last text
pilot placed 95 of 129 samples in the caller and 33 in validation. A
wider validator would affect only the second part. The [boundary test](../../tests/runtime/utf8_blocks.c)
checks exact-length allocations, truncation and bad lanes under both
SSE2 and forced scalar compilation.

### Eliminate calls without changing buffer growth

A verified, exclusively borrowed scalar-vector extension has an
independent source slice. The fast path proves count ≤ capacity − length.
The allocated extent bounds all byte products. Publish the new length
only after the copy. The slow arm retains allocation, checked arithmetic
and the original error location. For variable byte lengths, unsigned
`length - 4 <= 4` holds precisely for 4–8. Copy the first and last
four bytes at alignment one. Overlapping destination bytes receive the
same source data on both writes. All other lengths retain ordinary
memcpy semantics. The 288-case [copy differential](../../benchmarks/v09/dev3/loops.py)
includes 144 forced failures. The [text differential](../../tests/runtime/fast_text.py)
also checks capacities, empty strings and embedded zeros.

The local-header experiment added about 62 instructions in the large
build trial. The extra width gates grew linked text from 86,548 to
87,492 bytes. Both failed to improve their motivating workload. A
two-pass exact-size join or replacement can reduce growth for large
inputs but may change the observable capacity, repeat a search and
move a failure ahead of another operation. No general growth policy
change was made. The optimized shared append applies to existing joins
and concatenations when their lowering reaches the proven copy.

### Search and split

The optimized Linux find path requires the private prelude function
and signature. It handles an empty needle first and rejects a needle
longer than the input. A leading-byte search covers every possible
start. A failed first candidate delegates the remaining suffix to libc
memmem, avoiding repeated long prefix comparisons in tep. Neither call
requires a terminator. For valid UTF-8 a complete match of a nonempty
needle starts at a leading byte and finishes at a scalar boundary.
Other targets keep the original implementation.

A one-byte UTF-8 delimiter is ASCII. Splitting can scan bytes, publish
views only at matches and stop at the requested limit. Multi-byte and
empty delimiters retain the general path. Dense one-byte matches make
a new external search per output expensive. With the short-copy and
split paths in place, 102 of 109 samples still fell in the caller,
which constructs the result slice vector and checks it. The [release
instructions and assembly](../../benchmarks/v09/results/linux-x64-dev5/diagnostics.json.gz)
help separate work in the caller from out-of-line helpers.

### Parse integers in source order

For decimal u64, 10¹⁹ − 1 is less than 2⁶⁴ − 1. Every prefix of
19 or fewer validated digits fits. Subtract ASCII zero modulo 256 and
reject anything above nine. Longer strings, including leading zeros,
take the checked path. For radix b, let q and r be the quotient and
remainder of the maximum value divided by b. A validated digit d can
be appended to v exactly when v < q or v = q and d ≤ r. The base check
precedes division. Invalid digits still precede overflow at each byte.
Only after this proof can wrapping operations implement exact arithmetic.
Signed and smaller-width callers retain their own bounds. The pilot
reduced retired instructions by 64,845, but the serial multiply-add
chain and input selection remain. Timing moved less than instruction
count and varies with placement.

## Remaining tradeoffs and discarded work

* [Interpolation and numbers](DEV5_FORMAT.md) trace three accepted steps
  and the rejected binary64 mask. Native default formatting still uses
  nine or seventeen significant digits. Replacing that contract with
  shortest output would change bytes. Some difficult fractions pay for
  a failed fast-path test. No locale cache, relaxed math or approximate
  rounding was introduced.
* [Collections](DEV5_COLLECTIONS.md) explains the broad-key partition,
  radix fallback, stable integer case, failed hash-set pilot and the
  remaining cost of mutable iterator snapshots. No specialized path can
  bypass a user comparator or discard a destructor. A metadata-only
  hash hit cannot establish equality. A changed table layout still needs
  an ownership and allocation-failure design. The existing AVL and
  vector growth policies remain in use.
* [Applications](DEV5_APPS.md) explains why a per-line locking experiment
  was dropped, which JSON cases fall back, and why the structured-data
  APIs still have limits. No full SIMD structural index is built. For
  a one-pass formatter that index would add output-sized metadata and
  a second consumer. Long quoted spans and delimiter masks remain good
  candidates for a fused scanner. No such speedup is counted.
* All code-placement, alternate allocator and counter-free links are
  experiments only. No shipped padding or benchmark-specific alignment
  was selected. The [regression study](../../benchmarks/v09/reports/linux-x64-dev5/REGRESSIONS.md)
  retains separated losses even if a later experiment changes direction.
