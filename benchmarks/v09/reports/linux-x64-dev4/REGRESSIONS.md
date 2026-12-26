# Placement sensitivity and regression ledger

[Main ledger](REPORT.md) · [Relink trials](../../results/linux-x64-dev4/layouts.json.gz) · [Method](../../dev4/README.md) · [Interpretation](../../../../docs/performance/DEV4.md)

Every timing loss is included along with the branch controls. Instruction and branch-miss changes are dev.4 minus dev.3 per invocation in the primary run. The last five columns divide dev.3 time by dev.4 in a separate varied-seed experiment. Below one favors dev.3. Pad sizes are in bytes.

|Profile|Case|N|Primary|Δ instructions|Δ misses|0|64|144|256|512|
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
|portable|heapsort|2048|open|+0.1|-60.2|1.007|0.992|0.977|1.004|0.997|
|portable|hashmap_lookup|2048|open|-0.0|-63.5|1.023|1.050|0.983|1.002|0.981|
|portable|hashmap_remove|1024|loss|+0.5|+54.6|0.996|0.915|1.012|0.983|0.942|
|portable|hashset|2048|win|-6.3|-1622.3|1.496|1.478|0.674|1.483|1.509|
|portable|binary_heap|2048|win|-155083.4|-9796.7|2.342|2.405|2.489|2.243|2.337|
|portable|option_result|16384|open|-0.0|+57.2|0.971|0.995|0.999|0.979|0.979|
|portable|string_replace|1024|loss|-21856.8|-3.9|0.980|0.975|0.944|0.982|0.965|
|portable|string_replace|2048|loss|-41514.6|-3.8|0.969|0.962|0.912|0.959|0.965|
|native|heapsort|2048|open|+0.2|+5.0|0.985|0.991|0.996|1.005|1.023|
|native|hashmap_lookup|1024|loss|+0.7|+31.4|0.969|0.950|1.012|0.955|0.969|
|native|hashmap_lookup|2048|loss|+0.9|+359.2|0.851|0.863|1.145|0.832|0.869|
|native|hashmap_lookup|4096|loss|+0.2|+728.7|0.879|0.883|1.146|0.872|0.878|
|native|hashmap_remove|1024|loss|+1.1|+128.0|0.930|0.934|1.070|0.929|0.922|
|native|hashmap_remove|2048|loss|+3.1|+962.0|0.793|0.780|1.262|0.787|0.792|
|native|hashmap_remove|4096|loss|+9.4|+1605.8|0.834|0.864|1.158|0.871|0.815|
|native|hashset|1024|loss|+1.3|+69.9|0.957|0.983|1.008|0.973|0.970|
|native|hashset|2048|loss|+4.2|+1590.3|0.641|0.662|1.216|0.647|0.668|
|native|hashset|4096|loss|+9.2|+1771.0|0.865|0.898|1.174|0.831|0.865|
|native|binary_heap|2048|win|-155085.8|-9883.5|2.629|2.507|2.413|2.553|2.531|
|native|sort_dedup|1024|loss|+2.1|+920.3|0.680|0.649|1.424|0.675|0.680|
|native|sort_dedup|2048|loss|+0.2|+982.0|0.885|0.916|1.125|0.909|0.876|
|native|option_result|16384|open|+0.0|-19.1|0.990|0.988|1.075|0.988|0.988|
|native|string_build|1024|loss|+1.0|+2.8|0.943|0.989|0.981|0.979|0.976|
|native|string_build|2048|loss|+0.9|+4.2|0.943|0.987|0.990|0.996|1.000|
|native|string_build|4096|loss|+1.0|+2.5|0.967|0.984|0.985|0.988|0.996|

## Memory increases

Rows with higher peak RSS, live heap or cumulative requested bytes under the main decision rules. RSS is in KiB. Other sizes are in bytes.

|Profile|Case|N|Measure|dev.3|dev.4|
|---|---|---:|---|---:|---:|
|native|parallel_sum_2|65536|heap|525264|525280|

The two-worker reduction had the same 525,248–525,280 B range in both builds over [100 more runs each](../../results/linux-x64-dev4/peak-repeat.json.gz). Both medians were 525,280 B. The initial difference did not replicate.
