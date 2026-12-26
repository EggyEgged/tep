# Application, memory and robustness studies

[Primary results](REPORT.md) · [Regressions](REGRESSIONS.md) · [Dashboard](index.html) · [Application and cache CSV](../../results/linux-x64-dev5/supplement.csv) · [Replay and sorting CSV](../../results/linux-x64-dev5/replication.csv)

The studies below do not add to the 516 primary rows. Ratios above one favor dev.5.

## Applications and startup

[Raw CLI observations](../../results/linux-x64-dev5/apps.json.gz). Process medians in ms with two warmups, 20 rounds and 20 separate RSS runs. N counts CSV rows, JSON records, word-corpus lines or expressions. The startup rows execute one process. Every run checks stdout and status.

|Build|Case|N|dev.4|dev.5|GCC|Clang|Rust|Ratio to dev.4|Time vs best|RSS vs best|
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
|portable|csvstats|2048|0.989|0.596|0.891|0.874|0.694|1.658×|win|open|
|portable|csvstats|8192|2.583|1.029|1.941|1.735|1.246|2.511×|win|open|
|portable|csvstats|32768|9.065|2.865|5.895|5.255|3.538|3.164×|win|loss|
|portable|csvstats|131072|34.570|10.065|21.327|18.678|12.084|3.435×|win|open|
|portable|jsonfmt|256|0.677|0.507|0.520|0.520|0.759|1.335×|open|win|
|portable|jsonfmt|1024|1.334|0.817|0.748|0.742|1.460|1.633×|open|win|
|portable|jsonfmt|4096|4.057|1.947|1.595|1.539|4.280|2.084×|loss|win|
|portable|jsonfmt|6144|5.769|2.558|2.095|2.055|6.260|2.255×|loss|win|
|portable|wordfreq|2048|1.535|0.862|1.235|1.238|0.913|1.782×|open|win|
|portable|wordfreq|8192|4.515|1.764|3.125|3.088|1.840|2.560×|open|win|
|portable|wordfreq|32768|16.272|5.439|10.336|10.385|5.451|2.992×|open|win|
|portable|wordfreq|131072|62.822|19.856|38.187|38.201|19.064|3.164×|open|win|
|portable|calc|256|0.849|0.794|0.781|0.771|0.878|1.069×|open|open|
|portable|calc|1024|1.448|1.278|1.157|1.152|1.278|1.133×|loss|open|
|portable|calc|4096|4.852|4.204|3.718|3.736|3.834|1.154×|loss|open|
|portable|calc|16384|22.644|18.258|14.034|13.978|15.474|1.240×|loss|open|
|native|csvstats|2048|0.998|0.632|0.953|0.912|0.741|1.580×|win|open|
|native|csvstats|8192|2.668|1.089|1.935|1.790|1.313|2.450×|win|open|
|native|csvstats|32768|9.421|2.940|5.941|5.255|3.646|3.205×|win|loss|
|native|csvstats|131072|35.364|10.160|21.946|19.225|13.040|3.481×|win|loss|
|native|jsonfmt|256|0.702|0.530|0.562|0.548|0.777|1.324×|open|win|
|native|jsonfmt|1024|1.405|0.805|0.756|0.773|1.508|1.747×|open|win|
|native|jsonfmt|4096|4.109|1.946|1.594|1.621|4.451|2.111×|loss|win|
|native|jsonfmt|6144|5.895|2.697|2.167|2.189|6.473|2.186×|loss|win|
|native|wordfreq|2048|1.578|0.877|1.299|1.300|0.931|1.798×|open|win|
|native|wordfreq|8192|4.658|1.850|3.139|3.150|1.836|2.518×|open|win|
|native|wordfreq|32768|16.614|5.562|10.394|10.428|5.450|2.987×|open|win|
|native|wordfreq|131072|63.964|20.308|39.031|39.239|19.725|3.150×|loss|win|
|native|calc|256|0.885|0.807|0.799|0.817|0.900|1.096×|open|open|
|native|calc|1024|1.461|1.297|1.242|1.201|1.311|1.126×|loss|open|
|native|calc|4096|4.846|4.207|3.724|3.742|3.855|1.152×|loss|open|
|native|calc|16384|22.570|18.166|14.012|13.888|15.825|1.242×|loss|open|
|portable|startup_empty|1|0.379|0.373|0.316|0.327|0.473|1.015×|loss|loss|
|portable|startup_args|1|0.434|0.421|0.362|0.351|0.496|1.031×|loss|loss|
|portable|freestanding_trace|1|0.159|0.166|0.170|0.162|0.158|0.955×|open|open|

### Direct allocations on the large application fixtures

[Diagnostics](../../results/linux-x64-dev5/app-profile.json.gz) use the native IR and matching hosted object with separate, untimed allocation wrappers. Each invocation checks the output digest. The static probe table has 2²¹ slots to accommodate the old CSV table. The probe is excluded from all RSS figures. Only the tep versions are instrumented here. Library internals and external controls would require additional instrumentation.

|App|N|Version|Requests|Cumulative B|Peak B|Live at return B|External copy B|Unknown frees|
|---|---:|---|---:|---:|---:|---:|---:|---:|
|csvstats|131072|dev.4|655,407|27,607,645|19,357,964|0|5,987,549|0|
|csvstats|131072|dev.5|29|8,381,148|4,194,675|0|3,518,446|0|
|jsonfmt|6144|dev.4|12,342|19,413,202|10,161,425|0|2,196,241|0|
|jsonfmt|6144|dev.5|35|3,924,233|1,966,267|0|1,025,104|0|
|wordfreq|131072|dev.4|1,181,873|47,579,444|8,465,129|0|8,117,286|0|
|wordfreq|131072|dev.5|553|16,887,236|8,465,064|0|4,404,947|0|
|calc|16384|dev.4|98,307|1,032,199|32|0|0|0|
|calc|16384|dev.5|98,307|1,032,199|32|0|0|0|

Portable profiles use 60 additional invocations per application and version. The two busiest symbols include any inlined work.

- dev.4 csvstats recorded 1911 samples, led by `[shared libraries or unsymbolized]` (903), `main` (470).
- dev.5 csvstats recorded 458 samples, led by `main` (206), `tep_rt_parse_f64` (120).
- dev.4 jsonfmt recorded 186 samples, led by `tep.__lib1_Reader.value` (91), `tep.__lib1_Value.emit` (40).
- dev.5 jsonfmt recorded 2 samples, led by `tep.__lib1_Reader.value` (1), `[shared libraries or unsymbolized]` (1).
- dev.4 wordfreq recorded 3638 samples, led by `main` (1557), `[shared libraries or unsymbolized]` (1290).
- dev.5 wordfreq recorded 1043 samples, led by `main` (1030), `[shared libraries or unsymbolized]` (11).
- dev.4 calc recorded 862 samples, led by `[shared libraries or unsymbolized]` (716), `tep.__m0_Parser.factor` (38).
- dev.5 calc recorded 683 samples, led by `[shared libraries or unsymbolized]` (514), `tep.__m0_Parser.factor` (49).

## Repeated response cache

[Raw results](../../results/linux-x64-dev5/cache.json.gz). Medians in ms. Each call initializes 1,024 slots, publishes every replacement, reads survivors and drops all owned buffers. The skewed variant routes seven of eight updates to 64 hot slots. Timed batches and memory snapshots are independent.

|Build|Case|N|dev.4|dev.5|GCC|Clang|Rust|Ratio to dev.4|Time vs best|RSS vs best|
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
|portable|cache_uniform|2048|7.255|7.540|7.251|7.294|7.231|0.962×|open|loss|
|portable|cache_uniform|4096|10.769|11.003|10.915|10.927|11.112|0.979×|open|open|
|portable|cache_uniform|8192|19.558|19.367|18.959|19.047|18.971|1.010×|open|loss|
|portable|cache_hotset|2048|2.989|2.971|3.070|3.044|3.006|1.006×|open|open|
|portable|cache_hotset|4096|6.313|6.251|6.275|6.404|6.230|1.010×|open|loss|
|portable|cache_hotset|8192|10.418|10.314|11.673|11.880|10.346|1.010×|open|open|
|native|cache_uniform|2048|7.521|7.359|7.393|7.238|7.369|1.022×|open|loss|
|native|cache_uniform|4096|10.702|10.939|10.630|10.557|10.828|0.978×|open|open|
|native|cache_uniform|8192|19.105|18.751|18.449|18.938|18.895|1.019×|open|loss|
|native|cache_hotset|2048|3.003|3.010|3.048|3.078|3.059|0.998×|open|open|
|native|cache_hotset|4096|6.282|6.230|6.288|6.299|6.327|1.008×|open|open|
|native|cache_hotset|8192|10.306|10.378|11.758|11.797|10.151|0.993×|open|open|

|Portable at 8,192 updates|Version|Peak B, first lifetime|Arena B, first|Arena B, 32nd|In use B, first|In use B, 32nd|Live B, 32nd|
|---|---|---:|---:|---:|---:|---:|---:|
|cache_uniform|dev.4|34,882,891|36,896,768|36,896,768|70,544|75,504|0|
|cache_uniform|dev.5|34,882,891|36,896,768|36,896,768|70,544|75,504|0|
|cache_uniform|GCC|34,874,699|36,888,576|36,888,576|70,544|74,512|0|
|cache_uniform|Clang|34,874,699|36,888,576|36,888,576|70,544|74,512|0|
|cache_uniform|Rust|34,882,891|36,896,768|36,896,768|70,544|75,504|0|
|cache_hotset|dev.4|22,416,754|16,838,656|22,487,040|45,632|56,144|0|
|cache_hotset|dev.5|22,416,754|16,838,656|22,487,040|45,632|56,144|0|
|cache_hotset|GCC|22,408,562|16,830,464|18,001,920|45,632|54,192|0|
|cache_hotset|Clang|22,408,562|16,830,464|18,001,920|45,632|54,192|0|
|cache_hotset|Rust|22,416,754|16,838,656|22,487,040|45,632|56,144|0|

## Adaptive sort by distribution

[Raw results](../../results/linux-x64-dev5/collections.json.gz). Portable medians in µs. This independent study uses 20 seeds per shape. Both C programs inline the same adaptive implementation. Rust uses its standard unstable sort. Include generation, allocation, ordering, consumption and cleanup. No independent RSS pass was taken here.

|Build|Case|N|dev.4|dev.5|GCC|Clang|Rust|Ratio to dev.4|Time vs best|RSS vs best|
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---|
|portable|random|1024|14.435|9.583|9.574|8.979|7.688|1.506×|loss|n/a|
|portable|random|4096|204.044|60.254|65.487|64.254|37.211|3.386×|loss|n/a|
|portable|random|16384|986.640|316.767|322.896|328.096|191.096|3.115×|loss|n/a|
|portable|sorted|1024|6.569|2.045|0.887|1.071|1.850|3.212×|loss|n/a|
|portable|sorted|4096|30.769|8.203|3.462|4.194|7.325|3.751×|loss|n/a|
|portable|sorted|16384|140.429|34.303|16.435|17.816|29.206|4.094×|loss|n/a|
|portable|descending|1024|7.136|2.225|0.930|1.252|1.955|3.207×|loss|n/a|
|portable|descending|4096|32.578|8.861|3.644|4.952|7.741|3.677×|loss|n/a|
|portable|descending|16384|149.317|36.290|19.597|20.700|31.836|4.115×|loss|n/a|
|portable|nearly|1024|16.295|3.723|3.481|3.577|7.467|4.377×|loss|n/a|
|portable|nearly|4096|192.826|35.966|36.425|36.628|34.589|5.361×|open|n/a|
|portable|nearly|16384|853.615|158.068|161.567|162.344|174.581|5.400×|open|n/a|
|portable|duplicates|1024|10.813|2.923|2.816|2.944|6.284|3.700×|open|n/a|
|portable|duplicates|4096|125.628|11.587|11.164|11.666|20.794|10.842×|open|n/a|
|portable|duplicates|16384|572.346|47.172|47.246|47.192|82.576|12.133×|open|n/a|
|portable|skew|1024|9.355|3.793|3.627|3.763|2.998|2.466×|loss|n/a|
|portable|skew|4096|46.532|15.457|14.743|15.157|12.084|3.010×|loss|n/a|
|portable|skew|16384|255.353|65.001|64.746|65.297|50.639|3.928×|loss|n/a|
|portable|organ|1024|21.681|3.484|2.729|2.706|8.315|6.223×|loss|n/a|
|portable|organ|4096|183.170|31.432|27.580|28.349|39.669|5.828×|loss|n/a|
|portable|organ|16384|1,042.190|159.928|155.290|150.682|195.175|6.517×|open|n/a|
|portable|rotated|1024|14.668|3.448|3.690|3.147|8.063|4.254×|loss|n/a|
|portable|rotated|4096|78.038|13.641|14.695|12.404|36.984|5.721×|loss|n/a|
|portable|rotated|16384|513.059|56.071|63.226|50.385|166.229|9.150×|loss|n/a|

## Held-out replay without performance counters

[Raw replay](../../results/linux-x64-dev5/replay.json.gz). Twenty rounds, relinked timer, same kernel objects and repetition counts, unseen input seeds. Each triplet shows wins / losses / unresolved. A repeated win requires separated intervals in both experiments. The columns do not isolate the effects of seed, layout, clock policy or shorter sampling individually.

|Against|Primary|Replay|Repeated wins|Primary wins reversed|Replay geometric mean|
|---|---|---|---:|---:|---:|
|dev.4|92 / 7 / 417|85 / 4 / 427|81|1|1.1118×|
|dev.3|129 / 4 / 383|125 / 2 / 389|119|0|1.2365×|
|dev.2|269 / 9 / 238|251 / 1 / 264|234|0|1.3875×|
|dev.1|270 / 9 / 237|249 / 1 / 266|232|0|1.3868×|
|0.8|328 / 4 / 184|323 / 0 / 193|318|0|1.9307×|
|GCC|115 / 279 / 122|105 / 260 / 151|104|0|0.7908×|
|Clang|83 / 263 / 170|75 / 248 / 193|74|0|0.7885×|
|Rust|120 / 223 / 173|119 / 199 / 198|110|0|0.8759×|
|Best control|59 / 330 / 127|56 / 315 / 145|52|0|0.6499×|

## Placement controls

[Matched links](../../results/linux-x64-dev5/matched.json.gz) place the measured function sections in identical order and at matching addresses. The selected pre-relocation bytes, sizes and normalized names are compared independently. Each cell divides dev.4 time by dev.5 time over 30 fresh processes with 16 calls per batch, input seed 913. The [ordinary relinks](REGRESSIONS.md) vary inputs and shift the linked text without regrouping individual sections.

- portable-library matched 22 selected object sections before relocation.
- native-library matched 22 selected object sections before relocation.
- native-systems matched 22 selected object sections before relocation.

|Build|Case|N|0|16|32|48|
|---|---|---:|---:|---:|---:|---:|
|portable|box_drop|1024|0.997×|1.011×|0.986×|0.999×|
|portable|box_drop|2048|0.998×|0.997×|0.994×|0.989×|
|portable|box_drop|4096|0.971×|0.998×|1.023×|0.992×|
|native|treeset|512|0.998×|0.991×|0.992×|1.004×|
|native|treeset|1024|0.993×|1.007×|1.018×|0.999×|
|native|treeset|2048|1.007×|0.988×|0.999×|1.018×|
|native|parallel_sort_2|2048|0.987×|1.022×|1.004×|1.027×|
|native|parallel_sort_2|4096|0.998×|0.994×|1.011×|1.005×|
|native|parallel_sort_2|8192|0.998×|0.988×|0.991×|0.989×|

## Core and allocator sensitivity

[Raw samples](../../results/linux-x64-dev5/sensitivity.json.gz) use varied inputs, portable links, 2N and 24 rounds. Ratios divide dev.4 time by dev.5 time. TCMalloc is preloaded for every implementation on CPU 4. CPU 10 is a different core type on the same machine.

|Case|CPU 4|CPU 10|CPU 4 with TCMalloc|
|---|---:|---:|---:|
|heap_churn|0.987×|0.993×|0.975×|
|hashmap_lookup|1.099×|1.085×|1.081×|
|hashmap_remove|1.266×|1.045×|1.319×|
|hashset|1.452×|1.007×|1.452×|
|deque|1.483×|1.348×|1.570×|
|binary_heap|1.085×|0.997×|1.051×|
|sort_dedup|8.933×|7.838×|8.522×|
|string_build|1.160×|1.304×|1.174×|
|string_find|3.447×|4.397×|2.897×|
|string_split|1.498×|1.521×|1.400×|
|string_replace|1.441×|1.321×|1.410×|
|utf8_validate|1.887×|1.922×|1.948×|
|format_interpolate|4.086×|3.374×|4.100×|
|integer_parse|1.253×|1.543×|1.253×|
|float_parse|1.108×|1.006×|1.102×|
|json_roundtrip|3.104×|3.190×|3.101×|
|csv_roundtrip|1.052×|1.064×|1.082×|
|async_spawn_yield|1.006×|1.003×|1.010×|
|cancel_child|0.999×|0.994×|1.025×|
|future_poll|1.005×|1.031×|0.996×|

## Compiler and editor cost

[Phase runs](../../results/linux-x64-dev5/latency.json.gz) show ms with 99% median intervals. The positional archive labels dev2 and dev3 mean dev.4 and dev.5 here.

|Work|dev.4|dev.5|
|---|---:|---:|
|check|7.1715 [7.0567, 7.2804]|7.0725 [6.9748, 7.1765]|
|ownership|0.6050 [0.5958, 0.6120]|0.6243 [0.6200, 0.6323]|
|diagnostic|2.0675 [1.9641, 2.0966]|1.9519 [1.9101, 2.0775]|
|expression|0.9094 [0.8851, 0.9373]|0.9377 [0.9030, 0.9643]|
|fresh|36.2307 [35.7751, 37.0004]|36.6317 [35.8521, 37.6023]|
|unchanged|2.7149 [2.6720, 2.8066]|2.7784 [2.7211, 2.8470]|
|initial|36.9039 [36.5232, 37.8486]|37.4652 [36.7190, 38.7797]|
|private|37.3798 [36.6918, 38.3503]|37.9006 [36.7137, 38.6951]|
|direct|36.2596 [35.9265, 36.8821]|36.9353 [35.9166, 37.7000]|

[Independent ownership check](../../results/linux-x64-dev5/ownership.json.gz) uses two warmups and 40 fresh processes per probe and size, with 99% intervals in µs.

|Core|Records|dev.4|dev.5|
|---|---:|---:|---:|
|4|256|141.15 [139.67, 143.02]|146.21 [144.99, 147.59]|
|4|512|290.94 [286.18, 295.16]|297.00 [293.80, 302.23]|
|4|1024|590.82 [580.29, 599.54]|611.76 [599.47, 622.71]|
|10|256|289.56 [287.49, 292.71]|291.50 [288.21, 297.04]|
|10|512|594.71 [586.71, 606.71]|597.86 [589.03, 615.61]|
|10|1024|1247.64 [1238.92, 1263.25]|1245.91 [1234.89, 1274.38]|
