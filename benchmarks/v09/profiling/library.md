# Library kernel contracts and baseline profiles

The [case table and Python oracle](../harness/library.py) define 31 Linux
x86-64 workloads. Each invocation builds its own data, computes the answer,
consumes the result and destroys owned state. Keep construction and teardown
in the timed region for all languages. A row called `hashmap_lookup`
includes insertion. A row called `string_find` includes concatenation.
Use the separate build and traversal rows to test hypotheses about these
costs. Subtracting their medians would mix different checksums and code paths.

## Input contracts

* IDs 0–10 cover geometric vector growth, reserved vectors consumed by
  reference and by value, hash tables and ordered maps and sets, a ring
  deque, a max heap, and unstable integer sort followed by deduplication.
  Keys increase in this size range, stressing ordered insertion. Membership
  queries include an equal number of hits and misses. Hash maps reserve for
  all keys, then look up or remove each value. Sets count hits. Rust uses
  its standard randomized hash builder, so the logical data are fixed and
  internal probe sequences can vary. C uses a pre-sized open-addressed
  table with tombstones. No insert follows removal. C ordered collections
  use libc `tsearch`, with nodes allocated inside libc and entries in one
  array. Link-time allocation wrappers miss those internal nodes and may
  miss libc sorting scratch buffers.
* IDs 11–15 use a dependent shift, xor, multiply and add modulo 2⁶⁴.
  Generic and dynamic calls use the same trait. Seed parity chooses the
  target of the indirect and virtual calls. Optimizers are free to inline
  and devirtualize. IDs 16–20 compare lazy and stored filter/map adapters,
  a three-variant match, optional values propagated as errors, and a
  vector of single-owner boxes with a destructor invariant. C uses the
  same loop for both adapter forms and an explicit environment for
  captured state. The dispatch rows measure the resulting programs,
  including optimizations that erase abstraction overhead.
* IDs 21–25 use alternating five- and seven-byte UTF-8 pieces, including
  two- and four-byte scalars. Search finds a suffix, split materializes
  borrowed fields including the trailing empty field, and replacement
  builds owned output. Validation converts a byte vector containing
  well-formed UTF-8. Checksum indices are one-based and refer to bytes.
* IDs 26–28 format a decimal pair or parse positive decimal literals.
  Every floating-point input is an exact multiple of one eighth, including
  a decimal exponent form. The oracle uses decimal arithmetic and requires
  exact equality after scaling by eight. Formatting consumes each
  transient line immediately, so the C implementation uses a bounded
  stack buffer. C numeric parsers use the process's initial C locale.
* IDs 29–30 measure complete typed JSON and CSV round trips. The JSON
  input is a padded array of nonnegative decimal integers. The output is
  compact. CSV uses three fields, CRLF endings, multibyte characters,
  quoted commas and doubled quotes. All writers quote all fields.
  C and Rust implement those specific domains and materialize owned data.
  tep calls `std.json.decode`, `std.json.encode`, `std.csv.parse` and
  `std.csv.write`. These are category A comparisons on generated valid
  inputs. They say nothing about full parser compatibility, malformed
  syntax, nested JSON or CSV records containing embedded newlines.

## Initial 0.8 evidence

The initial profile used seed 913, 20 trials per row and separate
allocation census runs. The sampler in [sample.py](sample.py) collected
instruction pointers during additional batches. Unresolved samples include
external libraries. They do not identify a particular libc routine.

| Kernel | Base N | Median µs | Allocation calls | Sampled cost |
| --- | ---: | ---: | ---: | --- |
| Growing vector | 8192 | 33.09 | 14 | 234 of 588 in `tep_rt_append` |
| Reserved borrowed vector | 8192 | 32.93 | 1 | Similar latency despite one allocation |
| Hash insertion and lookup | 1024 | 24.30 | 1 | 161 of 739 in insert, 104 in append, 60 in reserve, 271 unresolved |
| Hash insertion and removal | 1024 | 26.68 | 1 | Includes cluster repair |
| Hash set | 1024 | 23.18 | 1 | Includes misses |
| String build | 1024 | 6.51 | 11 | Includes output checksum |
| String search | 1024 | 17.09 | 11 | Full scan to suffix |
| String split | 1024 | 23.99 | 23 | 1025 output spans |
| String replacement | 1024 | 33.43 | 35 | 101 of 391 in append, 98 in split, 44 in equality |
| Decimal float parsing | 256 | 18.14 | 256 | 726 of 893 unresolved, 111 in `tep_rt_parse_f64` |
| Typed JSON round trip | 128 | 28.64 | 664 | Over five allocation calls per element |

### Optimistic work budgets

These are estimated transfer or dependence budgets, with no claim that
the machine sustains its advertised 4.6 GHz maximum or that all data stay in
L1. Assume 64 bytes per cycle in cache where indicated. Dividing observed
time by that partial budget shows the work still to account for, including
input generation, checks, allocation and dependencies. It is **not** a
predicted speedup.

| Kernel | Required or modeled work | Estimated budget |
| --- | --- | --- |
| Materialized reserved vector | 8192 eight-byte stores and loads at 64 B/cycle | 0.45 µs, about 74× below initial median |
| Hash table | 2048 slots × 32 bytes initialized for this layout, before any probes | 0.22 µs, about 109× below initial median |
| Boxed tickets | 1024 pointer stores and loads plus 1024 ticket stores and loads | 0.11 µs before allocation and cleanup |
| Direct recurrence | 32768 dependent iterations, optimistically four cycles for shift, xor, multiply and add | 28.5 µs |
| String replacement | Read 6144 bytes and emit 7168 bytes at 64 B/cycle | 0.045 µs for transformation alone |
| Float parse | 256 short numbers at an optimistic one number per cycle | 0.056 µs before conversion cost |

### Ranked investigations

Ranked by likely impact times confidence relative to implementation risk.
The first two entries target visible repeated work in ordinary programs.

1. Keep capacity checks in generated vector pushes and use direct storage
   when space remains. The 0.8 runtime still calls the generic helper on
   every push with ample capacity. Keep the fallible growth path, size
   checks, retained values on failure, and destruction tests.
2. Reuse a proven vacant hash slot if insertion cannot resize the table.
   The 0.8 insertion path re-probes the same cluster after checking for a
   duplicate. Test full, colliding, replaced, newly inserted and dropped
   keys. Explicitly retain failure tests during rehash.
3. Stream delimiter matches directly into replacement text. A one-byte
   ASCII delimiter cannot start inside a UTF-8 continuation. Preserve
   the general empty-delimiter behavior, leftmost non-overlap, Unicode
   boundaries, and empty and trailing fields. Check whether capacity
   remains observable and whether failure order changes.
4. Use bounded temporary storage for short decimal text, retaining
   locale isolation and the long-input fallback. Test empty strings,
   non-finite input, signed zero, subnormals and both sides of the size
   threshold. The external sample bucket needs finer attribution before
   claiming a particular allocator or conversion cost.
5. Reduce JSON subtree cloning in typed scalar array decode, then
   investigate streaming compact output for scalar arrays. Guard limits,
   error indices, ordering, precision and behavior of custom codecs.
   Separately profile UTF-8 scanning and CSV per-character appends before
   changing either implementation.

## Machine code inspection

In the 0.8 portable IR, the `library` vector path calls `tep_rt_append`
with count one and stride eight on every push, including after an
explicit reserve. The resulting owned and borrowed sum loops load a word
and invoke `llvm.uadd.with.overflow.i64` with an exit to the panic path.
The x86-64 executable contains a carry branch. Clang's vectorizer reports
width two, interleave two for C's `sum`. Both C and Rust emitted
`llvm.vector.reduce.add.v2i64` and packed `paddq` operations. The bounds of
the input corpus make the results equivalent. A general tep program can
overflow, so replacing every checked reduction with a wrapping one would
be incorrect. A future compiler pass could use proven value and trip
count ranges to specialize the safe case.

`tep.calls` inlines the direct, generic and captured arithmetic, including
four-way unrolling. The indirect function and dynamic trait paths each
select a target once and retain one indirect call per iteration. Clang
and rustc also retain both indirect calls in the optimized IR. The lookup
kernel still contains two probe walks in `HashMap.insert`, with a call to
`try_reserve` between them. The specialized split function retains a
runtime equality call with both lengths fixed at one byte.

To inspect these transformations, use a release compiler built from the
reference checkout as `$TEP08`. Run from the repository root and keep
the working files separate from published results.

```sh
work=$(mktemp -d)
"$TEP08" build benchmarks/v09/tep/library.tep --lib --release --emit ir > "$work/tep.ll"
opt -passes=verify -disable-output "$work/tep.ll"
for source in "$work/tep.ll" benchmarks/v09/c/library.c
do
    stem=$(basename "$source")
    clang -O3 -ffp-contract=off -Rpass=loop-vectorize -Rpass-missed=loop-vectorize \
        -Rpass-analysis=loop-vectorize -S -emit-llvm "$source" -o "$work/$stem.opt.ll"
    clang -O3 -ffp-contract=off -c "$source" -o "$work/$stem.o"
    objdump -dr -Mintel "$work/$stem.o" > "$work/$stem.asm"
done
rustc --edition=2024 --crate-type=staticlib -C opt-level=3 -C codegen-units=1 \
    -C panic=abort --emit=llvm-ir benchmarks/v09/rust/library.rs -o "$work/rust.ll"
```

The preflight checked 992 tuples per implementation. For each of the 31
cases this included sizes 0, 1, 2, 7, 31, N, 2N, 4N and 24 small random
sizes, with seeded inputs. Clang and GCC optimized C, optimized Rust and
the 0.8 release object agreed with the Python oracle. Instrumented C and
0.8 generated IR linked to instrumented host helpers completed the same
matrix with ASan, UBSan and leak detection. These checks cover executed
paths. The permanent runner uses independent randomized trials over the
full size range.

To recreate the preflight tuple stream from the repository root, use the
following generator. Each line contains ID, size, seed and expected result.
An external driver can call `library(id, size, seed)` once for each line
and abort on the first disagreement.

```sh
PYTHONPATH=benchmarks/v09/harness python3 - <<'PY'
import library, random
rng = random.Random(123457)
for _, which, n, _ in library.CASES:
    sizes = [0, 1, 2, 7, 31, n, 2*n, 4*n] + [rng.randint(0, 95) for _ in range(24)]
    for size in sizes:
        seed = rng.randint(1, 65535)
        print(which, size, seed, library.expected(which, size, seed))
PY
```
