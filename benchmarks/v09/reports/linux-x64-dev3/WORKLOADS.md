# Kernel evidence and next experiments

[All sizes and intervals](REPORT.md) · [Counters](../../results/linux-x64-dev3/measurements.csv) · [Interpretation](../../../../docs/performance/CODEGEN.md)

The counts show dev.3 wins, losses and unresolved comparisons against the fastest competitor across three sizes. Times and counters describe the smallest size in each profile. Instructions are dev.3 divided by the fastest competitor. Misses and allocation requests are dev.3 minus that competitor per call. Positive deltas mean more work in tep. The proposed tests are hypotheses. These deltas alone cannot establish a cause. Counters omit other threads and kernel work. Allocation wrappers can miss shared library calls.

## Portable

|Kernel|W/L/?|N|tep µs|Fastest µs|Instructions ×|Branch misses Δ|Requests Δ|Next experiment|
|---|---:|---:|---:|---|---:|---:|---:|---|
|integer_mix|0/0/3|8192|12.979|rust 12.966|1.00|+0.1|+0|Count cycles on the modular recurrence. Try independent streams only as a separate workload.|
|float_recurrence|0/2/1|4096|9.808|gcc 9.729|0.50|+0.0|+0|Check scalar dependence latency, register moves and rounding at each update.|
|harmonic_oscillator|0/0/3|4096|15.188|rust 15.186|1.00|+0.0|+0|Check scalar dependence latency, register moves and rounding at each update.|
|vector_add|3/0/0|4096|6.457|gcc 6.825|0.62|+0.4|+0|Separate input conversion, packed arithmetic and ordered accumulation. Recheck tails.|
|dot_product|3/0/0|4096|5.804|gcc 6.111|0.65|+0.0|+0|Separate input conversion, packed arithmetic and ordered accumulation. Recheck tails.|
|matrix_multiply|0/0/3|16|1.387|clang 1.391|1.13|-0.4|+0|Vary matrix shape. Split guard, transpose and multiply costs without reordering the sum.|
|matrix_transposed|0/3/0|16|1.575|gcc 1.314|1.06|+12.1|+0|Vary matrix shape. Split guard, transpose and multiply costs without reordering the sum.|
|integer_reduction|3/0/0|32768|8.388|rust 12.090|0.68|-0.4|+0|Compare a prebuilt input with generated values. Inspect recurrence and widening costs separately.|
|midpoint_integral|0/3/0|8192|10.543|gcc 8.731|1.14|+0.8|+0|Audit conversions and invariant factors before the ordered sum.|
|polynomial|0/0/3|8192|9.266|rust 9.284|1.00|+0.0|+0|Audit conversions and invariant factors before the ordered sum.|
|mandelbrot|0/2/1|16|8.113|gcc 7.871|0.90|-49.5|+0|Measure the distribution of escape iterations and divergent branches across pixels.|
|simd_u32x4|0/3/0|4096|10.034|rust 4.370|0.90|+0.1|+0|Compare lane operations and the final horizontal reduction to an intrinsic-only loop.|
|heapsort|0/3/0|1024|30.874|clang 20.259|1.48|+2151.8|+0|Check sift branch misses at equal addresses and audit surviving child bounds checks.|
|binary_heap|0/3/0|1024|46.603|rust 22.174|2.30|+3213.2|+2|Check sift branch misses at equal addresses and audit surviving child bounds checks.|
|binary_search|0/3/0|4096|1.007|clang 0.963|1.10|+1.7|+0|Time already constructed keys. The complete result includes initialization and queries.|
|linear_search|0/2/1|1024|14.322|clang 13.990|1.00|-0.6|+0|Separate early exits from full scans. Test a bounded vector search with exact first-match order.|
|linear_search_miss|0/2/1|1024|18.907|gcc 18.304|1.39|+27.8|+0|Separate early exits from full scans. Test a bounded vector search with exact first-match order.|
|substring_scan|0/3/0|8192|12.315|rust 4.640|3.57|+14.8|+0|Separate early exits from full scans. Test a bounded vector search with exact first-match order.|
|breadth_first|0/3/0|2048|8.273|rust 7.853|1.21|+28.9|+0|Split graph construction from traversal. Trace frontier storage, index checks and recursion.|
|shortest_path_dag|0/3/0|4096|10.682|gcc 7.346|1.71|-1.5|+0|Split graph construction from traversal. Trace frontier storage, index checks and recursion.|
|tree_depth_first|0/3/0|4096|15.654|gcc 5.715|2.11|-10.1|+0|Split graph construction from traversal. Trace frontier storage, index checks and recursion.|
|levenshtein|0/3/0|64|5.128|clang 3.374|1.59|+16.2|+0|Compare rolling row allocation and dependence across adjacent cells.|
|stable_filter|0/3/0|8192|9.478|clang 7.798|1.44|+1.8|+0|Trace predicate branches, retained writes and cleanup at different selectivities.|
|allocate_32b|0/3/0|1024|6.276|gcc 5.305|1.60|-1.0|+0|Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.|
|allocate_256kib|0/3/0|512|9.898|gcc 7.845|1.19|+0.8|+0|Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.|
|heap_churn|0/3/0|512|7.155|gcc 4.828|1.57|+8.3|+0|Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.|
|byte_reallocation|0/3/0|16384|15.497|gcc 8.877|1.66|+0.3|+3|Trace growth requests, copied bytes and initialization separately.|
|vec_growth|0/3/0|8192|9.812|rust 7.729|1.30|+1.4|+2|Trace growth requests, copied bytes and initialization separately.|
|arena_slots|0/3/0|1024|17.018|gcc 2.520|9.60|+0.4|+1|Check per-slot validation and per-byte initialized reads against a proven initialized region.|
|memory_copy|2/0/1|65536|11.182|rust 11.352|1.76|+0.1|+2|Compare the surviving bulk intrinsic with the linked libc routine across sizes and alignments.|
|memory_fill|0/0/3|65536|8.554|rust 8.574|1.62|+0.1|+1|Compare the surviving bulk intrinsic with the linked libc routine across sizes and alignments.|
|sequential_read|0/3/0|4096|47.343|gcc 16.370|8.01|+18.1|+0|Compare indirect bounds, checked offsets and dispatch. A single-arm unswitch regressed random reads.|
|random_read|0/3/0|4096|57.828|gcc 29.473|2.57|+4.9|+0|Compare indirect bounds, checked offsets and dispatch. A single-arm unswitch regressed random reads.|
|pointer_chase|0/0/3|2048|49.475|clang 49.317|2.86|+2.1|+0|Separate shuffle setup. Measure dependent load latency as the working set crosses caches.|
|stack_histogram|0/3/0|16384|8.809|clang 5.644|1.99|+0.9|+0|Check repeated-bin dependencies and initialization cost before adding private partial histograms.|
|vec_borrowed|0/3/0|8192|9.612|rust 7.537|1.30|+0.3|+0|Separate vector construction from consuming traversal and live suffix drop handling.|
|vec_owned|0/3/0|8192|9.661|rust 7.595|1.30|+0.9|+0|Separate vector construction from consuming traversal and live suffix drop handling.|
|hashmap_lookup|0/3/0|1024|11.806|gcc 4.993|1.96|+56.9|+0|Vary hash input, code location and batch length. Record probe lengths and branch misses.|
|hashmap_remove|0/3/0|1024|14.616|gcc 5.042|2.69|+99.2|+0|Vary hash input, code location and batch length. Record probe lengths and branch misses.|
|hashset|0/3/0|1024|11.976|clang 7.728|1.29|+179.0|+0|Vary hash input, code location and batch length. Record probe lengths and branch misses.|
|treemap|0/3/0|512|51.679|rust 18.295|3.48|+743.6|-74|Inspect node layout, comparisons and allocation visibility. libc node allocations can escape wrapping.|
|treeset|0/3/0|512|53.391|rust 39.696|2.32|-706.5|-74|Inspect node layout, comparisons and allocation visibility. libc node allocations can escape wrapping.|
|deque|0/3/0|2048|10.479|clang 2.428|4.51|+3.9|+0|Check wrap arithmetic, growth and split slices at the ring boundary.|
|sort_dedup|0/3/0|1024|26.731|rust 8.969|1.85|+1527.6|+0|Separate sorting from adjacent duplicate checks. Vary pivots, layout and duplicate density.|
|direct_call|0/3/0|32768|52.418|gcc 34.883|0.83|+0.4|+0|Compare the dependency chain and final add selection after inlining.|
|generic_trait|0/0/3|32768|34.999|clang 34.976|1.00|-0.3|+0|Compare the dependency chain and final add selection after inlining.|
|closure|0/0/3|32768|34.950|clang 34.971|1.00|+0.1|+0|Compare the dependency chain and final add selection after inlining.|
|indirect_call|0/3/0|32768|52.535|gcc 34.910|1.00|+0.4|+0|Keep both runtime choices live and compare indirect branch costs to the direct recurrence.|
|dynamic_trait|0/0/3|32768|43.595|gcc 43.531|0.93|+0.8|+0|Keep both runtime choices live and compare indirect branch costs to the direct recurrence.|
|iterator_fused|0/3/0|8192|8.770|clang 7.685|1.11|+18.5|+0|Check residual state, allocation and unrolling. Relink before attributing a timing difference.|
|iterator_stored|0/3/0|8192|13.725|clang 7.678|1.61|+17.7|+0|Check residual state, allocation and unrolling. Relink before attributing a timing difference.|
|enum_match|0/3/0|8192|16.582|gcc 12.341|1.44|+0.3|+0|Compare tag loads, conditional branches and arithmetic with equivalent discriminant distributions.|
|option_result|0/3/0|8192|11.090|gcc 8.879|1.31|+91.2|+0|Compare tag loads, conditional branches and arithmetic with equivalent discriminant distributions.|
|box_drop|0/3/0|1024|18.882|clang 13.255|1.14|+4.0|+0|Trace surviving allocation and destructor calls. Preserve observable allocation failure.|
|string_build|0/3/0|1024|4.819|gcc 2.322|2.10|-0.8|+0|Split variable-length append and growth from search. Preserve the suffix and UTF-8 boundaries.|
|string_find|0/3/0|1024|3.585|gcc 0.866|3.91|+0.0|+0|Split variable-length append and growth from search. Preserve the suffix and UTF-8 boundaries.|
|string_split|1/0/2|1024|6.479|gcc 6.439|2.01|+2.5|+11|Measure delimiter search, output allocation and copying separately.|
|string_replace|0/3/0|1024|11.337|clang 8.437|1.93|+2.1|+13|Measure delimiter search, output allocation and copying separately.|
|utf8_validate|0/3/0|1024|10.145|gcc 4.433|2.18|+3.3|+0|Time validation of a prepared buffer separately from fragment extension and checksum.|
|format_interpolate|3/0/0|256|11.710|rust 12.452|1.05|-0.6|+522|Trace conversion, temporary buffer allocation and final append.|
|integer_parse|0/3/0|2048|10.928|rust 8.711|1.29|+16.5|+0|Separate tokenization, range validation and conversion. Retain malformed and rounding edge cases.|
|float_parse|0/3/0|256|15.989|rust 2.922|3.99|+104.5|+0|Separate tokenization, range validation and conversion. Retain malformed and rounding edge cases.|
|json_roundtrip|0/3/0|128|23.193|rust 4.138|5.00|+198.7|+513|Separate owned field construction, validation and serialization. Compare a borrowed view.|
|csv_roundtrip|0/3/0|128|38.167|gcc 11.949|2.86|+94.3|+649|Separate owned field construction, validation and serialization. Compare a borrowed view.|
|thread_spawn_join|0/1/2|2|24.764|clang 23.374|2.27|+9.7|+13|Separate thread startup and join from result transfer. Count the worker outside caller counters.|
|mutex|0/3/0|2048|41.049|gcc 8.159|1.35|+1.6|+1|Compare uncontended guard acquisition, poisoning bookkeeping and release.|
|rwlock|0/3/0|1024|165.193|rust 54.782|5.71|+5.0|+1|Compare uncontended guard acquisition, poisoning bookkeeping and release.|
|mutex_two_threads|0/3/0|1024|142.360|rust 83.386|3.81|-51.8|+3|Control worker overlap, placement and cache-line sharing. Preserve ordering.|
|atomic_two_threads|0/3/0|4096|187.876|rust 99.702|8.04|+4.6|+2|Control worker overlap, placement and cache-line sharing. Preserve ordering.|
|bounded_channel|0/3/0|512|124.470|rust 41.451|2.40|+170.7|-3|Count wakeups, waits and handoff copies at fixed queue capacity.|
|thread_pool|0/3/0|64|87.844|rust 17.041|20.04|+378.4|+257|Compare per-job closures and joins with batch claims. Include startup and shutdown.|
|parallel_sum_1|0/3/0|65536|118.988|rust 78.270|2.36|+3.5|-1|Normalize worker participation and split spawn, computation, merge and teardown.|
|parallel_sum_2|0/3/0|65536|95.343|clang 66.373|1.58|+36.7|+8|Normalize worker participation and split spawn, computation, merge and teardown.|
|parallel_sum_4|0/3/0|65536|107.468|clang 70.139|1.43|+68.5|+12|Normalize worker participation and split spawn, computation, merge and teardown.|
|parallel_sort_2|0/3/0|2048|84.900|rust 31.516|5.31|+605.9|-5|Normalize worker participation and split spawn, computation, merge and teardown.|
|async_spawn_yield|0/3/0|128|90.417|gcc 0.722|57.81|+239.9|+901|Trace allocation per suspension, wake count and executor bookkeeping. Test stationary frames first.|
|future_poll|0/3/0|512|200.831|gcc 1.130|14.35|+7.3|+516|Trace allocation per suspension, wake count and executor bookkeeping. Test stationary frames first.|
|cancel_child|0/3/0|512|106.190|clang 13.118|25.04|+58.0|+1037|Separate eager cancellation propagation and waker work from the parent-link check.|
|buffered_lines|0/3/0|512|117.170|gcc 58.646|5.23|+504.5|+525|Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.|
|file_roundtrip|0/3/0|32768|39.965|rust 29.525|3.59|+7.7|+0|Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.|
|directory_roundtrip|0/0/3|4|58.904|gcc 58.482|1.83|+22.9|+35|Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.|
|tcp_echo|0/0/3|8|46.590|clang 40.737|7.36|+14.1|+26|Compare syscall counts and loopback scheduling under equal packet and connection lifetimes.|
|udp_echo|0/2/1|16|82.706|gcc 65.539|36.08|+31.9|+82|Compare syscall counts and loopback scheduling under equal packet and connection lifetimes.|
|sqlite_insert_sum|0/0/3|64|87.864|clang 92.518|1.00|-79.1|+0|Separate binding and stepping from engine time under identical autocommit behavior.|
|process_status|0/0/3|1|566.110|gcc 575.125|3.33|+6.8|+3|Measure launch and wait with child counters. Caller-only cycles miss most of this path.|
|http_parse|0/3/0|32|47.112|gcc 7.566|6.69|+147.6|+736|Separate request formatting and owned header allocation from validation on a shared buffer.|

## Native

|Kernel|W/L/?|N|tep µs|Fastest µs|Instructions ×|Branch misses Δ|Requests Δ|Next experiment|
|---|---:|---:|---:|---|---:|---:|---:|---|
|integer_mix|0/0/3|8192|13.064|clang 13.027|1.00|-0.1|+0|Count cycles on the modular recurrence. Try independent streams only as a separate workload.|
|float_recurrence|0/0/3|4096|9.773|clang 9.771|1.00|-0.0|+0|Check scalar dependence latency, register moves and rounding at each update.|
|harmonic_oscillator|0/0/3|4096|15.159|clang 15.073|1.00|-0.0|+0|Check scalar dependence latency, register moves and rounding at each update.|
|vector_add|3/0/0|4096|4.093|clang 4.657|0.75|-0.0|+0|Separate input conversion, packed arithmetic and ordered accumulation. Recheck tails.|
|dot_product|3/0/0|4096|3.552|clang 4.018|0.78|-0.1|+0|Separate input conversion, packed arithmetic and ordered accumulation. Recheck tails.|
|matrix_multiply|1/0/2|16|1.481|clang 1.497|1.06|-2.3|+0|Vary matrix shape. Split guard, transpose and multiply costs without reordering the sum.|
|matrix_transposed|0/2/1|16|1.543|rust 1.268|1.21|+8.8|+0|Vary matrix shape. Split guard, transpose and multiply costs without reordering the sum.|
|integer_reduction|3/0/0|32768|3.326|rust 4.756|0.79|-0.0|+0|Compare a prebuilt input with generated values. Inspect recurrence and widening costs separately.|
|midpoint_integral|0/3/0|8192|9.875|gcc 8.730|1.03|+0.1|+0|Audit conversions and invariant factors before the ordered sum.|
|polynomial|0/0/3|8192|9.081|clang 9.056|1.00|-0.0|+0|Audit conversions and invariant factors before the ordered sum.|
|mandelbrot|0/2/1|16|7.913|gcc 7.821|0.84|-14.4|+0|Measure the distribution of escape iterations and divergent branches across pixels.|
|simd_u32x4|0/1/2|4096|12.476|gcc 12.394|0.54|-0.0|+0|Compare lane operations and the final horizontal reduction to an intrinsic-only loop.|
|heapsort|0/3/0|1024|30.315|rust 19.472|1.56|+2109.9|+0|Check sift branch misses at equal addresses and audit surviving child bounds checks.|
|binary_heap|0/3/0|1024|46.348|rust 21.210|2.30|+3375.3|+2|Check sift branch misses at equal addresses and audit surviving child bounds checks.|
|binary_search|0/3/0|4096|1.184|clang 1.063|1.17|+0.2|+0|Time already constructed keys. The complete result includes initialization and queries.|
|linear_search|0/3/0|1024|14.068|gcc 6.438|4.42|-5.3|+0|Separate early exits from full scans. Test a bounded vector search with exact first-match order.|
|linear_search_miss|0/3/0|1024|18.394|gcc 8.299|4.49|-0.9|+0|Separate early exits from full scans. Test a bounded vector search with exact first-match order.|
|substring_scan|0/3/0|8192|11.841|rust 3.464|6.84|+11.9|+0|Separate early exits from full scans. Test a bounded vector search with exact first-match order.|
|breadth_first|0/3/0|2048|8.315|rust 7.528|1.46|+27.7|+0|Split graph construction from traversal. Trace frontier storage, index checks and recursion.|
|shortest_path_dag|0/3/0|4096|10.596|gcc 7.336|1.74|-0.4|+0|Split graph construction from traversal. Trace frontier storage, index checks and recursion.|
|tree_depth_first|0/3/0|4096|13.776|gcc 5.533|2.23|-6.2|+0|Split graph construction from traversal. Trace frontier storage, index checks and recursion.|
|levenshtein|0/3/0|64|5.152|clang 2.760|1.76|+16.3|+0|Compare rolling row allocation and dependence across adjacent cells.|
|stable_filter|0/3/0|8192|8.895|rust 5.389|2.54|+54.4|+0|Trace predicate branches, retained writes and cleanup at different selectivities.|
|allocate_32b|0/3/0|1024|6.304|clang 5.285|1.60|-0.9|+0|Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.|
|allocate_256kib|0/3/0|512|9.450|gcc 8.175|1.19|-0.5|+0|Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.|
|heap_churn|0/3/0|512|7.216|gcc 5.117|1.57|+10.7|+0|Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.|
|byte_reallocation|0/3/0|16384|15.518|clang 7.788|1.87|+4.3|+3|Trace growth requests, copied bytes and initialization separately.|
|vec_growth|0/3/0|8192|9.507|gcc 7.706|1.37|+2.8|+3|Trace growth requests, copied bytes and initialization separately.|
|arena_slots|0/3/0|1024|15.978|clang 1.523|22.33|+0.7|+1|Check per-slot validation and per-byte initialized reads against a proven initialized region.|
|memory_copy|2/0/1|65536|11.171|gcc 11.338|1.70|+0.1|+2|Compare the surviving bulk intrinsic with the linked libc routine across sizes and alignments.|
|memory_fill|0/0/3|65536|8.528|rust 8.575|1.61|+0.1|+1|Compare the surviving bulk intrinsic with the linked libc routine across sizes and alignments.|
|sequential_read|0/3/0|4096|47.359|gcc 16.295|8.27|+17.3|+0|Compare indirect bounds, checked offsets and dispatch. A single-arm unswitch regressed random reads.|
|random_read|0/3/0|4096|58.267|gcc 29.211|2.58|+3.3|+0|Compare indirect bounds, checked offsets and dispatch. A single-arm unswitch regressed random reads.|
|pointer_chase|0/0/3|2048|49.497|gcc 49.472|2.20|+3.4|+0|Separate shuffle setup. Measure dependent load latency as the working set crosses caches.|
|stack_histogram|0/3/0|16384|8.808|rust 5.036|2.40|+0.6|+0|Check repeated-bin dependencies and initialization cost before adding private partial histograms.|
|vec_borrowed|0/3/0|8192|9.247|gcc 7.601|1.37|-0.3|+0|Separate vector construction from consuming traversal and live suffix drop handling.|
|vec_owned|0/3/0|8192|9.275|clang 7.579|1.34|+0.2|+0|Separate vector construction from consuming traversal and live suffix drop handling.|
|hashmap_lookup|0/3/0|1024|11.629|gcc 5.133|1.87|+52.9|+0|Vary hash input, code location and batch length. Record probe lengths and branch misses.|
|hashmap_remove|0/3/0|1024|14.738|gcc 5.088|2.58|+90.8|+0|Vary hash input, code location and batch length. Record probe lengths and branch misses.|
|hashset|0/3/0|1024|9.594|clang 7.487|1.25|+2.6|+0|Vary hash input, code location and batch length. Record probe lengths and branch misses.|
|treemap|0/3/0|512|47.979|rust 24.548|3.46|-272.6|-74|Inspect node layout, comparisons and allocation visibility. libc node allocations can escape wrapping.|
|treeset|0/3/0|512|48.845|rust 29.210|2.34|+246.5|-74|Inspect node layout, comparisons and allocation visibility. libc node allocations can escape wrapping.|
|deque|0/3/0|2048|10.165|clang 2.258|5.39|+3.6|+0|Check wrap arithmetic, growth and split slices at the ring boundary.|
|sort_dedup|0/3/0|1024|17.188|rust 8.767|2.17|+488.1|+0|Separate sorting from adjacent duplicate checks. Vary pivots, layout and duplicate density.|
|direct_call|0/3/0|32768|52.438|gcc 34.886|0.81|+0.8|+0|Compare the dependency chain and final add selection after inlining.|
|generic_trait|0/0/3|32768|34.977|clang 34.923|1.00|+0.0|+0|Compare the dependency chain and final add selection after inlining.|
|closure|0/0/3|32768|35.077|clang 34.942|1.00|-0.4|+0|Compare the dependency chain and final add selection after inlining.|
|indirect_call|0/3/0|32768|52.521|gcc 43.755|1.00|-0.4|+0|Keep both runtime choices live and compare indirect branch costs to the direct recurrence.|
|dynamic_trait|0/0/3|32768|43.605|clang 43.586|0.93|-0.6|+0|Keep both runtime choices live and compare indirect branch costs to the direct recurrence.|
|iterator_fused|0/3/0|8192|8.772|rust 8.036|1.18|+17.7|+0|Check residual state, allocation and unrolling. Relink before attributing a timing difference.|
|iterator_stored|0/3/0|8192|13.663|clang 8.500|3.22|+17.7|+0|Check residual state, allocation and unrolling. Relink before attributing a timing difference.|
|enum_match|0/3/0|8192|16.007|gcc 12.378|1.41|+0.4|+0|Compare tag loads, conditional branches and arithmetic with equivalent discriminant distributions.|
|option_result|0/3/0|8192|11.090|gcc 8.946|1.26|+129.9|+0|Compare tag loads, conditional branches and arithmetic with equivalent discriminant distributions.|
|box_drop|0/3/0|1024|18.762|gcc 13.313|1.14|+1.0|+0|Trace surviving allocation and destructor calls. Preserve observable allocation failure.|
|string_build|0/3/0|1024|4.809|clang 1.941|3.50|+0.1|+0|Split variable-length append and growth from search. Preserve the suffix and UTF-8 boundaries.|
|string_find|0/3/0|1024|3.564|gcc 0.953|3.91|-0.2|+0|Split variable-length append and growth from search. Preserve the suffix and UTF-8 boundaries.|
|string_split|1/0/2|1024|6.491|gcc 6.454|2.17|+4.2|+11|Measure delimiter search, output allocation and copying separately.|
|string_replace|0/3/0|1024|11.259|clang 7.904|2.21|+3.2|+13|Measure delimiter search, output allocation and copying separately.|
|utf8_validate|0/3/0|1024|10.237|gcc 4.651|2.56|+3.1|+0|Time validation of a prepared buffer separately from fragment extension and checksum.|
|format_interpolate|3/0/0|256|12.202|rust 12.662|1.03|-0.1|+522|Trace conversion, temporary buffer allocation and final append.|
|integer_parse|0/3/0|2048|11.230|rust 9.277|1.28|+17.2|+0|Separate tokenization, range validation and conversion. Retain malformed and rounding edge cases.|
|float_parse|0/3/0|256|15.834|rust 2.939|3.98|+100.6|+0|Separate tokenization, range validation and conversion. Retain malformed and rounding edge cases.|
|json_roundtrip|0/3/0|128|23.357|rust 4.305|5.06|+202.8|+513|Separate owned field construction, validation and serialization. Compare a borrowed view.|
|csv_roundtrip|0/3/0|128|36.879|gcc 12.055|2.91|+98.0|+649|Separate owned field construction, validation and serialization. Compare a borrowed view.|
|thread_spawn_join|0/1/2|2|24.174|clang 23.091|2.27|+10.0|+13|Separate thread startup and join from result transfer. Count the worker outside caller counters.|
|mutex|0/3/0|2048|45.072|clang 8.629|1.35|+1.6|+1|Compare uncontended guard acquisition, poisoning bookkeeping and release.|
|rwlock|0/3/0|1024|115.072|rust 41.302|5.44|+2.9|+1|Compare uncontended guard acquisition, poisoning bookkeeping and release.|
|mutex_two_threads|0/3/0|1024|151.246|rust 87.017|3.46|-103.9|+3|Control worker overlap, placement and cache-line sharing. Preserve ordering.|
|atomic_two_threads|0/3/0|4096|188.250|rust 100.087|8.03|+1.7|+2|Control worker overlap, placement and cache-line sharing. Preserve ordering.|
|bounded_channel|0/3/0|512|128.028|rust 40.267|2.41|+165.5|-3|Count wakeups, waits and handoff copies at fixed queue capacity.|
|thread_pool|0/3/0|64|86.360|gcc 16.864|41.02|+369.9|+267|Compare per-job closures and joins with batch claims. Include startup and shutdown.|
|parallel_sum_1|0/3/0|65536|129.042|gcc 74.509|1.80|+11.8|+6|Normalize worker participation and split spawn, computation, merge and teardown.|
|parallel_sum_2|0/3/0|65536|103.855|gcc 66.025|1.12|+36.1|+8|Normalize worker participation and split spawn, computation, merge and teardown.|
|parallel_sum_4|0/3/0|65536|117.647|gcc 70.232|0.99|+67.6|+12|Normalize worker participation and split spawn, computation, merge and teardown.|
|parallel_sort_2|0/3/0|2048|86.838|rust 31.741|6.09|+606.4|-5|Normalize worker participation and split spawn, computation, merge and teardown.|
|async_spawn_yield|0/3/0|128|62.700|gcc 0.540|57.75|+247.9|+901|Trace allocation per suspension, wake count and executor bookkeeping. Test stationary frames first.|
|future_poll|0/3/0|512|118.357|gcc 0.723|14.34|+6.5|+516|Trace allocation per suspension, wake count and executor bookkeeping. Test stationary frames first.|
|cancel_child|0/3/0|512|160.388|gcc 17.579|25.02|+63.6|+1037|Separate eager cancellation propagation and waker work from the parent-link check.|
|buffered_lines|0/3/0|512|113.532|gcc 58.737|5.23|-0.9|+525|Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.|
|file_roundtrip|0/3/0|32768|55.496|rust 39.281|9.40|+9.6|+0|Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.|
|directory_roundtrip|0/0/3|4|107.984|rust 103.696|0.94|+0.1|-3|Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.|
|tcp_echo|0/0/3|8|69.679|gcc 63.841|7.29|+14.7|+26|Compare syscall counts and loopback scheduling under equal packet and connection lifetimes.|
|udp_echo|0/2/1|16|76.993|gcc 58.718|36.17|+32.2|+82|Compare syscall counts and loopback scheduling under equal packet and connection lifetimes.|
|sqlite_insert_sum|0/0/3|64|121.365|gcc 114.318|1.00|-110.3|+0|Separate binding and stepping from engine time under identical autocommit behavior.|
|process_status|0/0/3|1|539.912|rust 520.317|0.93|-1.5|+0|Measure launch and wait with child counters. Caller-only cycles miss most of this path.|
|http_parse|0/3/0|32|58.291|clang 8.270|6.21|+134.9|+736|Separate request formatting and owned header allocation from validation on a shared buffer.|
