# Systems, concurrency and complete applications

Run from the project root with the two compilers and archived runtime described in
[the suite guide](../README.md). Use fresh run IDs. Linux, pthreads and SQLite
development headers are required. Select at least four available CPUs for worker
scaling and record whether they share physical cores.

```sh
python3 benchmarks/v09/harness/run.py --id systems-local --groups systems --profiles portable native
python3 benchmarks/v09/harness/run.py --id apps-local --groups apps --profiles portable native
```

## What the systems calls include

Each kernel call includes acquiring and releasing its own resources. Startup of
the benchmark executable stays outside that interval. The normal driver and the
separate allocation census both check the same integer returned through the C
ABI against [the independent model](../harness/systems.py). Allocation wrapping
does not see every allocation inside shared libraries. Hardware events for the
calling thread omit worker and kernel execution. These limits are particularly
important for SQLite, process creation and networking.

| Family | Observable contract and costs |
| --- | --- |
| Synchronization | Spawn/join returns one value per thread. Mutex increment and alternating write/read acquire guards. For shared mutex and AcqRel atomic increments, the calling thread plus one worker each accumulate N values. Their relative overlap depends on scheduling. |
| Queue and pool | One producer transfers N integers in order through a bounded 64-slot queue. The weighted consumer checksum detects reordering. Two pool workers process N independent squares. C and Rust claim jobs from a batch with atomic indexing. tep submits general-purpose closures and joins each handle. |
| Parallel workers | Generate N integers, then sum squares with 1, 2 or 4 configured workers, or sort with two workers and compute a position-weighted sum. Include pool creation and shutdown. tep can also use the calling thread. C and Rust spawn fixed chunks. Sorting compares values only, with no attached equal-key records. |
| Cooperative scheduling | One current-thread executor runs N independent tasks with one suspension apiece, or a single task with N yields. C uses an intrusive runnable queue. Rust uses an explicit waker and ready queue. tep uses `std.task`. Cancellation creates N live children, cancels their parent from another thread, joins it and checks every child. C and Rust check a parent link lazily. tep supports active wakeups and eagerly propagates cancellation. |
| Files | A private temporary file receives N bytes or N buffered 16-byte lines. Close, reopen, read, check and delete it. The directory test creates N entries, enumerates their names and removes them. These tests exercise the OS page cache and metadata. No durability barrier is requested. |
| Sockets and HTTP | TCP and UDP send and receive one byte in each direction per iteration over loopback, on one thread. HTTP parsing includes formatting a changing request, validating the GET header block and extracting target and two header lengths. C and Rust borrow the request text. tep builds an owned request. |
| SQL and processes | Each SQLite call opens a private in-memory database, creates a table, reuses a prepared single-row insert in autocommit mode N times and queries the sum. All implementations link the same external SQLite library. The process test launches and waits for `/bin/true` N times and checks successful exit. |

Only the SQLite case uses the matched category B. The other 21 comparisons
use category A and measure the complete idiomatic operation on the given
inputs. They do not establish comparative costs for arbitrary schedulers,
cancellation trees, HTTP grammars or APIs outside these contracts.

## Category D application contracts

[The runner](../harness/apps.py) copies each selected package out of
`examples/apps`, ignoring build artifacts. Portable uses the release driver
and frozen project. Native uses the same driver's verified LLVM IR and
corresponding runtime compiled by Clang for the machine. C controls are
compiled by both GCC and Clang, and Rust controls by rustc. The Rust JSON
formatter uses Cargo in a private workspace with offline dependency resolution
from a copy of the repository lock. It uses serde_json. C JSON uses yyjson.
The C search, word count and CSV tools use GLib. Missing optional modules
leave an unavailable comparison and an explanation in the run's
`unavailable.log`. Inspect `build.log` in the run directory for flags and
dependency versions.

The CLI interval includes process startup, input, parsing, calculation,
formatting and output. Every successful trial must match the independent
stdout byte string, have an empty error stream and exit successfully.
The runner first checks malformed data, invalid UTF-8, division by zero
or a missing path as applicable. It requires the expected exit status and
a diagnostic. The calculator additionally matches its prompt and diagnostic.
The controls implement the exercised input domain. They are benchmark
programs with a smaller command surface than the complete packages.

| Package | Generated workload |
| --- | --- |
| jsonfmt | Compact pretty-printed records with nested arrays, Unicode, booleans, nulls and escaped newlines. Keys arrive in lexical order so all three libraries serialize in the same order. |
| wordfreq | Case folding and top five words, with ASCII separators and unique counts around the cutoff. C and Rust can borrow keys from their owned file buffer. |
| search | Case-sensitive literal search of one UTF-8 file, including the path, line number and matched line in output. |
| csvstats | Rectangular CRLF records with a quoted comma, doubled quotes and two numeric columns. The controls accumulate statistics while parsing. tep retains an owned table. |
| calc | Interactive expressions with parentheses, unary minus, addition, multiplication and division, then quit. The input domain yields exact binary fractions. |
| parstats | Two workers on shuffled numeric one-column TSV. Values are symmetric, with exactly representable mean, variance, standard deviation, median and percentile. The controls sort a private copy concurrently with reduction. |
| mtproc | Compare tep versions on a directory of UTF-8 files, a two-worker queue, per-file counts and a complete ordered report. |
| httpserver | Two workers, alternating GET health and binary POST echo over fresh sockets, one persistent socket or two concurrent persistent sockets. Validate response status, content type, body bytes and connection reuse. The C and Rust controls implement the exercised loopback routes and sequential HTTP/1.1 requests per socket. |
| taskapi | Compare tep versions on alternating create and retrieve calls against a fresh in-memory SQLite instance. Check JSON identity, title, open state, HTTP status and the number of structured request logs. |

For services, `ns` is the batch duration after the port announcement divided by
the request count. It includes the Python clients, their concurrency setup,
socket operations and validation. Report the reciprocal as aggregate client
throughput. Individual client round trips from request through complete response
are recorded separately in `events_ns`. The nearest-rank p50, p95 and p99 of
those measurements are in `latency_ns`. The default 20 batches at the smallest
size give 1,280 such events per implementation. `startup_ns` runs from launch
through announcement and `wall_ns` includes process startup and shutdown.
The data describe loopback transactions on a shared host, with no HTTP
pipelining or remote-client latency.

## Floor estimates and next experiments

The following are sensitivity models. Use the actual local bandwidth, clock and
syscall measurements when available. The 4.6 GHz ceiling is the reported maximum
of the initial x86-64 host. Neither sustained clock nor memory bandwidth is
assumed to equal a hardware peak. Divide an observed median by the relevant
estimated time to get an optimistic ratio. Overheads shared by all languages
can dominate that ratio.

| Work at base N | Optimistic reference | Ranked experiments, highest expected benefit per risk first |
| --- | --- | --- |
| 2,048 uncontended mutex pairs | Even one cycle per acquisition and release gives 0.89 µs. Coherence and the actual lock instruction sequence increase this. | Profile guard retention, specialize only proven nonescaping guards, compare link-time inlining and finally examine lock layout. Guard escape, destruction and condition-variable tests are required. |
| 512 channel sends and receives | At least 8,192 bytes pass through queue storage. At an illustrative 50 GB/s this is 0.16 µs before synchronization. | Batch where the caller can accept batch semantics, inspect wakeups and waiters, remove variable division from the ring wrap and evaluate a dedicated SPSC API. Preserve disconnect, ownership recovery and FIFO. |
| 64 pool jobs and 128 async tasks | At least one dispatch per job and two polls per yielding task. One cycle per dispatch or poll gives only 14 ns or 56 ns respectively. A measured empty dispatch is a better engineering target. | Coallocate task storage, reduce uncontended sleep/wake transitions, then compare pooled allocation and per-worker queues. Exercise failed submissions, cancellation, partial joins, shutdown, over-alignment and owned drops under TSan and ASan. |
| 65,536-element reduction and 2,048-element sort | Materializing and reading the reduction input touches 1 MiB. At 50 GB/s that is 21 µs, sensitive to cache residency. The sort has roughly 22,528 comparisons at N log₂N. | Separate worker startup from steady state, reuse a pool, fuse map and reduction, inspect comparator calls and retune the parallel threshold across distributions. Keep checked arithmetic and stable equal-key ordering. |
| 32 KiB file and 512 lines | At least two 32 KiB file transfers, or two 8 KiB transfers for lines. At an illustrative 50 GB/s these take 1.31 µs or 0.33 µs before OS costs. | Scan buffered spans for newline, reserve and copy runs, reuse decode buffers, then isolate open and deletion costs. Preserve CRLF, split UTF-8, EOF and limit errors. |
| Directory, launch and echo | Each entry needs creation and removal. Each process needs creation and reaping. Each echo uses four socket data operations. At an illustrative 100 ns per transition alone, 8 TCP echoes cost at least 3.2 µs and 16 UDP echoes 6.4 µs. | Measure empty filesystem and process controls, reuse address resolution and receive storage, then profile batching and readiness. Include timeouts, partial writes, descriptor cleanup and datagram truncation checks. |
| HTTP and SQL | Each valid request must be scanned and each response transmitted. SQLite needs at least 64 row steps plus schema creation and the aggregate query. Use the fastest identical SQLite sequence as a practical reference. | Separate parsing and wire cost, avoid copying header values needed only during routing, coalesce small response writes, then profile transaction dispatch. Preserve framing checks, timeouts, ownership and commit or rollback. |
| CLI text and parallel stats | A 128 KiB input scan at 50 GB/s costs 2.62 µs before process launch, parsing, allocations or output. Apply the formula to actual file lengths in the retained datasets. | Stream CSV statistics, avoid owned word keys on hits, batch output where allowed and profile newline scans. Check malformed inputs, Unicode boundaries, tie handling and exact output before comparing. |

Source inspection points to concrete costs. `runtime/sync.inc` retains a lock
allocation per acquired guard and releases it on unlock. `runtime/thread.inc`
allocates task metadata, environment and result slots separately for a
nonempty submitted job, and creates a mutex and condition variable for its
handle. `runtime/channel.inc` advances ring positions using a variable modulus.
`runtime/async.inc` tracks each child token with an additional registration
node and a retained parent. `library/std/io.tep` reads buffered lines one byte
at a time. `library/std/http.tep` sends response headers and nonempty bodies
in two awaited writes. Its accepted TCP streams already set TCP_NODELAY.
A brief ten-request screen did not reproduce a delayed-ACK stall, so changing
that option has no demonstrated benefit here. These observations identify
experiments. Cost attribution requires isolated measurements.
