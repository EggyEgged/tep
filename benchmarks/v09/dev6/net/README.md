# Loopback studies for tep 0.9.0-dev.6

[Findings and limitations](../../../../docs/performance/NETWORKING.md) · [All application scores](REPORT.md) · [Low-load follow-up](BUDGET.md) · [Trial data](results.json) · [Raw nanoseconds](latencies.ns.gz) · [Runtime probes](probes.json) · [Untimed heap census](census.json) · [Development passes](iterations.json)

Run on Linux x86-64 with glibc, both release compilers, Clang, GCC,
LLVM opt, GNU objdump, libevent, llhttp, pkg-config, Rust with the locked crates
available offline, Python 3.11+, OpenSSL and taskset. The server binds
only IPv4 loopback. No remote traffic or external load generator is used.
Run from the repository root. Keep CPUs 4 and 0 free or choose distinct
physical cores with the command options. The 1,024-client study needs a
file descriptor limit above 2,080.

```bash
set -eu
p=benchmarks/v09/dev6/net
id=repeat-network
d=target/dev6/net/$id
export PYTHONDONTWRITEBYTECODE=1
python3 "$p/bench.py" build --id "$id"
python3 "$p/bench.py" run --id "$id" --server-cpu 4 --client-cpu 0
python3 "$p/budget.py" --id "$id" --server-cpu 4 --client-cpu 0
python3 "$p/churn.py" --id "$id" --server-cpu 4 --client-cpu 0
python3 "$p/frames.py" --id "$id"
python3 "$p/score.py" "$d"
python3 "$p/probes.py" --id "$id-probes" --cpu 4
python3 "$p/census.py"
python3 tests/runtime/http_frames.py
clang -std=c17 -pthread -Wall -Wextra -Werror -O1 -g -DINJECT_FAILURE \
    -Wl,--wrap=malloc -fsanitize=address,undefined -fno-omit-frame-pointer \
    tests/runtime/net_headers.c -o "$d/headers" -ldl -lm
ASAN_OPTIONS=detect_leaks=1 UBSAN_OPTIONS=halt_on_error=1 "$d/headers"
CARGO_NET_OFFLINE=true cargo test --locked -p tep --test networking
```

Use a fresh ID. The benchmark and development probes lock
`target/dev6/measure.lock` during measurement. The census rebuilds the
two tep programs under `target/dev6/net/census` and overwrites its local
report. Run the score script without an argument to verify the published
latencies and regenerate REPORT.md and BUDGET.md. Keep Python assertions enabled.
The C tests and services use assertions to check essential system calls.

## What is measured

* `server.tep` uses AsyncServer, AsyncTcpListener, AsyncUdpSocket and one
  current-thread runtime. The C variants use libevent and llhttp. Rust
  uses Tokio on one thread with httparse. Each accepts at most 1,024 TCP
  clients. HTTP peers answer one complete GET per lane before the next
  request. Each HTTP request carries a host, keep-alive and lane header.
  Response bytes, including header order, must match exactly. Static
  content is a 16 KiB seeded binary file loaded at startup. C and Rust
  reuse complete serialized responses. The tep server takes an owned
  Response for each request. This deliberately allows the optimized
  controls to exploit the fixed-resource workload.
* `load.c` opens eight lanes, verifies 128 warmups and then waits for the
  server CPU and memory snapshot. Fixed work issues the next request
  after a full reply. Open-loop windows schedule one arrival at a time
  or batches of eight. Only idle lanes accept new offers. A late response
  never reschedules future arrivals. Timed-out, failed and dropped
  arrivals are separate counts. Fully validated replies contribute one
  unsigned little-endian 64-bit interval each, in completion order.
  `latency_offset` indexes the uncompressed byte stream. Quantiles use
  nearest rank. At small counts p99.9 can be the observed maximum.
* `bench.py` starts a fresh server for each trial. Readiness includes
  taskset, process startup, binding, and any file load. Timed throughput
  excludes startup, connection setup, warmup and shutdown. CPU snapshots
  use the server process clock. The client records its own timed CPU.
  The harness samples server resident pages from smaps_rollup while the
  lanes remain open. Context switches are from the main thread. The
  server is terminated once the client exits. A separate 1,024-client
  test samples the live process before, during and 250 ms after a single
  wave, including a 400 ms connected idle interval and open descriptors.
* Nine primary trials and five replays use separate executable paths,
  seeds, file contents, order and fixed-work sizes. The binaries are
  identical across placements. This does not randomize linker order.
  Fresh processes use normal address-space randomization where enabled.
  The run captures build durations for provenance. Cache state and host
  load during preparation differ, so these durations do not rank builds.
* The separate [1,000 offers/s study](budget.json) and its
  [sample stream](budget.ns.gz) were added after seeing incomplete
  arrival counts at 10,000/s and above. The 15 primary and five replay
  blocks retain the 2 ms p99 target, eight lanes, full-completion rule
  and 85% maximum client CPU threshold. They reuse the same binaries.
* [Admission trials](churn.json) reuse each process for three waves
  of 1,024 clients. Each client connects, sends one HTTP request,
  checks the complete first response and keeps the socket open. After
  closing the clients we poll the server descriptor count, sample
  memory after 100 ms and take one final sample a second later.
  The serial Python client reports CPU separately. The published
  time per connection includes client work. These rows are descriptive.
* [Allocation sites](frames.json) record the x86-64 instructions that
  supply byte counts to the async allocator. The script expects the
  release binaries to pass a constant in the first integer argument.
  Cross-check the caller and source future in the census IR before
  attributing a particular frame.
* The low-level probe IDs are 0 for one-byte UDP send and receive, 1 for
  synchronous writes, 2 for ready asynchronous writes and the header
  byte count otherwise. The writes use 96 + 32 bytes, a socket pair and
  a checked receive. Header probes include the sender, timed reader,
  validation, byte comparison and a trailing byte check. Development
  measurements include scan-only and poll-only stages that are preserved
  in the local lab. The supported replay compares frozen and final sources.
* `census.py` recompiles release IR, verifies it with opt, then links
  instrumented hosts and the dev.4 direct-allocation observer. A signal
  merely requests a snapshot. The event loop reports it outside the
  handler. Peaks reset on each snapshot. Subtract connected counters
  from end counters for warm per-operation counts. Only explicitly
  wrapped calls are visible. Shared-library and kernel allocations are
  outside this accounting. Never use this instrumented image for timing,
  RSS or stack claims.
