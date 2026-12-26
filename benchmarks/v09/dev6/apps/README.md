# Worker and SQLite applications

[Measured batches and decisions](../../reports/linux-x64-dev6/SUPPLEMENT.md) · [All samples](../../results/linux-x64-dev6) · [Network services](../net/README.md) · [Scheduler](../async/README.md)

Run `bash benchmarks/v09/dev6/apps/measure.sh applications-repeat` from
the project root after following the [reference setup](../README.md).
Use a new destination. Local dependencies include SQLite with JSON
functions, pkg-config, yyjson, GLib and the cached Rust dependencies in
[Cargo.lock](Cargo.lock). The measurement
programs lock `target/dev6/measure.lock`.

## Complete CLI processes

[The generator](run.py) writes four independent shards before timing
and independently computes the expected result. It stores the fixture
hashes. Each implementation reads the same files, spawns and joins its
own workers, combines the result, prints a checksum and exits. Each run
gets a fresh process. The [wait4 parent](launch.c) records time from just
before fork to after exit, peak RSS, CPU and context switches. Each block
shuffles the five implementations. Discard the first two blocks and keep
20 blocks. Primary seed 611073 uses factors 1 and 4. Seed 482864 uses an
unseen intermediate size and separate data. Files are local and may be
page cached. No claim about cold disk bandwidth follows.

[tep](work.tep) uses ordinary library calls and explicit ownership.
[C](work.c) uses pthreads, GLib and yyjson, compiled separately with
GCC and Clang at O3. [Rust](work.rs) uses the standard library and
serde_json with one codegen unit and thin LTO. The table specifies the
input family. The unit in the rate tables is one item across all shards.

| Case | Work and result | One item |
|---|---|---|
| file_search | Read variable-length CRLF records including an unterminated final line. Sum matching line numbers. | Line |
| mixed_io | Read the same record family and combine a rolling byte hash with each line position. | Line |
| parallel_json | Decode a numeric array per worker and compute the position-weighted sum. | Integer |
| parallel_csv | Parse four unquoted decimal columns and weight by column. | Field |
| word_frequency | Fold ASCII case, count locally, merge the maps and hash key frequencies. | Token |
| diffusion | Fill two arrays, perform 16 five-point integer updates with fixed edges and check the final grid. | Grid element across 16 steps |
| shared_kv | Four concurrent writers increment a mutex-protected table across 4,093 keys. Check key-weighted squared counts. | Update |
| bounded_pipeline | One producer and one consumer move ordered integers through a channel of capacity 64. Weight by receive position. | Message |

These programs match results on the generated domain. They do not have
identical failure surfaces for arbitrary files. The C reader reuses a
getline buffer and the Rust reader reuses a String. tep returns an owned
UTF-8 line each time. The CSV comparison covers numeric, unquoted rows.
The numerical application uses independent partitions with fixed edges,
so its workers never exchange boundary values.

### Allocation accounting

[Three supplementary invocations](census.py) per input use a separately
linked main wrapper with the same input digests and result checks.
The wrappers cover client allocations, including returned getline
buffers. They cannot see arbitrary shared library calls. The four
C cases using GLib for file ownership or tables and yyjson for document
storage have no heap decision. Their visible calls remain in the
[raw census](../../results/linux-x64-dev6/app-heap.json.gz). Different
schedules can change how many input shards coexist. The first 100-process
follow-up examines the large mixed-I/O case. A second 100-process
study extends all 24 rows for both tep versions and alternates their
order. The [ranges](../../reports/linux-x64-dev6/SUPPLEMENT.md#concurrent-allocation-ranges)
are separate from the original three measurements. All census binaries receive
the same argv[0]. Their RSS is excluded.

## SQLite task API

[The client](tasks.py) starts the actual [tep example](../../../../examples/apps/taskapi)
or one of the [C](task_server.c) and [Rust](task_server.rs) controls with
four service workers, an in-memory database and a fresh ephemeral port.
All servers run on the same four physical cores. One or four client
processes use CPUs 8–11. Every request opens and closes a new connection.
Check an absent record and an empty title before starting the clock.
The first client sends 48 pairs per lane. Its CPU occupancy reached
87%, so these results are diagnostic only. A separately linked
[native client](task_load.c) repeats 192 pairs per lane. It checks all
eight fields, timestamps, response lengths and the assigned ID set using
yyjson. The [native trials](../../results/linux-x64-dev6/taskapi-native.json.gz)
use the same service executables and CPU assignments. POST a quoted, non-ASCII title, check
all fields and parse the timestamp, then retrieve it with GET and compare
the complete object. The IDs must be a permutation of the inserted range.
The test rejects bad status codes, lengths, content types, connection
behavior, server output and shutdown errors.

The two controls share [the SQLite path](tasks.c) through the C ABI.
They amortize statement preparation and generate the response with
SQLite JSON functions. The tep example retains its general router,
transaction handling, validation and complete task schema. Only the
generated POST, GET, 400 and 404 cases are matched. The controls do
not implement full CRUD, general HTTP framing or persistence. The
example's own application tests cover rollback, restart and errors.
Treat residual differences as application costs on this subset.

The clock covers dispatching the client batch and waiting for all its
results. Per-request times span sending through reading the entire
reply. They exclude JSON checks performed by the load generator after
each response. The native client waits for the server to close its end
before ending a request. The Python client stops after reading the body.
These two timing populations are kept separate. Closed-loop scheduling can hide queue buildup. Server CPU
and peak RSS include startup, the two checks, and cleanup. A small C
launcher avoids inheriting the Python process's RSS peak. Client CPU
sums the timed lane work. Durations, request samples and startup remain
separate in [the archive](../../results/linux-x64-dev6/taskapi.json.gz).
The application report uses pooled request quantiles and the sign
interval of trial p99s for diagnostics. It awards no fixed-rate latency
win for this workload.

[The isolated encoder](encode.py) builds two copies of the example
using their own compiler and package sources. It compares exact bytes
for single records, lists, UTF-8, escaping, a 4 MiB overflow and lists
at 5,882 and 5,883 records. It profiles the same record loop in separate
executables. Set `TEP_BENCH_COMPARE` to the optimize comparison helper
to time the loop including process launch and verify its checksum.
