# Native library and driver measurements

Run `python3 benchmarks/library/run.py` on Linux with Python 3, Cargo and
Clang. Results go to `target/library-bench/results.json`. The checked-in
[measurements](linux-x86_64.json) and [previous reader run](before-reader-reuse.json)
include raw samples, tool versions and the host platform. Earlier compiler
checkpoints cannot compile these library workloads.

The harness calls an exported tep function twice per process, first to
warm up and verify the answer, then to time a second checked invocation.
Each row uses 20 fresh processes in seeded, shuffled order. Time is
CLOCK_MONOTONIC. MAD is the median absolute deviation from the median.
Allocations count calls through the linker's malloc and realloc wrappers,
including growth, excluding libc internals. File inputs are likely page cached.
All timing rows include teardown. The object was 95,912 bytes and the
combined executable with the C harness was 96,952 bytes.

| Work in a single timed call | Median µs | MAD µs | Allocation calls |
| --- | ---: | ---: | ---: |
| HashMap insert and look up 4,096 consecutive keys | 526.08 | 182.64 | 8,213 |
| HashSet insert and check 4,096 keys | 583.55 | 110.05 | 8,213 |
| TreeMap insert 4,096 keys then traverse in order | 867.93 | 195.10 | 31 |
| Grow vector to 16,384 items and checksum | 153.02 | 3.99 | 15 |
| Grow and sort 512 reverse-ordered items, weighted checksum | 339.65 | 17.86 | 10 |
| Append 4,096 UTF-8 fields, split, count scalars | 222.88 | 11.35 | 27 |
| Parse 512 small JSON arrays, inspect element 3 | 218.20 | 8.00 | 3,591 |
| Serialize one parsed JSON array 512 times | 119.16 | 4.99 | 3,079 |
| Read and sum 139,264 bytes | 177.11 | 10.51 | 7 |
| Read 8,192 lines, write content without LF, flush | 2,705.21 | 106.32 | 8,218 |

The buffered workload initially took 5,200.20 µs (MAD 684.83) and 49,173
allocation calls. Each line built a temporary byte vector from zero capacity
and then copied to a UTF-8 string. Keeping the temporary vector on BufReader
removed 40,955 allocation calls. The time samples came from separate runs
with different machine load. The hash workloads allocate a vector per
occupied bucket and rebuild chains on resize. The high allocation count
motivates comparing an inline first slot or arena in future experiments.

## Driver

Each of 12 rounds starts a new CLI for version, a release object build with
a new destination, and a second build at the same destination. The second
invocation can reuse the final artifact after checking and IR production.
This measures artifact reuse, with no source edit. Wall time includes process
startup. Peak RSS is the Linux wait4 high water mark for the child, not a
sum of simultaneous process sizes.

| Command | Median ms | MAD ms | Median peak KiB |
| --- | ---: | ---: | ---: |
| version | 1.558 | 0.038 | 15,856 |
| New object | 379.223 | 2.279 | 94,614 |
| Repeated build | 72.313 | 1.809 | 53,168 |

These measurements characterize a single target. Equivalent C and Rust
application kernels, finer incremental invalidation and cross-host replication
are open work. See also [owned vector iteration](../owned/README.md).

## 0.3.0-dev.2 rerun (against 0.3.0-dev.1 baseline)

The committed [linux-x86_64.json](linux-x86_64.json) preserves the 0.3.0-dev.1
baseline (95,912-byte object, 96,952-byte harness binary). Re-running
`python3 benchmarks/library/run.py` on 0.3.0-dev.2
(`target/library-bench/results.json`, 172,712-byte object, 177,752-byte
harness binary):

| Workload | 0.3.0-dev.1 µs (allocs) | 0.3.0-dev.2 µs (allocs) |
| --- | ---: | ---: |
| `hash_map` (4,096 keys) | 526.08 ± 182.64 (8,213) | 633.22 ± 107.10 (11) |
| `hash_set` (4,096 keys) | 583.55 ± 110.05 (8,213) | 558.77 ± 40.13 (11) |
| `tree_map` (4,096 keys) | 867.93 ± 195.10 (31) | 927.72 ± 282.71 (15) |
| `grow` (16,384 items) | 153.02 ± 3.99 (15) | 119.42 ± 52.75 (15) |
| `sort` (512 reverse items) | 339.65 ± 17.86 (10) | 16.75 ± 2.21 (10) |
| `text` (4,096 UTF-8 fields) | 222.88 ± 11.35 (27) | 206.43 ± 82.46 (27) |
| `parse` (512 JSON arrays) | 218.20 ± 8.00 (3,591) | 214.72 ± 58.39 (3,591) |
| `format` (512 JSON arrays) | 119.16 ± 4.99 (3,079) | 126.35 ± 34.68 (3,079) |
| `read` (139,264 bytes) | 177.11 ± 10.51 (7) | 208.29 ± 20.67 (7) |
| `buffered` (8,192 lines) | 2,705.21 ± 106.32 (8,218) | 3,573.83 ± 1,016.84 (8,218) |

| Driver command | 0.3.0-dev.1 ms (peak KiB) | 0.3.0-dev.2 ms (peak KiB) |
| --- | ---: | ---: |
| `startup` (`version`) | 1.558 ± 0.038 (15,856) | 1.680 ± 0.102 (16,580) |
| `fresh_output` (new object) | 379.223 ± 2.279 (94,614) | 729.713 ± 5.120 (100,996) |
| `cached_output` (repeated file-mode object) | 72.313 ± 1.809 (53,168) | 173.754 ± 1.458 (53,402) |

Flat open-addressing reduced `hash_map` and `hash_set` allocation calls from
8,213 to 11 (746x fewer), and iterative bottom-up merge sort with SymMerge
sped up 512 reverse-ordered items 20.3x (339.65 to 16.75 µs). The larger
0.3.0-dev.2 standard library nearly doubled single-file object compile time
and file-mode repeated build time (which runs the frontend before artifact
reuse); project-mode incremental builds bypass the frontend via the new
fingerprint cache (15.97 ms warm on `examples/apps/jsonfmt`, see
[v03_compare](../v03_compare/README.md)).
