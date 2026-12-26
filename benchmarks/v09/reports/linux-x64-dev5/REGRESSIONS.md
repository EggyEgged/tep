# Adverse results and competitive gaps

[Full ledger](REPORT.md) · [Relinks](../../results/linux-x64-dev5/layouts.json.gz) · [Profiles and repeated peaks](../../results/linux-x64-dev5/diagnostics.json.gz) · [Discarded experiments](../../../../docs/performance/ALGORITHMS.md) · [Interpretation](../../../../docs/performance/DEV5.md)

## Time versus dev.4

Every separated time loss is included, along with prior regressions and selected library controls. Deltas are dev.5 minus dev.4 for the primary run. The five padded links reuse the same kernel objects and a different sequence of inputs. Ratios below one favor dev.4. Some cases ignore their seed. None of these auxiliary runs changes the primary decisions.

|Profile|Case|N|Primary|Δ µs|Δ instructions|Δ branch misses|0 B|64 B|144 B|256 B|512 B|
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
|portable|heapsort|2048|open|+0.696|+0.2|+60.8|0.991|1.001|1.001|0.989|0.990|
|portable|vec_growth|16384|open|+0.121|+0.0|-0.8|1.008|1.008|0.998|1.017|1.017|
|portable|hashmap_lookup|2048|win|-2.975|-45024.3|+274.6|1.104|1.070|1.237|1.146|1.145|
|portable|hashmap_remove|1024|win|-3.219|-22495.4|-47.0|1.269|1.292|1.151|1.244|1.321|
|portable|hashmap_remove|2048|win|-9.143|-45027.3|-284.8|1.302|1.372|1.077|1.306|1.363|
|portable|hashset|2048|win|-12.885|-40932.1|-743.7|1.451|1.454|1.381|1.515|1.489|
|portable|deque|4096|win|-6.642|-143328.6|-1.3|1.472|1.475|1.484|1.467|1.534|
|portable|binary_heap|2048|win|-2.644|-2.2|-198.5|1.091|1.086|1.002|1.075|1.071|
|portable|sort_dedup|2048|win|-72.494|-360955.9|-6597.9|9.192|9.673|10.570|9.601|9.283|
|portable|option_result|16384|open|+0.326|+0.0|-18.3|0.987|1.003|0.977|1.015|1.005|
|portable|box_drop|1024|loss|+1.378|+0.0|-1.4|0.933|0.959|1.021|0.961|0.949|
|portable|string_build|2048|win|-1.030|-32656.6|+0.3|1.088|1.120|1.197|1.105|1.122|
|portable|string_find|2048|win|-4.701|-92794.8|-2.5|3.038|3.005|3.325|3.202|3.053|
|portable|string_split|2048|win|-4.134|-61379.5|-3.5|1.501|1.500|1.500|1.474|1.492|
|portable|string_replace|1024|win|-3.522|-26511.3|-6.0|1.502|1.415|1.459|1.462|1.456|
|portable|string_replace|2048|win|-7.200|-53127.1|-6.6|1.454|1.435|1.479|1.463|1.420|
|portable|utf8_validate|2048|win|-9.553|-229900.5|-3.9|1.912|1.932|1.980|1.957|1.982|
|portable|format_interpolate|512|win|-17.104|-267187.2|-1.1|3.981|4.074|3.853|3.958|3.960|
|portable|integer_parse|4096|win|-4.189|-129515.7|-35.2|1.242|1.184|1.583|1.245|1.250|
|portable|float_parse|512|win|-0.559|-11263.2|-1.0|1.122|1.146|1.118|1.118|1.111|
|portable|json_roundtrip|256|win|-13.704|-237381.8|-89.3|3.123|3.110|3.192|3.061|3.114|
|portable|csv_roundtrip|256|win|-2.156|-33251.8|-52.0|1.072|1.028|1.049|1.062|1.094|
|native|heapsort|2048|open|+0.986|+9.1|+117.9|0.995|0.995|1.002|1.002|1.015|
|native|vec_growth|16384|open|-0.233|-0.5|+1.9|1.004|0.997|1.019|1.009|1.018|
|native|hashmap_lookup|1024|win|-3.488|-22495.8|-39.9|1.396|1.370|1.346|1.415|1.372|
|native|hashmap_lookup|2048|win|-11.475|-45025.5|-442.6|1.571|1.604|1.329|1.569|1.500|
|native|hashmap_lookup|4096|win|-23.237|-90085.7|-1014.2|1.412|1.401|1.230|1.417|1.429|
|native|hashmap_remove|1024|win|-4.259|-22496.1|-136.3|1.336|1.333|1.151|1.332|1.354|
|native|hashmap_remove|2048|win|-14.841|-45027.2|-905.3|1.483|1.553|0.928|1.523|1.521|
|native|hashmap_remove|4096|win|-23.118|-90087.4|-1373.8|1.362|1.323|0.984|1.350|1.313|
|native|hashset|1024|win|-0.751|-20445.8|+40.5|1.074|1.102|1.171|1.098|1.130|
|native|hashset|2048|open|+2.285|-40926.0|+512.8|0.864|0.946|1.370|0.895|0.919|
|native|hashset|4096|open|+0.930|-81885.9|+871.2|0.983|0.991|1.171|0.984|0.985|
|native|treeset|512|loss|+4.721|+2.6|+21.4|0.887|0.923|1.064|0.886|0.900|
|native|treeset|1024|loss|+8.997|+0.2|+13.8|0.914|0.919|1.021|0.889|0.907|
|native|treeset|2048|loss|+16.767|+0.0|-204.2|0.945|0.945|1.011|0.921|0.951|
|native|deque|4096|win|-7.488|-143328.8|-0.7|1.499|1.523|1.446|1.505|1.537|
|native|binary_heap|2048|open|+0.519|+0.1|+70.8|0.988|1.009|0.950|0.978|1.033|
|native|sort_dedup|1024|win|-21.152|-174230.1|-1451.2|5.831|5.264|4.246|5.942|5.493|
|native|sort_dedup|2048|win|-79.707|-375966.1|-7451.9|11.238|11.675|10.265|11.593|11.762|
|native|option_result|16384|open|-0.169|-0.0|+8.5|0.999|1.041|0.924|1.025|1.006|
|native|string_build|1024|win|-0.972|-16281.3|-4.0|1.271|1.231|1.222|1.163|1.179|
|native|string_build|2048|win|-1.679|-32656.5|-3.8|1.226|1.165|1.206|1.171|1.165|
|native|string_build|4096|win|-3.201|-65416.1|-4.0|1.177|1.179|1.177|1.187|1.139|
|native|string_find|2048|win|-4.767|-92794.7|-2.2|3.107|3.118|3.144|3.054|3.093|
|native|string_split|2048|win|-4.036|-61380.5|-3.7|1.490|1.499|1.476|1.476|1.441|
|native|string_replace|2048|win|-6.676|-53127.1|-7.6|1.409|1.371|1.444|1.422|1.440|
|native|utf8_validate|2048|win|-9.889|-237059.5|-3.3|1.977|1.966|2.045|1.954|1.922|
|native|format_interpolate|512|win|-15.637|-274254.6|-1.3|3.633|3.598|3.874|3.635|3.496|
|native|integer_parse|4096|win|-7.984|-129517.1|-34.8|1.510|1.582|1.368|1.628|1.539|
|native|float_parse|512|win|-0.529|-8704.3|-4.1|1.105|1.107|1.110|1.121|1.057|
|native|json_roundtrip|256|win|-14.627|-239044.7|-98.7|3.298|3.287|3.428|3.440|3.354|
|native|csv_roundtrip|256|win|-2.695|-32987.8|-68.0|1.043|1.069|1.061|1.055|1.040|
|native|parallel_sort_2|2048|loss|+1.728|-5.3|-5.2|0.984|0.951|0.988|0.947|0.951|
|native|parallel_sort_2|4096|loss|+5.834|+60.5|+49.0|0.961|0.967|0.989|0.936|0.981|
|native|parallel_sort_2|8192|loss|+9.224|+85.5|+73.5|0.952|0.957|1.007|0.926|0.990|

## Memory increases versus dev.4

All separated increases are included. Peak RSS uses KiB. Peak live heap and cumulative requests use bytes. The last column shows the minimum and maximum peak in 100 additional invocations per version for each live-heap loss, with dev.4 first.

|Profile|Case|N|Measure|dev.4|dev.5|Δ|Repeat ranges|
|---|---|---:|---|---:|---:|---:|---|

No comparison showed a separated increase in any of the three measures. Variable and overlapping observations remain unresolved.

## Competitive gaps by kernel

Each entry accounts for all six measurements of one kernel. Counts are wins / losses / ties / unresolved / unavailable against the best C or Rust result per metric. The old column uses the published dev.4 decisions. The new columns use the dev.5 run. The ratio is the geometric mean of the fastest control time divided by dev.5 time. The last columns show the largest separated time deficit in µs and live-byte excess in B, independently. A dash means no established loss. The [differences file](../../results/linux-x64-dev5/gaps.csv) resolves every profile, size and rival with counter differences where available.

|Family|Kernel|Old time|Time|Heap|RSS|Speed ratio|Worst µs|Worst B|
|---|---|---|---|---|---|---:|---:|---:|
|Scalar|integer_mix|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.999×|—|—|
|Scalar|float_recurrence|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.996×|—|—|
|Scalar|midpoint_integral|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.861×|6.018|—|
|Scalar|polynomial|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.997×|—|—|
|Scalar|mandelbrot|0/3/0/3/0|0/2/0/4/0|0/0/6/0/0|0/0/0/6/0|0.983×|1.086|—|
|Scalar|harmonic_oscillator|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.999×|—|—|
|Dense|vector_add|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/0/0/6/0|1.074×|—|—|
|Dense|dot_product|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/0/0/6/0|1.082×|—|—|
|Dense|integer_reduction|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/0/0/6/0|1.433×|—|—|
|Dense|matrix_multiply|0/0/0/6/0|1/0/0/5/0|0/0/6/0/0|0/0/0/6/0|0.996×|—|—|
|Dense|matrix_transposed|0/4/0/2/0|0/5/0/1/0|0/0/6/0/0|0/0/0/6/0|0.915×|5.665|—|
|Dense|simd_u32x4|0/3/0/3/0|0/3/0/3/0|0/0/6/0/0|0/0/0/6/0|0.660×|22.479|—|
|Search|binary_search|0/5/0/1/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.951×|0.149|—|
|Search|linear_search|0/4/0/2/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.661×|33.253|—|
|Search|linear_search_miss|0/5/0/1/0|0/4/0/2/0|0/0/6/0/0|0/0/0/6/0|0.646×|42.317|—|
|Search|substring_scan|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.336×|32.852|—|
|Search|levenshtein|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.638×|25.066|—|
|Search|stable_filter|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.708×|14.310|—|
|Graph|breadth_first|0/6/0/0/0|0/5/0/1/0|0/0/6/0/0|0/0/0/6/0|0.851×|13.141|—|
|Graph|shortest_path_dag|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.690×|13.677|—|
|Graph|tree_depth_first|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.387×|39.173|—|
|Graph|pointer_chase|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/0/0/6/0|0.993×|—|—|
|Graph|random_read|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.540×|91.088|—|
|Graph|sequential_read|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.345×|124.603|—|
|Storage|allocate_32b|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.856×|3.687|—|
|Storage|allocate_256kib|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.824×|7.094|—|
|Storage|byte_reallocation|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.536×|30.929|—|
|Storage|arena_slots|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.120×|58.147|32|
|Storage|memory_copy|2/0/0/4/0|1/0/0/5/0|0/6/0/0/0|0/0/0/6/0|1.014×|—|64|
|Storage|memory_fill|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|1.001×|—|32|
|Storage|stack_histogram|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.611×|14.536|—|
|Storage|heap_churn|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.787×|10.950|32768|
|Storage|box_drop|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/3/0/3/0|0.694×|24.056|—|
|Vectors|vec_growth|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.793×|9.267|—|
|Vectors|vec_borrowed|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.800×|8.465|—|
|Vectors|vec_owned|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/4/0/2/0|0.801×|7.534|—|
|Vectors|iterator_fused|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.892×|4.573|—|
|Vectors|iterator_stored|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/3/0/3/0|0.590×|23.974|—|
|Tables|hashmap_lookup|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/3/0/3/0|0.595×|26.130|122864|
|Tables|hashmap_remove|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/5/0/1/0|0.406×|55.413|122864|
|Tables|hashset|0/6/0/0/0|1/4/0/1/0|0/6/0/0/0|0/3/0/3/0|0.821×|28.754|122864|
|Ordered|treemap|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/3/0/3/0|0.724×|43.128|65536|
|Ordered|treeset|0/3/0/3/0|1/3/0/2/0|0/6/0/0/0|0/1/0/5/0|0.916×|15.022|49152|
|Ordered|deque|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/2/0/4/0|0.321×|20.915|65536|
|Ordered|binary_heap|2/2/0/2/0|2/2/0/2/0|0/0/6/0/0|0/2/0/4/0|1.000×|21.153|—|
|Ordering|heapsort|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/0/0/6/0|0.522×|126.772|—|
|Ordering|sort_dedup|0/6/0/0/0|6/0/0/0/0|0/0/6/0/0|0/2/0/4/0|2.337×|—|—|
|Ordering|parallel_sort_2|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.323×|199.571|896|
|Calls|direct_call|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.664×|70.598|—|
|Calls|indirect_call|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/3/0/3/0|0.744×|70.038|—|
|Calls|generic_trait|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/2/0/4/0|0.997×|—|—|
|Calls|dynamic_trait|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/2/0/4/0|0.997×|—|—|
|Calls|closure|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/5/0/1/0|1.001×|—|—|
|Calls|enum_match|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.758×|16.745|—|
|Calls|option_result|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/1/0/5/0|0.793×|9.657|—|
|Text|string_build|0/6/0/0/0|0/6/0/0/0|6/0/0/0/0|0/2/0/4/0|0.503×|8.724|—|
|Text|string_find|0/6/0/0/0|0/6/0/0/0|6/0/0/0/0|0/2/0/4/0|0.740×|1.354|—|
|Text|string_split|2/0/0/4/0|6/0/0/0/0|0/6/0/0/0|0/5/0/1/0|1.496×|—|61424|
|Text|string_replace|0/6/0/0/0|2/0/0/4/0|0/6/0/0/0|0/1/0/5/0|1.006×|—|12288|
|Text|utf8_validate|0/6/0/0/0|0/6/0/0/0|0/0/6/0/0|0/2/0/4/0|0.847×|3.809|—|
|Conversion|integer_parse|0/6/0/0/0|3/1/0/2/0|0/0/6/0/0|0/3/0/3/0|1.124×|0.296|—|
|Conversion|float_parse|3/0/0/3/0|6/0/0/0/0|0/0/6/0/0|0/3/0/3/0|1.132×|—|—|
|Conversion|format_interpolate|6/0/0/0/0|6/0/0/0/0|0/0/6/0/0|0/3/0/3/0|6.126×|—|—|
|Codecs|json_roundtrip|0/6/0/0/0|6/0/0/0/0|6/0/0/0/0|0/1/0/5/0|1.317×|—|—|
|Codecs|csv_roundtrip|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/2/0/4/0|0.559×|35.847|5536|
|Codecs|http_parse|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.290×|73.523|364|
|Codecs|buffered_lines|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.387×|189.848|16279|
|Scheduling|thread_spawn_join|0/3/0/3/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|0.914×|—|1824|
|Scheduling|mutex|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.193×|243.541|80|
|Scheduling|rwlock|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.325×|395.051|96|
|Scheduling|atomic_two_threads|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.487×|457.031|1880|
|Scheduling|bounded_channel|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.229×|413.230|2648|
|Scheduling|thread_pool|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/1/0/5/0|0.137×|215.141|43008|
|Scheduling|parallel_sum_1|0/5/0/1/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.611×|225.091|576|
|Scheduling|parallel_sum_2|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.685×|121.950|984|
|Scheduling|parallel_sum_4|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.646×|119.439|1736|
|Scheduling|mutex_two_threads|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.471×|423.012|1960|
|Async|async_spawn_yield|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/2/0/4/0|0.017×|203.532|87072|
|Async|cancel_child|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/4/0/2/0|0.094×|447.694|214904|
|Async|future_poll|0/6/0/0/0|0/6/0/0/0|0/6/0/0/0|0/0/0/6/0|0.090×|34.739|776|
|Services|file_roundtrip|0/5/0/1/0|0/3/0/3/0|0/6/0/0/0|0/4/0/2/0|0.577×|82.310|131090|
|Services|directory_roundtrip|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/0/0/6/0|0.946×|—|527|
|Services|tcp_echo|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/6/0/0/0|0.939×|—|10|
|Services|udp_echo|0/2/0/4/0|0/2/0/4/0|0/6/0/0/0|0/6/0/0/0|0.770×|20.568|12|
|Services|sqlite_insert_sum|0/0/0/6/0|0/0/0/6/0|0/0/6/0/0|0/2/0/4/0|0.934×|—|—|
|Services|process_status|0/0/0/6/0|0/0/0/6/0|0/6/0/0/0|0/1/0/5/0|0.969×|—|35|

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
