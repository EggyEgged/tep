# Adverse results and competitive gaps

[Full ledger](REPORT.md) · [Relinks](../../results/linux-x64-dev6/layouts.json.gz) · [Profiles and repeated peaks](../../results/linux-x64-dev6/diagnostics.json.gz) · [Discarded experiments](../../../../docs/performance/DEV6.md#regression-and-experiment-ledger) · [Interpretation](../../../../docs/performance/DEV6.md)

## Other studies

The first complete [candidate](../../results/linux-x64-dev6/before-callbacks) lost on four two-worker reductions. The [diagnosis and correction](../../../../docs/performance/DEV6.md#from-a-regression-to-a-direct-parallel-callback) include the change in active lanes. The final historical tables below keep the original denominator.

For worker programs see the [initial and extended ranges](SUPPLEMENT.md#concurrent-allocation-ranges) including cumulative bytes. Separate ledgers cover [parallel scaling and channels](SYNC.md), [task fairness and scheduler cost](ASYNC.md), [network overload](../../dev6/net/REPORT.md), [latency misses](../../dev6/net/BUDGET.md) and [post-close retention](../../../../docs/performance/MEMORY.md#connections-pages-and-retained-storage).

## Time versus dev.5

Every separated time loss is included, along with prior regressions and selected systems controls. Deltas are dev.6 minus dev.5 for the primary run. The five padded links reuse the same kernel objects and a different sequence of inputs. Ratios below one favor dev.5. Some cases ignore their seed. None of these auxiliary runs changes the primary decisions.

|Profile|Case|N|Primary|Δ µs|Δ instructions|Δ branch misses|0 B|64 B|144 B|256 B|512 B|
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
|portable|box_drop|1024|open|-0.243|-0.3|-0.1|1.004|1.003|0.994|0.994|0.993|
|portable|thread_spawn_join|4|open|+3.906|-1216.0|-0.4|1.039|1.006|1.021|1.005|1.056|
|portable|mutex|4096|open|-6.774|+0.0|-0.1|0.935|0.984|1.088|1.003|1.032|
|portable|rwlock|2048|open|+23.624|+0.0|-0.5|1.050|1.001|0.989|1.079|0.962|
|portable|atomic_two_threads|4096|win|-87.010|-94223.7|-3.9|1.822|2.086|1.827|1.761|1.876|
|portable|atomic_two_threads|8192|win|-140.054|-188523.3|-5.7|1.987|1.820|2.009|1.786|1.969|
|portable|atomic_two_threads|16384|win|-468.031|-376910.0|-1.0|2.099|2.049|2.066|1.947|1.888|
|portable|bounded_channel|1024|open|+2.795|-21492.0|-92.2|1.136|1.266|1.257|1.186|1.076|
|portable|thread_pool|128|win|-28.372|-28901.8|-66.4|1.298|1.386|1.321|1.334|1.228|
|portable|parallel_sum_1|131072|win|-92.773|-524531.7|-7.9|1.611|1.635|1.633|1.625|1.626|
|portable|parallel_sum_2|65536|win|-19.125|-35103.0|-25.1|1.249|1.275|1.274|1.248|1.241|
|portable|parallel_sum_2|131072|win|-33.315|-67861.2|-27.3|1.247|1.223|1.273|1.274|1.163|
|portable|parallel_sum_2|262144|win|-58.659|-133501.0|-36.8|1.283|1.317|1.253|1.292|1.270|
|portable|parallel_sum_4|131072|win|-26.742|-3800.0|-39.7|1.126|1.157|1.183|1.448|1.240|
|portable|parallel_sort_2|2048|win|-60.912|-414526.9|-610.1|3.626|3.475|3.541|3.611|3.585|
|portable|parallel_sort_2|4096|win|-115.518|-926875.3|-1264.6|4.892|4.959|5.165|4.981|4.993|
|portable|parallel_sort_2|8192|win|-234.569|-1976227.4|-2539.5|7.296|7.106|7.071|7.186|6.778|
|portable|async_spawn_yield|128|open|-15.446|-78263.2|+0.3|1.377|1.436|1.453|1.466|1.388|
|portable|async_spawn_yield|256|open|-29.115|-156347.4|+0.7|1.434|1.499|1.353|1.451|1.409|
|portable|async_spawn_yield|512|win|-68.725|-318780.3|+2.3|1.493|1.413|1.466|1.388|1.399|
|portable|cancel_child|512|open|-20.221|-57545.3|-2.3|1.596|1.329|1.386|1.483|1.348|
|portable|cancel_child|1024|open|-37.843|-126309.3|-8.6|1.189|1.245|1.306|1.449|1.284|
|portable|cancel_child|2048|open|-141.763|-249217.0|-0.2|1.326|1.513|1.186|1.413|1.246|
|portable|buffered_lines|512|win|-72.562|-566407.5|-768.5|2.036|1.997|2.124|1.949|2.134|
|portable|buffered_lines|1024|win|-115.491|-1132083.5|-1682.4|2.754|2.717|2.414|2.657|2.487|
|portable|buffered_lines|2048|win|-243.810|-2263790.7|-3060.8|2.614|2.465|2.649|2.768|2.915|
|portable|file_roundtrip|65536|open|+17.658|-5.2|-3.5|0.944|0.998|0.977|0.906|1.128|
|portable|directory_roundtrip|8|open|-15.473|+36.0|-1.0|0.946|0.994|1.031|0.872|0.913|
|portable|tcp_echo|16|open|+6.928|-2785.0|+2.2|0.975|1.003|1.029|1.020|0.988|
|portable|udp_echo|32|open|-28.743|-96437.3|-1.4|1.138|1.147|1.146|1.149|1.124|
|portable|sqlite_insert_sum|128|open|+0.748|+0.0|-6.0|0.933|0.930|0.963|0.858|0.984|
|portable|process_status|2|open|-59.547|+0.0|+0.5|0.919|1.007|0.991|0.965|1.125|
|portable|http_parse|64|open|+4.371|+2.7|+95.5|0.917|0.915|0.989|0.933|1.059|
|portable|future_poll|1024|open|-8.846|-8238.8|+15.7|1.843|1.864|1.765|1.910|1.851|
|portable|mutex_two_threads|2048|open|-9.906|-14298.0|+15.0|0.943|1.101|1.059|1.107|0.970|
|native|treeset|512|open|+0.115|+0.0|+1.2|1.006|0.996|1.012|0.997|1.000|
|native|treeset|1024|open|-1.074|+0.0|-20.7|0.997|1.007|1.011|1.013|1.002|
|native|treeset|2048|open|-4.095|+0.0|-6.0|0.997|1.011|1.000|1.008|0.988|
|native|thread_spawn_join|4|open|-1.913|-1208.8|-0.3|0.971|0.932|0.956|1.152|0.946|
|native|mutex|4096|open|+0.085|+0.0|+0.1|1.251|1.056|1.024|1.099|0.976|
|native|rwlock|2048|open|-10.373|+0.0|+0.2|0.942|1.004|1.105|0.920|0.887|
|native|atomic_two_threads|4096|win|-104.829|-94252.7|-6.2|1.976|1.869|1.975|2.033|1.853|
|native|atomic_two_threads|8192|win|-184.180|-188493.0|-5.8|1.777|2.048|1.979|2.047|2.059|
|native|atomic_two_threads|16384|win|-417.310|-376817.0|+0.0|2.102|1.992|2.037|2.254|2.001|
|native|bounded_channel|1024|open|-47.990|-24339.5|-121.0|1.280|1.323|1.158|1.219|1.181|
|native|thread_pool|128|win|-27.910|-28835.5|-86.4|1.281|1.319|1.278|1.235|1.322|
|native|parallel_sum_1|131072|win|-92.444|-524531.8|-8.9|1.443|1.629|1.490|1.682|1.674|
|native|parallel_sum_2|65536|win|-21.184|-35086.2|-24.8|1.229|1.262|1.187|1.178|1.195|
|native|parallel_sum_2|131072|win|-31.940|-67795.8|-25.2|1.192|1.192|1.191|1.191|1.215|
|native|parallel_sum_2|262144|win|-52.398|-133359.5|-27.8|1.214|1.225|1.197|1.224|1.213|
|native|parallel_sum_4|131072|win|-34.170|-25269.2|-42.3|1.153|1.064|1.190|1.240|1.230|
|native|parallel_sort_2|2048|win|-63.915|-429455.8|-623.5|3.628|3.540|3.733|3.814|3.916|
|native|parallel_sort_2|4096|win|-121.635|-956900.3|-1279.6|5.538|5.483|5.477|5.673|5.510|
|native|parallel_sort_2|8192|win|-246.431|-2058836.8|-2687.5|8.078|7.955|7.903|8.134|7.810|
|native|async_spawn_yield|128|open|-12.136|-78263.5|-0.2|1.425|1.401|1.443|1.405|1.440|
|native|async_spawn_yield|256|win|-32.504|-156350.6|+1.0|1.429|1.420|1.423|1.464|1.463|
|native|async_spawn_yield|512|win|-69.630|-318795.8|-3.1|1.440|1.466|1.485|1.428|1.643|
|native|cancel_child|512|open|-19.780|-57652.8|-10.5|1.280|1.311|1.308|1.318|1.266|
|native|cancel_child|1024|open|-45.117|-126311.5|-5.5|1.471|1.365|1.286|1.686|1.277|
|native|cancel_child|2048|open|-103.287|-249120.0|+4.0|1.377|1.460|1.476|1.531|1.384|
|native|buffered_lines|512|win|-56.646|-566819.4|-544.9|2.079|1.992|1.933|2.088|2.114|
|native|buffered_lines|1024|win|-122.088|-1133252.1|-994.1|2.533|2.451|2.534|2.457|2.607|
|native|buffered_lines|2048|win|-157.128|-2265838.7|-1855.8|2.849|2.750|2.797|2.476|2.856|
|native|file_roundtrip|65536|open|-0.675|-11.1|-1.0|1.020|0.761|1.401|0.916|0.956|
|native|directory_roundtrip|8|open|-12.649|+36.0|+0.5|1.060|0.993|1.029|1.011|1.006|
|native|tcp_echo|16|open|-1.792|-2787.0|+0.3|1.211|1.059|1.211|1.170|1.032|
|native|udp_echo|32|open|-9.750|-96518.7|-1.5|1.189|1.035|1.187|1.032|1.228|
|native|sqlite_insert_sum|128|open|+0.278|+620.9|+169.0|1.312|1.206|1.156|0.933|0.951|
|native|process_status|2|open|+38.690|+0.0|+0.0|0.989|0.846|1.046|0.773|0.765|
|native|http_parse|64|open|+4.072|+0.0|-0.3|1.025|0.973|0.972|1.037|1.019|
|native|future_poll|1024|win|-4.119|-8236.4|+14.9|1.506|1.642|1.831|1.651|1.767|
|native|mutex_two_threads|2048|open|+4.378|-15049.8|+18.0|0.933|0.951|0.957|0.974|0.980|

## Memory increases versus dev.5

All separated increases are included. Peak RSS uses KiB. Peak live heap and cumulative requests use bytes. The last column shows the minimum and maximum peak in 100 additional invocations per version for each live-heap loss, with dev.5 first.

|Profile|Case|N|Measure|dev.5|dev.6|Δ|Repeat ranges|
|---|---|---:|---|---:|---:|---:|---|

No comparison showed a separated increase in any of the three measures. Variable and overlapping observations remain unresolved.

## Independent replay of adverse results

This table includes each dev.5 timing loss from either run. The original objects were relinked without counter setup. Seeds and trial order changed. A repeated loss requires separated intervals in both runs. The primary score stays fixed.

|Build|Work|N|Primary|Replay|Primary change µs|Replay change µs|
|---|---|---:|---|---|---:|---:|

Neither series had a separated timing loss against dev.5.

## Largest repeatable time gaps

Worst absolute deficit for each kernel with a separated loss to the best control in both timing series. The control shown is fastest on the primary row. Instructions and voluntary switches are the candidate minus that control. Instructions are per invocation on the caller. Switch counts include the full process and can depend on the calibrated repetition count.

|Work|Build|N|Fastest|Time deficit µs|Replay deficit µs|Δ instructions|Δ voluntary switches|
|---|---|---:|---|---:|---:|---:|---:|
|bounded_channel|native|2048|rust|424.568|369.146|+185261.2|-126.0|
|mutex_two_threads|portable|4096|rust|388.850|346.719|+328268.0|+12.5|
|cancel_child|portable|2048|gcc|304.429|224.997|+1059982.1|-7.0|
|mutex|portable|8192|gcc|245.568|163.215|+205068.8|+0.0|
|rwlock|portable|4096|rust|236.328|234.957|+790894.8|+0.0|
|thread_pool|portable|256|clang|157.875|132.628|+269195.5|+217.5|
|async_spawn_yield|portable|512|clang|156.305|138.461|+822517.3|+0.0|
|heapsort|portable|4096|rust|125.934|120.397|+450998.5|+0.0|
|sequential_read|native|16384|gcc|121.520|121.215|+3972345.9|+0.0|
|random_read|portable|16384|clang|92.929|90.030|+3555571.8|+0.0|
|file_roundtrip|portable|131072|rust|80.842|62.279|+932012.2|+0.0|
|http_parse|portable|128|clang|74.717|60.566|+652217.3|+0.0|
|parallel_sum_4|native|262144|gcc|72.096|71.778|-259138.5|+43.5|
|direct_call|portable|131072|gcc|71.674|71.042|-196528.8|+0.0|
|indirect_call|portable|131072|gcc|70.661|70.153|+50.8|+0.0|
|arena_slots|portable|4096|gcc|57.904|58.066|+1454449.7|+0.0|
|parallel_sum_2|native|262144|gcc|56.213|53.309|+198832.0|+12.0|
|hashmap_remove|native|4096|clang|53.049|35.653|+491089.4|+0.0|
|treemap|native|2048|rust|44.471|49.288|+1470997.0|+0.0|
|linear_search_miss|native|4096|gcc|42.004|42.691|+1437193.0|+0.0|
|tree_depth_first|portable|16384|gcc|38.984|35.463|+489316.3|+0.0|
|csv_roundtrip|portable|512|gcc|36.326|34.582|+545626.7|+0.0|
|substring_scan|native|32768|rust|32.826|33.441|+787335.7|+0.0|
|linear_search|native|4096|gcc|32.766|33.242|+1125092.4|+0.0|
|byte_reallocation|native|65536|clang|30.701|30.501|+611708.6|+0.0|
|hashset|native|4096|clang|29.299|21.195|+49492.1|+0.0|
|hashmap_lookup|portable|4096|clang|26.155|18.714|+233649.8|+0.0|
|box_drop|native|4096|clang|25.931|22.287|+180302.4|+0.0|
|levenshtein|portable|256|clang|25.188|24.741|+566091.4|+0.0|
|iterator_stored|portable|32768|clang|24.036|24.212|+376847.0|+0.0|
|simd_u32x4|portable|16384|rust|22.507|22.578|-16364.3|+0.0|
|deque|native|8192|clang|20.819|20.776|+478410.5|+0.0|
|binary_heap|portable|4096|clang|20.021|18.165|+513322.2|+0.0|
|enum_match|portable|32768|gcc|17.110|16.894|+393244.6|+0.0|
|breadth_first|portable|8192|rust|14.624|16.593|+79783.3|+0.0|
|stack_histogram|native|65536|clang|14.500|14.778|+459539.4|+0.0|
|treeset|native|1024|rust|14.433|7.171|+470641.2|+0.0|
|stable_filter|native|32768|rust|14.167|14.908|+383922.4|+0.0|
|shortest_path_dag|portable|16384|gcc|13.543|13.104|+360446.1|+0.0|
|future_poll|portable|2048|gcc|13.122|16.433|+102066.5|+0.0|
|vec_growth|portable|32768|rust|11.556|8.520|+204634.6|+0.0|
|heap_churn|native|2048|gcc|10.356|10.114|+180186.1|+0.0|
|option_result|native|32768|rust|8.860|6.698|+427431.4|+0.0|
|string_build|native|4096|clang|8.450|7.758|+246450.2|+0.0|
|vec_borrowed|portable|32768|rust|8.254|8.339|+204793.3|+0.0|
|allocate_256kib|portable|2048|gcc|8.102|5.155|+102421.1|+0.0|
|vec_owned|portable|32768|rust|7.232|7.907|+204789.3|+0.0|
|midpoint_integral|portable|32768|gcc|6.209|6.063|+65553.3|+0.0|
|matrix_transposed|native|64|gcc|5.730|6.016|+112409.0|+0.0|
|iterator_fused|portable|32768|clang|4.372|4.373|+65536.7|+0.0|
|utf8_validate|portable|4096|gcc|3.820|3.338|+47941.3|+0.0|
|allocate_32b|native|4096|clang|3.169|3.660|+204822.1|+0.0|
|string_find|portable|4096|gcc|1.187|1.326|+29542.4|+0.0|
|mandelbrot|portable|32|gcc|1.070|1.220|-25467.0|+0.0|

## Competitive gaps by kernel

Each entry accounts for all six measurements of one kernel. Counts are wins / losses / ties / unresolved / unavailable against the best C or Rust result per metric. The old column uses the published dev.5 decisions. The new columns use the dev.6 run. The ratio is the geometric mean of the fastest control time divided by dev.6 time. The last columns show the largest separated time deficit in µs and live-byte excess in B, independently. A dash means no established loss. The [differences file](../../results/linux-x64-dev6/gaps.csv) resolves every profile, size and rival with counter differences where available.

|Family|Kernel|Old time|Time|Heap|RSS|Speed ratio|Worst µs|Worst B|
|---|---|---|---|---|---|---:|---:|---:|
|Scalar|integer_mix|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.998×|—|—|
|Scalar|float_recurrence|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.997×|—|—|
|Scalar|midpoint_integral|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.861×|6.209|—|
|Scalar|polynomial|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|1.000×|—|—|
|Scalar|mandelbrot|0/2/0/4/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.983×|1.070|—|
|Scalar|harmonic_oscillator|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/1/0/5/0|0.997×|—|—|
|Dense|vector_add|6/0/0/0/0|4/0/0/2/0|0/0/6/0/0|0/0/0/6/0|1.076×|—|—|
|Dense|dot_product|6/0/0/0/0|5/0/0/1/0|0/0/6/0/0|0/0/0/6/0|1.083×|—|—|
|Dense|integer_reduction|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/0/0/6/0|1.428×|—|—|
|Dense|matrix_multiply|1/0/0/5/0|1/0/0/5/0|0/0/6/0/0|0/0/0/6/0|1.011×|—|—|
|Dense|matrix_transposed|0/5/0/1/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.916×|5.730|—|
|Dense|simd_u32x4|0/3/0/3/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.658×|22.507|—|
|Search|binary_search|0/4/0/2/0|0/5/0/1/0|0/0/6/0/0|0/0/0/6/0|0.953×|0.138|—|
|Search|linear_search|0/4/0/2/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.658×|32.766|—|
|Search|linear_search_miss|0/4/0/2/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.651×|42.004|—|
|Search|substring_scan|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.335×|32.826|—|
|Search|levenshtein|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.639×|25.188|—|
|Search|stable_filter|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.711×|14.167|—|
|Graph|breadth_first|0/5/0/1/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.850×|14.624|—|
|Graph|shortest_path_dag|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.689×|13.543|—|
|Graph|tree_depth_first|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.389×|38.984|—|
|Graph|pointer_chase|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.996×|—|—|
|Graph|random_read|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.539×|92.929|—|
|Graph|sequential_read|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.345×|121.520|—|
|Storage|allocate_32b|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.857×|3.169|—|
|Storage|allocate_256kib|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.824×|8.102|—|
|Storage|byte_reallocation|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.536×|30.701|—|
|Storage|arena_slots|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.120×|57.904|32|
|Storage|memory_copy|1/0/0/5/0|2/0/0/4/0|0/6/0/0/0|0/0/0/6/0|1.012×|—|64|
|Storage|memory_fill|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|1.001×|—|32|
|Storage|stack_histogram|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.611×|14.500|—|
|Storage|heap_churn|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.786×|10.356|32768|
|Storage|box_drop|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.688×|25.931|—|
|Vectors|vec_growth|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.786×|11.556|—|
|Vectors|vec_borrowed|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/3/0/3/0|0.800×|8.254|—|
|Vectors|vec_owned|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/3/0/3/0|0.806×|7.232|—|
|Vectors|iterator_fused|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/5/0/1/0|0.894×|4.372|—|
|Vectors|iterator_stored|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.588×|24.036|—|
|Tables|hashmap_lookup|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/2/0/4/0|0.592×|26.155|122864|
|Tables|hashmap_remove|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/3/0/3/0|0.408×|53.049|122864|
|Tables|hashset|1/4/0/1/0|1/4/0/1/0|0/6/0/0/0|0/0/0/6/0|0.838×|29.299|122864|
|Ordered|treemap|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/4/0/2/0|0.727×|44.471|65536|
|Ordered|treeset|1/3/0/2/0|1/3/0/2/0|0/6/0/0/0|0/4/0/2/0|0.926×|14.433|49152|
|Ordered|deque|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/3/0/3/0|0.320×|20.819|65536|
|Ordered|binary_heap|2/2/0/2/0|2/2/0/2/0|0/0/6/0/0|0/3/0/3/0|1.005×|20.021|—|
|Ordering|heapsort|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.524×|125.934|—|
|Ordering|sort_dedup|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/1/0/5/0|2.368×|—|—|
|Ordering|parallel_sort_2|0/6/0/0/0|6/0/0/0/0|6/0/0/0/0|0/0/0/6/0|1.697×|—|—|
|Calls|direct_call|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/4/0/2/0|0.663×|71.674|—|
|Calls|indirect_call|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.745×|70.661|—|
|Calls|generic_trait|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/4/0/2/0|0.997×|—|—|
|Calls|dynamic_trait|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/2/0/4/0|0.998×|—|—|
|Calls|closure|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|1.000×|—|—|
|Calls|enum_match|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.756×|17.110|—|
|Calls|option_result|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.800×|8.860|—|
|Text|string_build|0/6/0/0/0|0/6/0/0/0|6/0/0/0/0|0/2/0/4/0|0.511×|8.450|—|
|Text|string_find|0/6/0/0/0|0/6/0/0/0|6/0/0/0/0|0/1/0/5/0|0.748×|1.187|—|
|Text|string_split|6/0/0/0/0|6/0/0/0/0|0/6/0/0/0|0/4/0/2/0|1.497×|—|61424|
|Text|string_replace|2/0/0/4/0|1/0/0/5/0|0/6/0/0/0|0/3/0/3/0|0.998×|—|12288|
|Text|utf8_validate|0/6/0/0/0|0/5/0/1/0|0/0/6/0/0|0/1/0/5/0|0.852×|3.820|—|
|Conversion|integer_parse|3/1/0/2/0|3/1/0/2/0|0/0/6/0/0|0/3/0/3/0|1.130×|0.285|—|
|Conversion|float_parse|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/2/0/4/0|1.136×|—|—|
|Conversion|format_interpolate|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/3/0/3/0|6.102×|—|—|
|Codecs|json_roundtrip|6/0/0/0/0|6/0/0/0/0|6/0/0/0/0|0/0/0/6/0|1.323×|—|—|
|Codecs|csv_roundtrip|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.562×|36.326|5536|
|Codecs|http_parse|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.278×|74.717|364|
|Codecs|buffered_lines|0/6/0/0/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|0.943×|—|16263|
|Scheduling|thread_spawn_join|0/0/0/6/0|0/1/0/5/0|0/6/0/0/0|0/0/0/6/0|0.899×|2.380|1816|
|Scheduling|mutex|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.190×|245.568|80|
|Scheduling|rwlock|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.339×|236.328|96|
|Scheduling|atomic_two_threads|0/6/0/0/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|0.991×|—|1880|
|Scheduling|bounded_channel|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.269×|424.568|2616|
|Scheduling|thread_pool|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/2/0/4/0|0.178×|157.875|22528|
|Scheduling|parallel_sum_1|0/6/0/0/0|0/0/0/6/0|0/6/0/0/0|0/1/0/5/0|0.948×|—|328|
|Scheduling|parallel_sum_2|0/6/0/0/0|0/5/0/1/0|0/6/0/0/0|0/1/0/5/0|0.859×|56.213|488|
|Scheduling|parallel_sum_4|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.774×|72.096|760|
|Scheduling|mutex_two_threads|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.493×|388.850|1960|
|Async|async_spawn_yield|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.024×|156.305|50088|
|Async|cancel_child|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/2/0/4/0|0.129×|304.429|67448|
|Async|future_poll|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/3/0/3/0|0.152×|13.122|672|
|Services|file_roundtrip|0/3/0/3/0|0/5/0/1/0|0/6/0/0/0|0/4/0/2/0|0.567×|80.842|131090|
|Services|directory_roundtrip|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|0.942×|—|527|
|Services|tcp_echo|0/0/0/6/0|0/1/0/5/0|0/6/0/0/0|0/6/0/0/0|0.808×|447.368|3|
|Services|udp_echo|0/2/0/4/0|0/1/0/5/0|0/6/0/0/0|0/6/0/0/0|0.866×|21.736|3|
|Services|sqlite_insert_sum|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/5/0/1/0|0.999×|—|—|
|Services|process_status|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|0.923×|—|35|

### Experiments suggested by each family

These are hypotheses. Retired instructions can isolate changes in work, but cannot assign a wall-time difference to one cause.

- **Scalar.** Separate dependent chains from independent lanes. Hoist checks only with a range proof. Keep strict FP operation order.
- **Dense.** Prove non-aliasing across owned slices. Tile large strides and count vector lanes in the optimized loop.
- **Search.** Test bulk predicates or packed frontiers. Keep first-match order, Unicode boundaries and stable compaction.
- **Graph.** Compare packed adjacency and offsets. Separate data construction, pointer dependencies and locality.
- **Storage.** Measure allocator and page faults separately from touching payload. Try owner reuse where no address escapes.
- **Vectors.** Track required capacities, element moves and snapshots. Fuse only if callbacks and drops retain their order.
- **Tables.** Separate slot state from payload. Compare grouped metadata with the bulk fill and audit collision repair and failed growth.
- **Ordered.** Test packed nodes, ring index increments and hole-based sifts with panic-safe repair. Charge materialization.
- **Ordering.** Keep the explicit heapsort contract. Compare branch, partition and worker-start costs on unseen distributions.
- **Calls.** Use exact receiver provenance before devirtualization. Compare machine-code layout and check for missed scalar replacement.
- **Text.** Separate construction from scanning. Compare longer delimiter runs and dense matches with checked output sizing.
- **Conversion.** Check digit accumulation, rounding fallback and temporary ownership. Specialize only on proven exact ranges.
- **Codecs.** Measure boundary scans and output traffic. Extend borrowed or direct decoding without changing error precedence.
- **Scheduling.** Split creation, blocking, notification and useful work. Compare pooling only where worker identity is unobservable.
- **Async.** Trace wakes, enqueue transitions and captured state. Check nested cancellation and fairness before coalescing.
- **Services.** Separate library, kernel and external work. Test buffered calls only when framing, durability and exit behavior agree.
