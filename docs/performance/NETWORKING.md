# Networking in tep 0.9.0-dev.6

On Linux x86-64, fixed work over eight persistent connections improved
from 124,395 to 170,607 requests/s for a six-byte HTTP response and from
90,581 to 133,325 requests/s for a cached 16 KiB file. The corresponding
paired median ratios are 1.395× and 1.448×. Neither TCP nor UDP echo had
a resolved throughput change. Rust with Tokio still led HTTP, static
files and TCP echo. Overload, tail variation and high per-connection
memory remain significant limits.

[Reproduction and controls](../../benchmarks/v09/dev6/net/README.md) ·
[Full comparison ledger](../../benchmarks/v09/dev6/net/REPORT.md) ·
[Matched-load follow-up](../../benchmarks/v09/dev6/net/BUDGET.md) ·
[Raw trials](../../benchmarks/v09/dev6/net/results.json) ·
[System APIs](../systems/networking.md) · [Executor](ASYNC6.md)

## Where the work went

We tested five hypotheses in order. The first three isolate a single
helper each. The last two affect several stages of HTTP processing, and
the final services also include changes in the compiler, allocator,
reactor, text and collection paths. The service ratios measure that
combined change.

1. Reduce per-byte work in the header scanner. We expected at least 2×
   for a full 4 KiB peek. A contiguous scan cut the 4 KiB development
   probe from 6,346 to 1,976 ns and the 16 KiB probe from 23,203 to
   5,839 ns. An 80-byte header improved only from 1,466 to 1,360 ns.
2. Remove unconditional readiness polls on buffered data. The estimate
   was another 10–20% for small headers. Parking only on would-block
   took the 80-byte median to 897 ns and 16 KiB to 4,000 ns.
3. Parse literal UDP destinations directly on Linux. The expected
   saving was 5–15%. The same build sequence measured 1,089 to 951 ns
   for sending and receiving one byte.
4. Combine response writes. The expected saving was 10–30% server CPU
   for keep-alive. Two ready async writes originally took 1,365 ns.
   Putting the bytes in the future allocation while still issuing two
   writes gave 1,343 ns, too small a change to rely on. Issuing one
   paired write gave 709 ns. In the complete small HTTP service,
   median CPU per request fell from 6.55 to 4.80 µs across all changes.
5. Remove temporary vectors and repeated scans from HTTP parsing. The
   [allocation census](../../benchmarks/v09/dev6/net/census.json)
   measures the complete path. The fragmented TLS path has correctness
   coverage and a linear bound on delimiter search. TLS throughput
   remains unmeasured.

The [development samples](../../benchmarks/v09/dev6/net/iterations.json)
keep intermediate and noisy runs. The separate
[final probes](../../benchmarks/v09/dev6/net/probes.json) randomize
nine blocks on CPU 4 with 256 warmups, 40,000 small exchanges or 8,000
large exchanges per process, and compare a frozen dev.5 build with the
final runtime. Times below are medians in ns per complete exchange.
These probes use real local socket calls and check every message.

| Probe | dev.5 | dev.6 |
|---|---:|---:|
| UDP send to a literal and receive | 1,098 | 959 |
| Blocking 96 + 32 bytes and receive | 886 | 570 |
| Ready async 96 + 32 bytes and receive | 1,383 | 735 |
| Timed 80-byte header | 1,490 | 900 |
| Timed 4 KiB header | 6,459 | 1,555 |
| Timed 8 KiB header | 12,075 | 2,368 |
| Timed 16 KiB header | 23,318 | 4,142 |

The stream probes use Unix socket pairs to remove wire and TCP effects.
The 16 KiB case needs at least four peeks and four consuming reads with
the 4 KiB scratch buffer, plus the source send and the trailing byte
check. The old timed path added eight polls when already readable.
Sending, peeking and receiving move at least 48 KiB through the socket
interface. At an illustrative 40 GB/s that traffic alone takes 1.23 µs
before calls, allocation, UTF-8 validation and comparison. This is a
cost model with an assumed bandwidth. One send and one receive
remain the minimum for the ready two-span exchange.

## Socket and HTTP invariants

* The blocking and asynchronous header readers share
  [net_header_end](../../runtime/net.inc). A previously consumed prefix
  contains no delimiter. At most its last three bytes can begin one
  completed by the next peek. Check those starts in order, then search
  the new span for CR with enough remaining bytes for the four-byte
  comparison. Every unsuccessful candidate advances the cursor. This
  bounds total work linearly even on dense CR input. The actual reads
  commit only the matched prefix, leaving the body on the socket.
  A short consume resumes at the remaining count. Limits, EOF handling
  and UTF-8 validation still apply. Optimized x86-64 output calls
  `memchr` and compares the four-byte literal in one instruction.
* A timed blocking header read on supported POSIX sockets checks the
  absolute deadline and uses per-call `MSG_DONTWAIT`. It polls after
  EAGAIN or EWOULDBLOCK and checks the same deadline after interruption
  or wakeup. No open-file description flags change. Untimed reads retain
  the socket's timeout. Windows and systems without this flag keep a
  readiness check before each timed receive.
* Linux uses `inet_pton` with bounded local storage for numeric
  destinations on the hosted resolver path. Addresses remain valid
  through the call. Embedded NUL and port checks remain enforced.
  Scoped IPv6, legacy IPv4 syntax, host names and other hosts keep the
  system resolver and its matching release operation.
* `TcpStream.write_vectored` borrows two ordered slices through one
  native `sendmsg` or `WSASend`. Its result is the accepted prefix of
  the concatenation. A native call is bounded to INT_MAX bytes. HTTP
  finishes a short head before advancing into the body and sends only
  the unsent suffix. A successful write commits bytes to the socket.
  Cancellation or an error after a partial send cannot roll them back.
* `AsyncTcpStream.write_all_pair` snapshots both spans into a single
  checked allocation with its [pinned state](../../runtime/async_io.inc)
  and takes a private descriptor. Both inputs may expire before poll.
  Initialization precedes publication of the future. The executor's
  existing poll exclusion and wake ordering apply. One offset advances
  only after successful sends. A would-block registers for readiness,
  with no concurrent mutation of the source buffers. Drop closes the
  private descriptor and releases the block once on completion, error
  or cancellation. Failed payload allocation can still return ENOMEM
  through a small error state. Failure to allocate even that state
  retains the existing fatal policy. The original single-slice entry
  point delegates with an empty second slice. No public layout changes.
* [HTTP](../../library/std/http.tep) parses borrowed request-line,
  header-line and comma-delimited spans. ASCII delimiters are safe
  UTF-8 boundaries. Empty list members, conflicting lengths and
  transfer coding, duplicate Host and malformed CRLF remain errors.
  Blocking and async chunk readers share a scanner which carries a
  pending CR across refills. Limits and error priority are checked as
  bytes arrive. Validated body spans append in bulk. The server skips
  the body reader only after framing declares no body.
* HTTP emits the default connection field directly, retaining the wire
  order and explicit user fields. Clients borrow the method and body
  across redirects, clear them on the same method-changing redirects
  and retain cross-origin credential stripping. TCP can send the pair
  in one operation. TLS keeps ordered writes through the verified TLS
  stream. After a refill the TLS delimiter search starts no earlier
  than three bytes before the old end. A completed header can move
  directly to UTF-8 validation when no body bytes arrived. Otherwise
  the reader keeps its lookahead. Certificate, name, IP and private CA
  pool isolation rules are unchanged.

## Services and traffic

The [tep service](../../benchmarks/v09/dev6/net/server.tep) uses
`std.http.AsyncServer`, `std.net` and one current-thread runtime.
GCC 16.2 and Clang 23.1 use the same C source with libevent 2.1.13 and
llhttp 9.3.1. Rust 1.100 uses Tokio and httparse in release mode. Each
server has one execution thread on CPU 4, a 1,024-client cap for TCP
and a separate C load generator on CPU 0. All traffic is IPv4
loopback. Controls can prebuild the serialized fixed GET responses.
The tep handler constructs an owned Response, including an asset copy.
The traffic exercises valid HTTP/1.1 requests with identical wire
replies. The controls implement a narrower HTTP subset. The cached
file test excludes storage reads after startup.

Every fresh server serves 128 warmups. Fixed trials send 6,144 requests
with at most one outstanding operation on each of eight lanes. Open
loop runs 80 ms at 10,000, 40,000 and 100,000 offers/s, plus eight
simultaneous offers every 800 µs. A late client counts from the original
scheduled time. Offers finding all lanes busy are dropped. No retries
or shifted arrival times hide queueing. One second is the request
timeout. Five replay blocks change order, executable path, file seed
and fixed count to 7,168. They repeat the 10,000/s sustained point.
All 1,100 trials cover 4,206,720 offers and 4,152,274 byte-checked
completions with 54,446 dropped offers and zero failures or timeouts.
The raw [latency stream](../../benchmarks/v09/dev6/net/latencies.ns.gz)
records nanoseconds for completed operations only.

| Fixed work | dev.5 ops/s | dev.6 ops/s | Paired ratio and interval | p99 µs | p99.9 µs |
|---|---:|---:|---|---|---|
| HTTP | 124,395 | 170,607 | 1.395× [1.122, 1.423] | 101.9 → 82.9 | 154.1 → 176.4 |
| Cached file | 90,581 | 133,325 | 1.448× [1.431, 1.654] | 146.8 → 98.5 | 416.8 → 157.8 |
| TCP | 241,423 | 245,095 | 1.041× [0.879, 1.216] | 58.4 → 69.1 | 129.8 → 114.2 |
| UDP | 404,977 | 418,133 | 1.057× [0.934, 1.128] | 36.2 → 36.3 | 82.0 → 84.6 |

Intervals use ranks 2 and 8 across nine paired randomized blocks for
96.1% pointwise median coverage under independent continuous sampling.
A decision also requires every replay ratio on the same side of one.
These intervals have no correction across comparisons. Fixed-work
tails are medians of trial quantiles at **different** throughputs.
Small HTTP p99.9 and TCP p99 rose in this run. Tail samples vary across
trials and do not establish a latency improvement.

Full completion and client CPU at or below 85% are required. The first
open-loop sweep found no rate meeting these gates and a 2 ms p99 in
every primary trial. Arrival drops include the effect of client
scheduling and the lane bound. A drop cannot be assigned solely to
server overload. The [1,000/s experiment](../../benchmarks/v09/dev6/net/budget.json)
was added separately after that result, retaining all original trials
and gates. It schedules 200 offers over 200 ms in each of 15 randomized
primary blocks and five replays per service and implementation.

Every one of the follow-up's 80,000 offers completed and the busiest
client trial used 6.13% of one CPU. All 20 dev.6 HTTP trials and all
20 TCP trials met 2 ms p99. Five of 20 static trials and one of 20 UDP
trials missed the budget. All paired p99 comparisons remain unresolved.
At 200 samples the 198th sorted value determines p99. Several misses
come in adjacent pairs about one arrival period apart. That pattern
is consistent with wake or service delay spilling into the next slot.
There are too few timestamps to separate those effects here.

On small HTTP at 1,000/s the primary median server efficiencies were
16,106 → 20,605 requests per CPU second and 380 → 384 requests/s per
resident MiB. At fixed work the corresponding values were 152,652 →
208,213 and 47,672 → 65,692. CPU cost per request rises at low load,
where the server frequently sleeps between requests. These medians use the
server process clock and the resident set sampled before disconnect.
In the primary fixed-work case a dev.6 HTTP process took a median
1.49 ms to report readiness, including process launch and affinity setup,
and had five measured context switches during service. Client RSS was
2,052 KiB. The server executable went from 454,232 to 440,040 bytes.
Build times, tool versions, hashes, startup and client resources are
stored with each run. Shared-library weight differs between controls.

## Heap, calls and remaining bottlenecks

The [separate census](../../benchmarks/v09/dev6/net/census.json) links
verified release IR and a wrapped host. Each one-client row counts
512 warm operations after one exchange. HTTP has Host and Connection
fields and omits the timing client's extra lane field. The following
values are per operation except peak, which is peak live requested
bytes for that service during the warm window. Values round to the
nearest whole unit. These counts cover direct wrapped calls. They omit
inlined copies, shared-library internals and kernel storage.

| Service | Allocations | Requested bytes | Wrapped copy bytes | Sends | Closes | Peak bytes |
|---|---|---|---|---|---|---|
| HTTP | 47 → 32 | 24,646 → 18,338 | 1,502 → 1,147 | 2 → 1 | 3 → 2 | 40,825 → 38,930 |
| Cached file | 47 → 32 | 57,419 → 51,111 | 34,271 → 33,912 | 2 → 1 | 3 → 2 | 66,364 → 62,545 |
| TCP | 5 → 4 | 272 → 264 | 128 → 128 | 1 → 1 | 2 → 2 | 3,253 → 2,940 |
| UDP | 7 → 7 | 8,763 → 8,763 | 98 → 98 | 1 → 1 | 2 → 2 | 10,951 → 10,830 |

Small HTTP still made three receive attempts, two epoll control calls
and two closes per operation. The observed epoll wait count fell from
roughly two to one. The blocking numeric-address change does not apply
to the async UDP service, whose DNS poller already recognized literals.
The async send still owns the destination text, payload and duplicated
descriptor. Retaining ownership makes cancellation independent of
source lifetime. A borrowed fast path would require proof that both
the stream and data survive suspension and cancellation. UDP batching
would require a new multi-message API and byte, error and fairness
semantics. No such API is assumed in the score.

The fastest control served 375,846 small requests/s against tep's
170,607. The C controls also led that case. The file result against
both C controls is unresolved, and Tokio served 284,114 files/s.
For each 16 KiB file the tep handler copies a private body and the
write future takes a second snapshot. These two copies explain nearly
all observed copy bytes on that path. A shared immutable response
body or a file-backed response could remove one or both. Native
`sendfile` would require a file descriptor with a verified lifetime,
range and partial-write handling, and a separate TLS path. This service
loads the file once at startup. Switching reactor backends would leave
the response and request allocations in place. No network result here
establishes an advantage for io_uring, zero-copy transfers or a new
buffer pool.

### Keep-alive and teardown

At 1,024 live connections, subtracting cold heap from connected heap
and dividing by the count gives 17,720 → 17,459 live requested bytes
per connection. Warm peak fell from 18,168,242 to 17,899,859 bytes.
The dev.6 peak in allocator usable bytes was 17,949,304. The
[compiled allocation sites](../../benchmarks/v09/dev6/net/frames.json)
and generated LLVM frame types account for most of the cost.

| Future allocated | dev.5 bytes | dev.6 bytes |
|---|---:|---:|
| handle_async_conn | 4,560 | 3,696 |
| read_next_request_or_shutdown | 12,536 | 13,168 |
| write_response_async_inner | 4,448 | 1,696 |
| AsyncByteReader.read_crlf_line | 4,488 | 2,136 |

While waiting for the next request, the first two frames coexist and
occupy 16,864 bytes, about 96.6% of the incremental live heap. The
request frame grew 632 bytes even as the two-frame total shrank by
232 bytes. Further progress depends on reducing the live state across
suspensions. Retained direct heap about 125 ms after disconnect rose
from 29,728 to 33,071 bytes. The dev.6 excess over cold is 11,776
bytes. This matches 8,192 bytes of timer capacity and 3,584 bytes
from growing the dual descriptor index from 32 to 256 buckets per
index while the listener remains live. The second index enables
direct lookup of readiness generations.

The original idle trial sampled resident pages before admission, after
one reply per client and 250 ms after closing every client. All five
servers recorded zero CPU clock increase over a 400 ms idle interval.
The process clock has finite resolution. The table reports KiB
from uninstrumented executables.

| Build | Cold RSS | 1,024 connected | After close |
|---|---:|---:|---:|
| dev.5 | 2,424 | 20,268 | 20,368 |
| dev.6 | 2,404 | 20,068 | 20,260 |
| GCC | 2,388 | 3,616 | 3,752 |
| Clang | 2,380 | 3,624 | 3,760 |
| Rust | 2,624 | 8,500 | 8,508 |

A [repeated admission test](../../benchmarks/v09/dev6/net/churn.json)
keeps one server process per build and admits 1,024 connections
serially through the first validated HTTP reply. It then closes the
cohort and repeats twice. All 15,360 connections succeeded. The dev.6
waves measured 24,929, 22,507 and 24,422 connections/s. Client CPU
peaked at 51.2% across implementations. This measures serial admission
and reply cost including the client. One process per implementation
does not support a throughput ranking.

The dev.6 server held 2,054 descriptors at capacity against 1,031 in
the C and Rust controls. Each pending tep read owns a duplicate.
All five returned to seven descriptors. For dev.6, closing 1,024
client descriptors and observing server recovery took 7.6–9.6 ms
including polling. Connected resident KiB were 20,108, 20,320 and
20,320. After the last drain and an additional second the server
still held 20,320 KiB. Most live requests had been freed in the
separate census. RSS can include freed allocator pages, mapped code,
stack and shared libraries. The observed stack mapping of 136 KiB
does not measure maximum stack depth. These short tests do not prove
long-run stability or memory return to the OS.

## Validation and boundaries

* [Runtime checks](../../tests/runtime/net_headers.c) enumerate 4,096
  six-byte strings at every split and 500 seeded random spans at every
  split. Another 4,112 messages cross real 4 KiB and 8 KiB socket
  boundaries and verify the unread suffix. The tests cover timeout,
  EOF, invalid UTF-8, limits, address equivalence, partial sends,
  broken peer, source mutation and close, cancellation before poll,
  arithmetic overflow and a failed combined payload allocation.
  Clang AddressSanitizer, UndefinedBehaviorSanitizer and leak checking
  passed this fixture on Linux.
* [Loopback peer tests](../../tests/runtime/http_frames.py) compare
  byte-for-byte responses with dev.5 and check independent expected
  statuses and bodies for 155 blocking and 155 asynchronous cases.
  They cover fragmented chunk delimiters, binary data, trailers,
  conflicting lengths, bad host fields, invalid UTF-8 and a 204
  response. Both client modes follow 303 and 307 redirects and
  validate the echoed chunked result. Four additional HTTPS cases
  verify a local IP certificate, follow 307 and handle 60,000-byte
  header values with CRLF split across TLS records. The existing
  [networking tests](../../tools/tep/tests/networking.rs) also check
  certificate acceptance and rejection with sanitizers.
* The native service, probes, heap ledger and timing claims are for
  Linux x86-64 with glibc 2.44. This study has no physical NIC,
  cross-machine, Windows or macOS network timings and no historical
  service binaries before dev.5. Compiler builds for other targets do
  not verify native socket behavior. Hardware counter data for these
  services is unavailable. Results cover short windows, one host and
  an eight-lane load generator. The [full ledger](../../benchmarks/v09/dev6/net/REPORT.md)
  retains every overload cell.
