# Initial reserve experiment · tep 0.9.0-dev.3

**Superseded candidate.** These results preserve the initial reserve lowering. [Open the final results](REPORT.md) for the revised candidate.

[Initial dashboard](first.html) · [Raw trials](../../results/linux-x64-dev3/first.json.gz) · [Reproduction](../../dev3/README.md) · [Generated code](../../../../docs/performance/CODEGEN.md)

516 workload, size and profile combinations. Each median uses 60 fresh processes. Each process makes two warmup calls before the timed batch. Ratios divide the rival median by dev.3. A value above one favors dev.3. Where available, intervals cover all seven population medians within a row at ≥95% under stable independent sampling. Results across the suite have no joint guarantee. Small differences require separate confirmation across code placements.

## Decisions

C uses the faster observed C compiler. The fastest-rival comparison uses all three controls. A loss names the language of the lowest observed competitor median. Another competitor may be statistically indistinguishable. Previous tep versions have separate comparisons.

|Profile|Rival|dev.3 wins|C leads|Rust leads|Earlier tep leads|Inconclusive|Unavailable|
|---|---|---:|---:|---:|---:|---:|---:|
|portable|GCC|44|168|0|0|46|0|
|portable|Clang|28|154|0|0|76|0|
|portable|C|25|177|0|0|56|0|
|portable|Rust|41|0|151|0|66|0|
|portable|Fastest C or Rust|14|139|54|0|51|0|
|portable|0.8|150|0|0|7|101|0|
|portable|dev.1|95|0|0|18|145|0|
|portable|dev.2|96|0|0|19|143|0|
|native|GCC|43|167|0|0|48|0|
|native|Clang|29|156|0|0|73|0|
|native|C|26|180|0|0|52|0|
|native|Rust|42|0|143|0|73|0|
|native|Fastest C or Rust|15|135|59|0|49|0|
|native|0.8|147|0|0|3|108|0|
|native|dev.1|102|0|0|24|132|0|
|native|dev.2|104|0|0|26|128|0|
|Both|GCC|87|335|0|0|94|0|
|Both|Clang|57|310|0|0|149|0|
|Both|C|51|357|0|0|108|0|
|Both|Rust|83|0|294|0|139|0|
|Both|Fastest C or Rust|29|274|113|0|100|0|
|Both|0.8|297|0|0|10|209|0|
|Both|dev.1|197|0|0|42|277|0|
|Both|dev.2|200|0|0|45|271|0|

## Wins by implementation class

These columns count separate wins against each language. Only means the other comparison did not establish a win. A row beating one language can lose to the other.

|Profile|Class|Both|C only|Rust only|Neither|
|---|---|---:|---:|---:|---:|
|portable|A|5|11|21|122|
|portable|B|9|0|6|78|
|portable|C|0|0|0|6|
|portable|All|14|11|27|206|
|native|A|5|11|20|123|
|native|B|10|0|7|76|
|native|C|0|0|0|6|
|native|All|15|11|27|205|

## Resource scope

Hardware counters were available for 216,720 of 216,720 processes. Counters cover user mode on the calling thread. Allocator wrappers cover direct requests only. Peak RSS includes the process. Stripped sizes and setup builds each describe a whole group. Builds are single observations.

First CPU frequency sampled after each row ranged from 0.40 to 3.80 GHz with median 3.06 GHz.

Package temperature sampled after each row ranged from 47.00 to 63.00 °C with median 54.00 °C.

One-minute system load sampled after each row ranged from 1.82 to 4.60 with median 2.39.

### Linked bytes and setup time

Each cell pairs stripped executable bytes and build milliseconds. Controls and candidate were built in separate stages. Use repeated compiler tests for latency claims.

|Profile|Group|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|
|---|---|---:|---:|---:|---:|---:|---:|---:|
|portable|compute|51,520 / 1795.3|47,432 / 1917.0|47,432 / 2108.2|47,432 / 1870.2|39,184 / 294.8|26,896 / 335.1|349,296 / 561.9|
|portable|library|96,600 / 2429.6|92,512 / 3326.5|92,512 / 2650.8|92,512 / 2921.3|27,072 / 208.1|27,072 / 421.3|402,560 / 946.5|
|portable|systems|150,816 / 5208.3|150,824 / 7133.8|150,824 / 6227.8|150,824 / 5684.4|35,624 / 191.7|35,544 / 405.5|488,552 / 1574.6|
|native|compute|55,616 / 1928.6|51,528 / 2152.9|51,528 / 1961.5|51,528 / 1913.1|59,664 / 429.0|35,088 / 540.9|361,584 / 571.5|
|native|library|96,584 / 2549.9|92,496 / 2614.9|96,592 / 2578.6|96,592 / 2504.4|35,264 / 244.9|31,168 / 443.2|410,752 / 983.1|
|native|systems|150,816 / 5315.0|150,824 / 7104.9|150,824 / 5834.1|150,824 / 6209.4|39,720 / 181.1|35,544 / 393.4|492,648 / 1631.1|

## Regression ledger

Time flags require an interval below one. Resource flags mark an increase in direct allocation count or over 5% growth in requested bytes or stripped size. A single binary change can flag several rows. Deltas subtract dev.2 from dev.3 per-call counter medians. Review placement and sampling before attribution.

|Profile|Workload|N|dev.2 / dev.3|0.8 / dev.3|Δ cycles|Δ instructions|Δ branch misses|Δ cache misses|Flags|
|---|---|---:|---|---|---:|---:|---:|---:|---|
|portable|allocate_256kib|512|0.948× [0.893, 0.993] dev2|1.166× [1.093, 1.220] tep|+1,302.2|-5,120.0|-0.1|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|iterator_stored|8192|0.947× [0.922, 0.986] dev2|0.946× [0.921, 0.960] tep08|+2,948.4|-0.7|+0.0|+0.0|time vs dev.2, time vs 0.8|
|portable|iterator_stored|16384|0.954× [0.943, 0.969] dev2|0.953× [0.943, 0.967] tep08|+5,094.7|-0.4|-0.1|-0.1|time vs dev.2, time vs 0.8|
|portable|iterator_stored|32768|0.942× [0.923, 0.961] dev2|0.946× [0.924, 0.961] tep08|+12,095.8|+1.6|+0.1|+0.0|time vs dev.2, time vs 0.8|
|portable|option_result|8192|0.949× [0.933, 0.967] dev2|0.937× [0.918, 0.964] tep08|+2,139.4|-0.9|+41.8|-0.1|time vs dev.2, time vs 0.8|
|portable|option_result|16384|0.948× [0.930, 0.963] dev2|0.938× [0.912, 0.967] tep08|+4,276.7|-1.0|+73.6|-0.4|time vs dev.2, time vs 0.8|
|portable|option_result|32768|0.958× [0.941, 0.977] dev2|0.951× [0.927, 0.988] tep08|+7,214.8|+0.4|+123.0|-0.4|time vs dev.2, time vs 0.8|
|portable|string_build|1024|0.977× [0.965, 0.995] dev2|1.308× [1.295, 1.335] tep|+411.7|+2,115.1|+0.0|+0.0|time vs dev.2|
|portable|string_build|2048|0.978× [0.953, 0.999] dev2|1.321× [1.294, 1.335] tep|+1,078.3|+4,169.1|+0.0|+0.0|time vs dev.2|
|portable|string_build|4096|0.981× [0.957, 0.997] dev2|1.334× [1.309, 1.347] tep|+1,668.0|+8,271.0|+0.0|+0.1|time vs dev.2|
|portable|string_find|1024|0.963× [0.951, 0.972] dev2|3.953× [3.889, 4.091] tep|+541.2|+2,109.0|+0.1|+0.0|time vs dev.2|
|portable|string_find|2048|0.964× [0.947, 0.983] dev2|4.027× [3.968, 4.106] tep|+1,073.1|+4,163.0|+0.1|+0.0|time vs dev.2|
|portable|string_find|4096|0.962× [0.947, 0.973] dev2|4.101× [4.024, 4.198] tep|+2,049.2|+8,265.3|+0.2|+0.0|time vs dev.2|
|portable|utf8_validate|1024|0.783× [0.759, 0.802] dev2|2.313× [2.265, 2.357] tep|+12,183.3|+17,412.5|-1.6|+0.0|time vs dev.2|
|portable|utf8_validate|2048|0.771× [0.750, 0.789] dev2|2.334× [2.271, 2.390] tep|+25,686.1|+34,822.2|-1.0|+0.0|time vs dev.2|
|portable|utf8_validate|4096|0.763× [0.738, 0.781] dev2|2.332× [2.256, 2.406] tep|+53,134.5|+69,638.7|-1.2|+0.1|time vs dev.2|
|portable|format_interpolate|256|0.962× [0.940, 0.983] dev2|1.001× [0.976, 1.029] inconclusive|+1,966.5|+255.1|+0.1|+0.0|time vs dev.2|
|portable|format_interpolate|512|0.963× [0.927, 0.987] dev2|1.004× [0.974, 1.024] inconclusive|+3,715.2|+511.0|+0.4|+0.1|time vs dev.2|
|portable|format_interpolate|1024|0.976× [0.951, 0.990] dev2|0.971× [0.946, 1.005] inconclusive|+6,454.7|+1,024.7|+0.9|+0.2|time vs dev.2|
|native|mandelbrot|64|0.992× [0.986, 0.999] dev2|0.993× [0.988, 1.001] inconclusive|+3,703.5|+1.8|+67.1|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_256kib|512|0.936× [0.902, 0.968] dev2|1.250× [1.200, 1.298] tep|+2,318.7|-5,119.0|-0.5|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_256kib|1024|0.921× [0.890, 0.947] dev2|1.233× [1.201, 1.267] tep|+5,494.2|-10,239.0|-0.6|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_256kib|2048|0.925× [0.889, 0.955] dev2|1.249× [1.197, 1.282] tep|+11,022.9|-20,478.0|-0.4|+0.1|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|hashmap_lookup|1024|0.977× [0.955, 0.992] dev2|2.096× [2.057, 2.129] tep|+1,287.2|+2.3|+20.7|-0.1|time vs dev.2|
|native|hashmap_lookup|2048|0.878× [0.847, 0.905] dev2|1.762× [1.713, 1.829] tep|+15,301.9|+5.0|+324.7|+0.0|time vs dev.2|
|native|hashmap_lookup|4096|0.883× [0.860, 0.920] dev2|1.531× [1.505, 1.567] tep|+38,166.2|+2.2|+996.1|-0.1|time vs dev.2|
|native|hashset|1024|0.964× [0.929, 0.990] dev2|2.369× [2.301, 2.426] tep|+1,409.1|+2.1|+19.4|+0.0|time vs dev.2|
|native|hashset|4096|0.968× [0.948, 0.999] dev2|1.435× [1.397, 1.486] tep|+13,498.0|+2.0|+203.2|-0.2|time vs dev.2|
|native|treeset|512|0.972× [0.952, 0.991] dev2|1.011× [0.995, 1.034] inconclusive|+5,701.1|+9,288.8|-300.6|-0.1|time vs dev.2|
|native|treeset|1024|0.954× [0.932, 0.977] dev2|0.990× [0.970, 1.014] inconclusive|+19,128.5|+20,571.0|-687.6|+0.2|time vs dev.2|
|native|treeset|2048|0.953× [0.932, 0.975] dev2|1.004× [0.981, 1.025] inconclusive|+49,026.8|+45,155.5|-1,070.0|-0.8|time vs dev.2|
|native|string_build|1024|0.912× [0.899, 0.926] dev2|1.221× [1.197, 1.242] tep|+1,712.4|+2,116.1|+2.9|+0.0|time vs dev.2|
|native|string_build|2048|0.920× [0.903, 0.929] dev2|1.238× [1.211, 1.262] tep|+2,976.0|+4,170.1|+3.8|+0.1|time vs dev.2|
|native|string_build|4096|0.930× [0.917, 0.942] dev2|1.260× [1.236, 1.289] tep|+5,413.8|+8,272.3|+2.6|+0.0|time vs dev.2|
|native|string_find|1024|0.943× [0.928, 0.960] dev2|4.254× [4.200, 4.314] tep|+895.2|+2,110.1|+0.2|+0.0|time vs dev.2|
|native|string_find|2048|0.932× [0.926, 0.946] dev2|4.367× [4.319, 4.435] tep|+1,890.8|+4,164.2|+0.3|+0.0|time vs dev.2|
|native|string_find|4096|0.930× [0.923, 0.942] dev2|4.435× [4.386, 4.544] tep|+3,865.0|+8,266.3|+0.2|+0.0|time vs dev.2|
|native|string_split|1024|0.969× [0.958, 0.984] dev2|3.259× [3.215, 3.308] tep|+709.3|+124.0|+0.1|+0.0|time vs dev.2|
|native|string_split|2048|0.971× [0.958, 0.989] dev2|3.337× [3.292, 3.367] tep|+1,641.3|+135.1|+0.1|+0.0|time vs dev.2|
|native|string_split|4096|0.966× [0.960, 0.976] dev2|3.388× [3.348, 3.430] tep|+3,493.3|+146.5|+0.6|+0.0|time vs dev.2|
|native|utf8_validate|1024|0.784× [0.773, 0.804] dev2|2.783× [2.722, 2.832] tep|+11,009.6|+18,437.0|+0.9|+0.0|time vs dev.2|
|native|utf8_validate|2048|0.797× [0.773, 0.822] dev2|2.785× [2.699, 2.860] tep|+20,065.7|+36,869.9|+1.1|-0.1|time vs dev.2|
|native|utf8_validate|4096|0.806× [0.786, 0.823] dev2|2.831× [2.757, 2.878] tep|+40,647.0|+73,735.7|+0.8|+0.1|time vs dev.2|
|native|http_parse|32|0.933× [0.893, 0.983] dev2|2.520× [2.425, 2.662] tep|+6,304.4|-14,487.3|+2.0|+0.2|time vs dev.2|
|native|http_parse|64|0.933× [0.902, 0.975] dev2|2.543× [2.438, 2.663] tep|+13,817.3|-28,932.8|+7.1|+0.0|time vs dev.2|
|portable|integer_mix|8192|1.000× [0.993, 1.006] inconclusive|1.005× [0.993, 1.008] inconclusive|+12.7|+0.7|+0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|integer_mix|16384|1.005× [0.992, 1.008] inconclusive|1.005× [0.992, 1.008] inconclusive|+5.2|+0.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|integer_mix|32768|1.006× [0.993, 1.009] inconclusive|1.005× [0.992, 1.008] inconclusive|-7.0|-0.1|+0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|float_recurrence|4096|0.996× [0.991, 1.007] inconclusive|1.000× [0.993, 1.009] inconclusive|+21.4|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|float_recurrence|8192|0.999× [0.990, 1.004] inconclusive|1.000× [0.991, 1.008] inconclusive|+33.8|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|float_recurrence|16384|1.000× [0.995, 1.008] inconclusive|0.999× [0.995, 1.004] inconclusive|-765.3|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|vector_add|4096|1.470× [1.444, 1.496] tep|4.864× [4.775, 4.969] tep|-11,614.6|-106,497.2|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|vector_add|8192|1.441× [1.408, 1.462] tep|4.725× [4.647, 4.796] tep|-22,365.6|-212,994.2|-0.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|vector_add|16384|1.430× [1.422, 1.452] tep|4.700× [4.667, 4.770] tep|-44,391.7|-425,988.5|-1.8|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|dot_product|4096|1.514× [1.496, 1.526] tep|5.281× [5.238, 5.325] tep|-11,046.2|-106,461.7|-0.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|dot_product|8192|1.509× [1.500, 1.528] tep|5.257× [5.203, 5.292] tep|-22,329.8|-212,959.8|-2.1|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|dot_product|16384|1.500× [1.492, 1.509] tep|5.247× [5.216, 5.297] tep|-44,599.9|-425,952.7|-1.6|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|matrix_multiply|16|2.727× [2.521, 2.819] tep|3.774× [3.497, 3.860] tep|-8,895.8|-50,962.8|-5.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|matrix_multiply|32|3.737× [3.376, 3.854] tep|3.548× [3.166, 3.642] tep|-98,334.2|-401,002.9|-1,026.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|matrix_multiply|64|3.025× [2.963, 3.062] tep|3.070× [2.936, 3.119] tep|-591,166.7|-3,177,791.4|-4,101.8|-0.3|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|integer_reduction|32768|2.081× [2.033, 2.125] tep|2.108× [2.050, 2.153] tep|-34,249.0|-286,694.4|+0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|integer_reduction|65536|2.093× [2.070, 2.123] tep|2.148× [2.098, 2.182] tep|-69,008.6|-573,418.2|+0.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|integer_reduction|131072|2.112× [2.089, 2.141] tep|2.217× [2.104, 2.254] tep|-138,955.7|-1,146,865.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|midpoint_integral|8192|1.002× [0.970, 1.038] inconclusive|1.027× [0.999, 1.055] inconclusive|+326.8|+0.1|+0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|midpoint_integral|16384|1.001× [0.989, 1.015] inconclusive|1.010× [0.999, 1.021] inconclusive|+283.9|-0.3|+0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|midpoint_integral|32768|1.000× [0.990, 1.007] inconclusive|1.002× [0.992, 1.010] inconclusive|-288.2|-0.1|+0.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|polynomial|8192|1.042× [1.033, 1.052] tep|1.038× [1.028, 1.050] tep|-1,471.1|-40,949.2|+0.7|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|polynomial|16384|1.038× [1.029, 1.047] tep|1.039× [1.029, 1.048] tep|-2,613.6|-81,909.3|+0.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|polynomial|32768|1.042× [1.030, 1.051] tep|1.041× [1.029, 1.052] tep|-5,416.1|-163,830.0|+0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|mandelbrot|16|0.998× [0.990, 1.008] inconclusive|0.999× [0.991, 1.009] inconclusive|+77.6|+0.0|+2.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|mandelbrot|32|1.004× [0.993, 1.012] inconclusive|0.999× [0.990, 1.008] inconclusive|-93.6|+0.0|+2.1|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|mandelbrot|64|1.000× [0.992, 1.009] inconclusive|1.003× [0.995, 1.013] inconclusive|+1,024.0|+0.0|+17.5|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|harmonic_oscillator|4096|1.001× [0.994, 1.011] inconclusive|1.000× [0.993, 1.005] inconclusive|-77.8|+0.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|harmonic_oscillator|8192|0.999× [0.988, 1.012] inconclusive|1.001× [0.993, 1.012] inconclusive|-805.2|+0.7|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|harmonic_oscillator|16384|1.006× [0.994, 1.009] inconclusive|1.000× [0.993, 1.011] inconclusive|-1,864.5|+0.0|-0.1|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|simd_u32x4|4096|1.008× [1.001, 1.018] tep|1.007× [1.001, 1.019] tep|-320.2|-8,190.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|simd_u32x4|8192|1.012× [1.008, 1.016] tep|1.014× [1.008, 1.021] tep|-546.6|-16,382.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|simd_u32x4|16384|1.013× [1.004, 1.019] tep|1.013× [1.005, 1.021] tep|-1,653.7|-32,767.2|+0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|heapsort|1024|1.231× [1.162, 1.289] tep|1.102× [1.058, 1.151] tep|-24,998.4|-13,808.1|-988.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|heapsort|2048|1.045× [1.032, 1.063] tep|1.045× [1.030, 1.064] tep|-19,374.9|-27,628.8|-1,046.6|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|heapsort|4096|0.998× [0.989, 1.009] inconclusive|1.047× [1.037, 1.060] tep|+1,716.5|-55,276.8|-360.2|+0.5|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|binary_search|4096|2.898× [2.788, 2.992] tep|13.847× [13.316, 14.426] tep|-7,206.9|-44,917.7|-0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|binary_search|8192|3.388× [3.315, 3.474] tep|14.019× [13.780, 14.362] tep|-17,372.2|-89,014.7|+3.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|binary_search|16384|4.116× [4.062, 4.169] tep|16.956× [16.751, 17.146] tep|-37,192.7|-177,144.5|-1.9|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|linear_search|1024|1.458× [1.442, 1.471] tep|1.665× [1.644, 1.684] tep|-24,624.1|-11,094.8|-0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|linear_search|2048|1.496× [1.471, 1.506] tep|1.704× [1.684, 1.724] tep|-50,532.6|-22,105.2|+0.2|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|linear_search|4096|1.511× [1.500, 1.529] tep|1.708× [1.689, 1.724] tep|-109,353.7|-44,126.3|-3.6|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|breadth_first|2048|1.180× [1.147, 1.212] tep|2.780× [2.683, 2.859] tep|-5,591.9|-36,771.8|-25.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|breadth_first|4096|1.387× [1.341, 1.445] tep|2.644× [2.582, 2.762] tep|-29,153.5|-74,053.8|-415.6|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|breadth_first|8192|1.342× [1.313, 1.381] tep|2.085× [2.044, 2.163] tep|-73,894.7|-149,300.4|-1,030.2|-0.7|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|shortest_path_dag|4096|1.138× [1.127, 1.154] tep|1.993× [1.967, 2.014] tep|-5,624.6|-57,350.6|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|shortest_path_dag|8192|1.138× [1.125, 1.141] tep|1.986× [1.961, 2.005] tep|-11,192.0|-114,695.1|+0.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|shortest_path_dag|16384|1.138× [1.121, 1.150] tep|1.984× [1.964, 2.004] tep|-21,801.9|-229,385.0|-0.2|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|tree_depth_first|4096|1.027× [1.020, 1.039] tep|1.796× [1.776, 1.817] tep|-1,414.4|-55,276.4|-3.6|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|tree_depth_first|8192|1.023× [1.011, 1.038] tep|1.783× [1.765, 1.806] tep|-2,260.8|-110,572.0|-7.6|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|tree_depth_first|16384|1.018× [1.005, 1.034] tep|1.782× [1.754, 1.808] tep|-4,409.5|-221,164.1|-14.4|+0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|substring_scan|8192|1.057× [1.048, 1.073] tep|2.845× [2.803, 2.893] tep|-2,792.7|-24,582.4|-0.7|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|substring_scan|16384|1.062× [1.049, 1.072] tep|2.821× [2.793, 2.873] tep|-5,701.0|-49,158.9|+9.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|substring_scan|32768|1.054× [1.045, 1.067] tep|2.830× [2.797, 2.882] tep|-10,701.9|-98,309.9|+12.6|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|levenshtein|64|1.797× [1.787, 1.815] tep|1.896× [1.886, 1.911] tep|-15,376.4|-37,393.5|+0.8|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|levenshtein|128|1.827× [1.817, 1.843] tep|1.880× [1.867, 1.895] tep|-62,905.7|-148,501.8|+2.9|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|levenshtein|256|1.856× [1.817, 1.873] tep|1.870× [1.842, 1.887] tep|-255,812.1|-591,918.8|+16.0|-1.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|stable_filter|8192|3.274× [3.220, 3.316] tep|5.495× [5.407, 5.553] tep|-80,932.7|-434,130.0|-34.6|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|stable_filter|16384|3.278× [3.226, 3.338] tep|5.435× [5.341, 5.538] tep|-164,266.5|-868,204.1|-66.5|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|stable_filter|32768|3.301× [3.270, 3.331] tep|5.478× [5.432, 5.539] tep|-328,542.5|-1,736,572.1|-124.3|+0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|allocate_32b|1024|1.004× [0.994, 1.012] inconclusive|2.236× [2.199, 2.347] tep|-177.0|-10,240.1|+0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|allocate_32b|2048|1.025× [1.017, 1.035] tep|2.272× [2.240, 2.331] tep|-1,161.1|-20,480.2|+3.8|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|allocate_32b|4096|1.035× [1.023, 1.047] tep|2.298× [2.267, 2.416] tep|-3,380.3|-40,960.4|+11.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|allocate_256kib|1024|0.962× [0.929, 1.007] inconclusive|1.170× [1.129, 1.240] tep|+2,716.6|-10,240.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|allocate_256kib|2048|0.960× [0.916, 1.020] inconclusive|1.171× [1.112, 1.242] tep|+4,137.4|-20,480.0|-0.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|byte_reallocation|16384|1.000× [0.991, 1.003] inconclusive|3.998× [3.956, 4.038] tep|-7.5|-49,070.0|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|byte_reallocation|32768|1.000× [0.988, 1.003] inconclusive|4.047× [3.993, 4.088] tep|-152.7|-98,216.2|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|byte_reallocation|65536|1.000× [0.997, 1.007] inconclusive|4.126× [4.082, 4.160] tep|-1,043.4|-196,515.9|-0.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|arena_slots|1024|1.000× [0.992, 1.009] inconclusive|0.998× [0.991, 1.008] inconclusive|+184.0|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|arena_slots|2048|1.003× [0.988, 1.014] inconclusive|1.005× [0.988, 1.014] inconclusive|+447.4|+0.1|-2.7|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|arena_slots|4096|1.001× [0.996, 1.004] inconclusive|1.002× [0.998, 1.005] inconclusive|+625.7|+1.0|-0.4|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|memory_copy|65536|0.998× [0.987, 1.006] inconclusive|0.994× [0.986, 1.003] inconclusive|+2.2|-0.1|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|memory_copy|131072|0.998× [0.984, 1.005] inconclusive|0.999× [0.988, 1.004] inconclusive|-40.4|+0.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|memory_copy|262144|1.006× [0.989, 1.030] inconclusive|1.006× [0.984, 1.028] inconclusive|-1,364.0|+0.0|+0.4|-0.4|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|memory_fill|65536|1.000× [0.993, 1.007] inconclusive|1.001× [0.992, 1.007] inconclusive|+0.4|+0.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|memory_fill|131072|1.002× [0.995, 1.013] inconclusive|1.002× [0.993, 1.017] inconclusive|-59.1|+0.2|+0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|memory_fill|262144|1.002× [0.994, 1.010] inconclusive|1.002× [0.995, 1.010] inconclusive|-52.2|-0.1|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|sequential_read|4096|1.019× [0.999, 1.043] inconclusive|1.232× [1.201, 1.256] tep|-4,770.2|-49,102.0|+1.3|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|sequential_read|8192|1.048× [1.031, 1.063] tep|1.243× [1.220, 1.259] tep|-17,707.7|-98,254.0|+1.9|+0.3|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|sequential_read|16384|1.048× [1.014, 1.060] tep|1.243× [1.203, 1.257] tep|-35,983.8|-196,527.7|+3.3|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|random_read|4096|1.004× [0.970, 1.069] inconclusive|1.196× [1.152, 1.245] tep|-664.7|-49,056.0|+0.9|+0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|random_read|8192|1.006× [0.984, 1.045] inconclusive|1.220× [1.170, 1.267] tep|-4,898.1|-98,192.7|-3.2|+0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|random_read|16384|1.034× [1.008, 1.068] tep|1.216× [1.166, 1.248] tep|-30,647.5|-196,512.5|-2.0|+1.8|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|pointer_chase|2048|1.018× [1.010, 1.022] tep|1.112× [1.108, 1.121] tep|-2,416.9|-24,507.0|+3.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|pointer_chase|4096|1.018× [1.004, 1.022] tep|1.117× [1.107, 1.125] tep|-6,485.4|-49,082.8|+3.7|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|pointer_chase|8192|1.017× [1.006, 1.029] tep|1.074× [1.059, 1.081] tep|-15,935.0|-98,235.5|+2.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|stack_histogram|16384|1.001× [0.997, 1.009] inconclusive|1.002× [0.998, 1.012] inconclusive|-22.1|+0.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|stack_histogram|32768|1.001× [0.990, 1.010] inconclusive|1.000× [0.990, 1.008] inconclusive|-0.5|+0.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|stack_histogram|65536|1.000× [0.991, 1.003] inconclusive|1.000× [0.992, 1.003] inconclusive|+249.6|+0.0|+0.0|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|heap_churn|512|1.212× [1.191, 1.231] tep|2.373× [2.334, 2.416] tep|-5,743.8|-11,452.8|-4.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|heap_churn|1024|1.079× [1.065, 1.090] tep|1.512× [1.498, 1.530] tep|-9,727.5|-23,045.9|+1.7|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|heap_churn|2048|1.050× [1.031, 1.067] tep|1.450× [1.426, 1.466] tep|-13,264.3|-45,948.5|-12.2|-1.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|linear_search_miss|1024|1.451× [1.405, 1.471] tep|1.619× [1.558, 1.646] tep|-32,742.4|-11,000.0|+28.7|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|linear_search_miss|2048|1.486× [1.427, 1.507] tep|1.654× [1.576, 1.686] tep|-67,664.5|-22,011.2|+1.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|linear_search_miss|4096|1.505× [1.489, 1.521] tep|1.662× [1.644, 1.681] tep|-137,378.5|-44,030.6|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|matrix_transposed|16|1.025× [1.003, 1.058] tep|1.878× [1.843, 1.929] tep|-133.1|-4,601.0|+12.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|matrix_transposed|32|1.073× [1.059, 1.124] tep|1.640× [1.622, 1.655] tep|-2,612.3|-20,217.2|-1.9|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|matrix_transposed|64|1.055× [1.040, 1.069] tep|1.338× [1.318, 1.348] tep|-15,864.2|-84,473.2|-38.2|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|sort_dedup|1024|1.047× [0.991, 1.107] inconclusive|0.779× [0.735, 0.834] tep08|-6,562.5|-33,835.6|-9.3|+0.1|time vs 0.8|
|native|integer_mix|8192|1.004× [0.986, 1.006] inconclusive|1.001× [0.992, 1.007] inconclusive|+351.3|-0.2|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|integer_mix|16384|0.999× [0.993, 1.003] inconclusive|1.001× [0.993, 1.005] inconclusive|+697.2|+2.0|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|integer_mix|32768|0.999× [0.992, 1.008] inconclusive|0.999× [0.992, 1.007] inconclusive|-4.6|+2.0|-0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|float_recurrence|4096|1.000× [0.993, 1.008] inconclusive|1.000× [0.992, 1.008] inconclusive|-5.1|+3.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|float_recurrence|8192|1.000× [0.989, 1.002] inconclusive|1.001× [0.995, 1.008] inconclusive|+529.6|+3.0|+0.0|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|float_recurrence|16384|1.001× [0.992, 1.014] inconclusive|1.001× [0.997, 1.015] inconclusive|-119.8|+2.9|+0.0|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|vector_add|4096|2.170× [2.132, 2.193] tep|7.657× [7.528, 7.704] tep|-17,983.6|-133,212.3|-0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|vector_add|8192|2.048× [2.027, 2.076] tep|7.113× [7.027, 7.176] tep|-34,575.2|-266,335.6|-0.5|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|vector_add|16384|2.041× [2.027, 2.066] tep|7.130× [7.077, 7.193] tep|-69,678.7|-532,576.8|-0.3|+0.5|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|dot_product|4096|2.318× [2.280, 2.330] tep|8.617× [8.542, 8.649] tep|-17,584.9|-133,061.6|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|dot_product|8192|2.259× [2.235, 2.284] tep|8.471× [8.340, 8.503] tep|-34,497.9|-266,185.7|-0.3|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|dot_product|16384|2.274× [2.237, 2.286] tep|8.453× [8.378, 8.510] tep|-69,084.8|-532,430.6|+0.4|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|matrix_multiply|16|2.434× [2.282, 2.597] tep|3.521× [3.283, 3.608] tep|-7,833.9|-53,123.7|-5.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|matrix_multiply|32|2.872× [2.841, 2.913] tep|3.866× [3.560, 4.083] tep|-68,948.0|-405,592.1|-38.4|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|matrix_multiply|64|2.660× [2.635, 2.674] tep|3.204× [3.125, 3.231] tep|-508,634.7|-3,163,440.3|-68.2|-1.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|integer_reduction|32768|5.316× [5.264, 5.375] tep|5.248× [5.194, 5.303] tep|-54,375.0|-354,267.2|-0.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|integer_reduction|65536|5.246× [5.137, 5.386] tep|5.102× [5.034, 5.165] tep|-109,931.4|-708,575.6|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|integer_reduction|131072|5.398× [5.160, 5.548] tep|5.180× [5.142, 5.227] tep|-222,219.5|-1,417,194.4|-0.7|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|midpoint_integral|8192|1.004× [0.991, 1.017] inconclusive|1.003× [0.990, 1.014] inconclusive|-152.8|+2.2|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|midpoint_integral|16384|1.003× [0.989, 1.024] inconclusive|1.002× [0.992, 1.018] inconclusive|-554.4|+2.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|midpoint_integral|32768|0.998× [0.989, 1.008] inconclusive|1.001× [0.992, 1.007] inconclusive|+142.6|+2.0|+0.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|polynomial|8192|1.080× [1.072, 1.088] tep|1.082× [1.074, 1.087] tep|-2,716.0|-57,320.4|-0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|polynomial|16384|1.075× [1.066, 1.082] tep|1.079× [1.068, 1.087] tep|-5,240.7|-114,664.5|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|polynomial|32768|1.075× [1.068, 1.084] tep|1.078× [1.069, 1.086] tep|-10,334.1|-229,353.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|mandelbrot|16|1.003× [0.991, 1.011] inconclusive|0.999× [0.992, 1.010] inconclusive|-26.1|+2.1|+0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|mandelbrot|32|0.998× [0.988, 1.008] inconclusive|0.997× [0.988, 1.005] inconclusive|+114.6|+2.0|-1.5|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|harmonic_oscillator|4096|0.996× [0.993, 1.006] inconclusive|0.995× [0.992, 1.007] inconclusive|-4.1|+2.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|harmonic_oscillator|8192|1.000× [0.994, 1.010] inconclusive|1.000× [0.997, 1.015] inconclusive|-51.5|+2.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|harmonic_oscillator|16384|1.001× [0.991, 1.015] inconclusive|1.000× [0.990, 1.011] inconclusive|-270.7|+2.0|+0.0|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|simd_u32x4|4096|0.999× [0.992, 1.004] inconclusive|0.998× [0.991, 1.004] inconclusive|-125.0|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|simd_u32x4|8192|0.998× [0.984, 1.006] inconclusive|1.000× [0.984, 1.007] inconclusive|-75.3|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|simd_u32x4|16384|1.001× [0.992, 1.009] inconclusive|0.999× [0.991, 1.009] inconclusive|+462.2|+1.0|-0.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|heapsort|1024|1.239× [1.187, 1.289] tep|1.108× [1.054, 1.139] tep|-27,289.5|-16,101.2|-1,024.4|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|heapsort|2048|1.095× [1.082, 1.107] tep|1.087× [1.075, 1.097] tep|-33,830.5|-32,227.0|-1,192.9|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|heapsort|4096|1.029× [1.017, 1.044] tep|1.069× [1.059, 1.086] tep|-26,583.8|-64,482.5|-692.5|-0.5|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|binary_search|4096|2.454× [2.423, 2.494] tep|11.796× [11.675, 11.886] tep|-6,529.9|-50,933.6|-1.7|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|binary_search|8192|2.814× [2.785, 2.836] tep|11.636× [11.553, 11.751] tep|-15,988.6|-101,182.4|-2.8|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|binary_search|16384|3.264× [3.212, 3.293] tep|13.488× [13.337, 13.566] tep|-33,832.3|-201,615.2|-4.6|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|linear_search|1024|1.492× [1.476, 1.507] tep|1.686× [1.671, 1.698] tep|-26,047.1|-12,622.6|+1.2|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|linear_search|2048|1.511× [1.499, 1.530] tep|1.712× [1.700, 1.731] tep|-52,545.0|-25,166.2|+1.7|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|linear_search|4096|1.518× [1.505, 1.524] tep|1.715× [1.703, 1.730] tep|-108,628.1|-50,262.3|+0.7|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|breadth_first|2048|1.168× [1.135, 1.207] tep|2.779× [2.703, 2.863] tep|-5,313.5|-30,298.7|-27.6|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|breadth_first|4096|1.336× [1.280, 1.413] tep|2.933× [2.839, 3.058] tep|-23,156.8|-61,246.9|-260.9|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|breadth_first|8192|1.301× [1.276, 1.344] tep|2.279× [2.234, 2.380] tep|-60,161.2|-124,208.8|-401.8|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|shortest_path_dag|4096|1.160× [1.147, 1.168] tep|2.004× [1.987, 2.022] tep|-6,387.9|-53,250.6|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|shortest_path_dag|8192|1.165× [1.149, 1.177] tep|2.005× [1.990, 2.017] tep|-12,973.5|-106,499.5|-0.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|shortest_path_dag|16384|1.163× [1.152, 1.172] tep|2.007× [1.987, 2.018] tep|-26,168.5|-212,997.0|-0.5|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|tree_depth_first|4096|1.167× [1.159, 1.177] tep|2.035× [2.014, 2.056] tep|-8,629.3|-64,484.0|+0.0|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|tree_depth_first|8192|1.150× [1.138, 1.159] tep|1.999× [1.983, 2.016] tep|-15,640.4|-128,996.3|+0.0|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|tree_depth_first|16384|1.142× [1.112, 1.161] tep|1.984× [1.941, 2.018] tep|-30,662.0|-258,024.8|-2.9|+0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|substring_scan|8192|1.123× [1.097, 1.141] tep|2.880× [2.824, 2.910] tep|-5,406.0|-24,580.5|-3.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|substring_scan|16384|1.118× [1.101, 1.135] tep|2.857× [2.819, 2.900] tep|-10,393.4|-49,158.1|+1.6|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|substring_scan|32768|1.115× [1.097, 1.132] tep|2.859× [2.813, 2.897] tep|-19,769.0|-98,308.0|+12.5|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|levenshtein|64|1.790× [1.770, 1.803] tep|1.892× [1.877, 1.914] tep|-15,418.3|-37,326.5|-0.6|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|levenshtein|128|1.837× [1.823, 1.841] tep|1.888× [1.872, 1.902] tep|-63,936.0|-148,370.7|-12.0|-0.3|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|levenshtein|256|1.871× [1.867, 1.882] tep|1.897× [1.890, 1.905] tep|-262,665.7|-591,659.7|-10.2|-1.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|stable_filter|8192|3.487× [3.434, 3.528] tep|5.823× [5.758, 5.878] tep|-83,453.4|-452,553.3|-34.9|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|stable_filter|16384|3.396× [3.356, 3.432] tep|5.600× [5.550, 5.657] tep|-166,822.8|-905,059.6|-61.3|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|stable_filter|32768|3.419× [3.371, 3.473] tep|5.627× [5.548, 5.694] tep|-336,037.7|-1,810,291.8|-114.2|-1.4|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_32b|1024|1.000× [0.992, 1.015] inconclusive|2.218× [2.195, 2.346] tep|+28.3|-10,239.1|+0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_32b|2048|1.029× [1.015, 1.044] tep|2.270× [2.244, 2.304] tep|-1,299.0|-20,481.0|+4.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_32b|4096|1.043× [1.028, 1.053] tep|2.299× [2.264, 2.408] tep|-4,140.2|-40,959.4|+11.3|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|byte_reallocation|16384|1.002× [0.994, 1.011] inconclusive|4.006× [3.961, 4.046] tep|-182.1|-49,050.0|+1.6|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|byte_reallocation|32768|1.000× [0.988, 1.009] inconclusive|4.043× [3.970, 4.092] tep|-295.7|-98,196.0|+2.8|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|byte_reallocation|65536|1.002× [0.993, 1.008] inconclusive|4.099× [4.065, 4.144] tep|-1,451.3|-196,494.0|+2.8|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|arena_slots|1024|0.996× [0.991, 1.006] inconclusive|0.995× [0.991, 1.007] inconclusive|+173.0|-1.0|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|arena_slots|2048|0.996× [0.985, 1.004] inconclusive|0.998× [0.991, 1.009] inconclusive|+668.6|-1.0|-1.0|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|arena_slots|4096|0.998× [0.993, 1.002] inconclusive|1.001× [0.995, 1.008] inconclusive|+1,376.1|-1.1|-0.2|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|memory_copy|65536|0.999× [0.990, 1.010] inconclusive|0.998× [0.990, 1.012] inconclusive|-26.4|+1.1|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|memory_copy|131072|0.998× [0.989, 1.005] inconclusive|1.002× [0.993, 1.011] inconclusive|+80.8|+1.0|+0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|memory_copy|262144|1.006× [0.994, 1.027] inconclusive|1.000× [0.988, 1.017] inconclusive|-486.4|+1.0|-0.1|-1.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|memory_fill|65536|1.003× [0.995, 1.012] inconclusive|1.003× [0.994, 1.010] inconclusive|-0.4|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|memory_fill|131072|1.000× [0.992, 1.008] inconclusive|1.001× [0.996, 1.010] inconclusive|-52.2|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|memory_fill|262144|1.000× [0.992, 1.008] inconclusive|0.999× [0.989, 1.006] inconclusive|+31.5|+1.1|+0.0|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|sequential_read|4096|1.025× [1.007, 1.044] tep|1.233× [1.211, 1.252] tep|-4,877.0|-54,450.6|+0.5|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|sequential_read|8192|1.023× [0.989, 1.047] inconclusive|1.210× [1.171, 1.232] tep|-11,588.6|-108,976.9|+2.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|sequential_read|16384|1.047× [1.014, 1.058] tep|1.238× [1.201, 1.253] tep|-31,858.9|-218,063.7|+1.5|-1.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|random_read|4096|0.985× [0.975, 1.032] inconclusive|1.163× [1.143, 1.212] tep|+2,824.4|-54,402.9|+0.7|+0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|random_read|8192|0.984× [0.967, 1.022] inconclusive|1.144× [1.121, 1.195] tep|+6,719.8|-108,930.8|+0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|random_read|16384|1.040× [1.030, 1.057] tep|1.208× [1.194, 1.244] tep|-33,188.5|-217,987.0|+1.8|+0.8|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|pointer_chase|2048|1.020× [1.016, 1.028] tep|1.119× [1.112, 1.134] tep|-4,481.0|-27,166.0|+0.8|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|pointer_chase|4096|1.016× [1.010, 1.020] tep|1.114× [1.106, 1.123] tep|-6,972.3|-54,429.8|+0.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|pointer_chase|8192|1.012× [1.003, 1.025] tep|1.068× [1.054, 1.080] tep|-15,120.8|-108,958.0|-0.2|-1.8|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|stack_histogram|16384|1.000× [0.992, 1.007] inconclusive|0.999× [0.994, 1.008] inconclusive|-17.7|+1.0|-0.4|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|stack_histogram|32768|1.001× [0.994, 1.009] inconclusive|1.000× [0.993, 1.010] inconclusive|-14.2|+1.0|-0.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|stack_histogram|65536|1.001× [0.992, 1.012] inconclusive|1.001× [0.994, 1.010] inconclusive|-114.0|+1.0|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|heap_churn|512|1.219× [1.191, 1.247] tep|2.371× [2.330, 2.412] tep|-5,829.2|-11,476.9|-1.1|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|heap_churn|1024|1.083× [1.075, 1.095] tep|1.525× [1.510, 1.542] tep|-10,552.9|-22,940.2|-2.4|+1.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|heap_churn|2048|1.049× [1.036, 1.061] tep|1.425× [1.415, 1.442] tep|-13,637.0|-45,947.3|-15.8|+1.6|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|linear_search_miss|1024|1.492× [1.478, 1.499] tep|1.643× [1.634, 1.661] tep|-33,802.3|-12,527.4|-0.1|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|linear_search_miss|2048|1.508× [1.502, 1.518] tep|1.661× [1.653, 1.672] tep|-68,826.2|-25,075.3|+0.0|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|linear_search_miss|4096|1.516× [1.500, 1.528] tep|1.669× [1.654, 1.685] tep|-136,479.5|-50,166.6|-0.4|-0.1|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|matrix_transposed|16|1.118× [1.099, 1.146] tep|2.045× [2.008, 2.137] tep|-741.3|-6,178.1|+7.2|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|matrix_transposed|32|1.116× [1.083, 1.134] tep|1.705× [1.652, 1.727] tep|-4,447.4|-26,888.5|+4.9|+0.0|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|matrix_transposed|64|1.059× [1.052, 1.069] tep|1.322× [1.311, 1.332] tep|-18,876.3|-111,898.1|-28.9|-0.2|stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|option_result|8192|1.058× [1.040, 1.072] tep|0.953× [0.940, 0.975] tep08|-2,425.1|-0.1|-59.9|+0.0|time vs 0.8|
|native|option_result|16384|1.055× [1.037, 1.075] tep|0.976× [0.949, 0.997] tep08|-5,255.8|-0.4|-127.2|-0.2|time vs 0.8|
|native|option_result|32768|1.054× [1.030, 1.082] tep|0.938× [0.921, 0.963] tep08|-8,575.3|-1.7|-208.1|-0.4|time vs 0.8|

## Per-call median times in µs

A includes idiomatic library and systems code, B uses matched algorithms and C covers explicit optimized variants. All include input generation, work, observation and teardown.

### portable · A

tep 5 · C 92 · Rust 39 · inconclusive 23 · unavailable 0

|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|stable_filter|8192|9.4781|52.0791|31.1539|31.0295|7.7981|7.9204|8.0941|3.274× [3.220, 3.316] tep|0.823× [0.812, 0.833] C|
|stable_filter|16384|19.0915|103.7664|62.5686|62.5862|15.5163|15.8553|16.1374|3.278× [3.226, 3.338] tep|0.813× [0.795, 0.824] C|
|stable_filter|32768|37.8655|207.4385|124.7960|124.9792|31.0444|31.8962|32.1714|3.301× [3.270, 3.331] tep|0.820× [0.807, 0.829] C|
|allocate_32b|1024|6.2757|14.0295|6.3101|6.3022|5.3078|5.3047|7.9600|1.004× [0.994, 1.012] inconclusive|0.845× [0.832, 0.853] C|
|allocate_32b|2048|12.2858|27.9155|12.6232|12.5947|10.6921|10.6673|16.1201|1.025× [1.017, 1.035] tep|0.868× [0.862, 0.874] C|
|allocate_32b|4096|24.4150|56.1075|25.3463|25.2807|21.3797|21.3610|31.7992|1.035× [1.023, 1.047] tep|0.875× [0.866, 0.882] C|
|allocate_256kib|512|9.8981|11.5439|9.4300|9.3808|7.8577|7.8447|9.2154|0.948× [0.893, 0.993] dev2|0.793× [0.747, 0.829] C|
|allocate_256kib|1024|19.6611|23.0080|18.9239|18.9099|15.7856|15.8071|18.6672|0.962× [0.929, 1.007] inconclusive|0.803× [0.776, 0.836] C|
|allocate_256kib|2048|39.4907|46.2384|38.0452|37.9061|31.7100|31.7743|37.2212|0.960× [0.916, 1.020] inconclusive|0.803× [0.768, 0.844] C|
|byte_reallocation|16384|15.4972|61.9605|15.4994|15.4916|8.9806|8.8768|11.0463|1.000× [0.991, 1.003] inconclusive|0.573× [0.569, 0.575] C|
|byte_reallocation|32768|30.8089|124.6940|30.8242|30.7947|17.8399|17.6102|22.0453|1.000× [0.988, 1.003] inconclusive|0.572× [0.565, 0.573] C|
|byte_reallocation|65536|61.3523|253.1552|61.3880|61.3723|36.6412|35.1064|48.4191|1.000× [0.997, 1.007] inconclusive|0.572× [0.568, 0.577] C|
|arena_slots|1024|17.0180|16.9828|17.0146|17.0154|2.6246|2.5199|2.7721|1.000× [0.992, 1.009] inconclusive|0.148× [0.147, 0.150] C|
|arena_slots|2048|34.0172|34.1823|33.9579|34.1024|5.2141|5.0195|5.5163|1.003× [0.988, 1.014] inconclusive|0.148× [0.146, 0.150] C|
|arena_slots|4096|67.7914|67.8991|67.7693|67.8311|10.6899|10.0169|12.7474|1.001× [0.996, 1.004] inconclusive|0.148× [0.147, 0.149] C|
|memory_copy|65536|11.1817|11.1194|11.1157|11.1607|11.3744|11.4342|11.3523|0.998× [0.987, 1.006] inconclusive|1.015× [1.007, 1.039] tep|
|memory_copy|131072|21.8662|21.8441|21.8300|21.8280|22.4617|22.5614|22.5614|0.998× [0.984, 1.005] inconclusive|1.027× [1.013, 1.045] tep|
|memory_copy|262144|133.3450|134.1185|134.3204|134.1128|133.4989|133.6747|133.8235|1.006× [0.989, 1.030] inconclusive|1.001× [0.983, 1.017] inconclusive|
|memory_fill|65536|8.5542|8.5588|8.5525|8.5551|8.5923|8.5850|8.5742|1.000× [0.993, 1.007] inconclusive|1.002× [0.995, 1.010] inconclusive|
|memory_fill|131072|16.9762|17.0107|17.0004|17.0073|17.0356|17.0477|17.0338|1.002× [0.995, 1.013] inconclusive|1.003× [0.997, 1.010] inconclusive|
|memory_fill|262144|33.7989|33.8704|33.8661|33.8532|33.9153|33.8927|33.8738|1.002× [0.994, 1.010] inconclusive|1.002× [0.993, 1.009] inconclusive|
|heap_churn|512|7.1553|16.9800|8.6995|8.6754|4.9319|4.8283|8.0141|1.212× [1.191, 1.231] tep|0.675× [0.663, 0.689] C|
|heap_churn|1024|32.5895|49.2889|35.1527|35.1513|27.3231|26.9280|32.7374|1.079× [1.065, 1.090] tep|0.826× [0.816, 0.835] C|
|heap_churn|2048|69.5532|100.8673|72.9879|73.0632|60.4397|59.4981|70.8406|1.050× [1.031, 1.067] tep|0.855× [0.844, 0.866] C|
|vec_growth|8192|9.7224|33.3462|10.5539|10.5452|8.3932|7.8249|7.8265|1.085× [1.065, 1.135] tep|0.805× [0.789, 0.815] C|
|vec_growth|16384|19.2560|66.5746|21.3002|21.0469|16.6325|15.5605|15.2538|1.093× [1.068, 1.128] tep|0.792× [0.778, 0.820] Rust|
|vec_growth|32768|38.3252|134.1859|42.5845|42.8722|32.7839|30.9975|30.2037|1.119× [1.070, 1.149] tep|0.788× [0.773, 0.817] Rust|
|hashmap_lookup|1024|11.7391|25.1579|11.5392|11.4560|5.3720|5.0283|18.9600|0.976× [0.954, 1.009] inconclusive|0.428× [0.415, 0.443] C|
|hashmap_lookup|2048|28.4761|55.9194|27.9205|27.4445|13.3371|14.0725|38.5715|0.964× [0.922, 1.008] inconclusive|0.468× [0.450, 0.484] C|
|hashmap_lookup|4096|71.8627|124.5704|70.3638|70.0002|44.2416|52.0583|77.4893|0.974× [0.924, 1.038] inconclusive|0.616× [0.581, 0.633] C|
|hashmap_remove|1024|16.2070|30.2475|16.0627|16.0333|5.3010|5.1531|21.7279|0.989× [0.970, 1.012] inconclusive|0.318× [0.313, 0.325] C|
|hashmap_remove|2048|41.6775|71.8700|40.8656|41.0018|13.1570|12.0124|43.5158|0.984× [0.950, 1.008] inconclusive|0.288× [0.280, 0.297] C|
|hashmap_remove|4096|105.4280|161.4503|105.9040|103.2885|42.8216|35.0415|87.1243|0.980× [0.945, 1.019] inconclusive|0.332× [0.319, 0.347] C|
|hashset|1024|10.0237|24.5760|10.1912|10.2597|7.6578|8.6884|25.9041|1.024× [0.983, 1.050] inconclusive|0.764× [0.731, 0.787] C|
|hashset|2048|32.0382|76.5190|35.6117|36.1233|29.7863|27.4117|51.7597|1.128× [1.062, 1.206] tep|0.856× [0.812, 0.921] C|
|hashset|4096|110.8552|174.8613|113.5905|112.7618|98.3049|98.8678|104.4369|1.017× [0.980, 1.059] inconclusive|0.887× [0.854, 0.930] C|
|treemap|512|47.0994|48.8669|49.9841|49.8867|61.2926|61.4847|17.9452|1.059× [1.040, 1.086] tep|0.381× [0.372, 0.393] Rust|
|treemap|1024|113.8766|116.7720|120.4960|120.6830|138.2479|134.8001|74.3888|1.060× [1.038, 1.078] tep|0.653× [0.633, 0.669] Rust|
|treemap|2048|266.7275|268.6920|268.4085|270.1225|298.1793|291.0213|165.7438|1.013× [0.988, 1.048] inconclusive|0.621× [0.608, 0.638] Rust|
|treeset|512|51.1541|54.0424|52.1596|52.4245|90.1794|86.7709|39.5301|1.025× [1.007, 1.053] tep|0.773× [0.756, 0.786] Rust|
|treeset|1024|121.6291|128.5804|123.6504|124.3107|207.9060|195.3130|96.3273|1.022× [0.995, 1.055] inconclusive|0.792× [0.772, 0.810] Rust|
|treeset|2048|278.5430|285.5340|274.0788|274.1130|508.9380|456.0810|212.4907|0.984× [0.966, 1.019] inconclusive|0.763× [0.750, 0.782] Rust|
|deque|2048|11.2785|20.5999|11.1759|11.4284|2.4384|2.5593|4.9077|1.013× [0.981, 1.038] inconclusive|0.216× [0.210, 0.223] C|
|deque|4096|23.4122|41.8247|23.5923|23.7990|4.7963|5.1056|9.7892|1.017× [0.972, 1.034] inconclusive|0.205× [0.198, 0.208] C|
|deque|8192|48.2670|83.1112|49.2597|48.7952|9.5928|10.0256|19.5833|1.011× [0.988, 1.030] inconclusive|0.199× [0.195, 0.203] C|
|binary_heap|1024|45.1635|53.0181|51.8167|51.8962|24.4848|30.3194|22.2172|1.149× [1.077, 1.208] tep|0.492× [0.464, 0.512] Rust|
|binary_heap|2048|118.0121|133.1719|130.5545|129.1422|50.1483|97.7497|52.0894|1.094× [1.069, 1.121] tep|0.425× [0.404, 0.449] C|
|binary_heap|4096|261.4875|298.4835|291.8268|291.9540|95.1194|229.4932|116.1472|1.117× [1.097, 1.139] tep|0.364× [0.352, 0.390] C|
|sort_dedup|1024|27.5527|21.4619|29.3143|28.8569|35.0633|33.3361|9.0373|1.047× [0.991, 1.107] inconclusive|0.328× [0.315, 0.341] Rust|
|sort_dedup|2048|86.0266|88.5577|93.9458|91.6382|85.4145|81.4347|17.9974|1.065× [1.019, 1.098] tep|0.209× [0.202, 0.213] Rust|
|sort_dedup|4096|193.7110|215.0002|203.6970|204.3690|190.7665|181.3408|38.3244|1.055× [1.037, 1.080] tep|0.198× [0.195, 0.202] Rust|
|dynamic_trait|32768|43.8376|43.8128|43.6420|43.6788|43.6984|43.5929|43.7851|0.996× [0.993, 1.010] inconclusive|0.994× [0.992, 1.008] inconclusive|
|dynamic_trait|65536|87.6213|87.1833|87.1950|87.5897|87.2154|87.1923|87.8322|1.000× [0.987, 1.008] inconclusive|0.995× [0.985, 1.006] inconclusive|
|dynamic_trait|131072|174.3660|174.7197|174.4313|174.4483|175.2538|174.3607|174.3635|1.000× [0.989, 1.010] inconclusive|1.000× [0.989, 1.008] inconclusive|
|iterator_fused|8192|8.8047|8.8227|8.8182|8.7803|7.7452|8.5173|7.9978|0.997× [0.985, 1.010] inconclusive|0.880× [0.865, 0.906] C|
|iterator_fused|16384|17.6387|17.6641|17.5607|17.6555|15.3742|17.0236|16.0814|1.001× [0.979, 1.020] inconclusive|0.872× [0.858, 0.883] C|
|iterator_fused|32768|35.1119|35.1185|35.0680|35.0864|30.7230|34.3315|32.0722|0.999× [0.987, 1.014] inconclusive|0.875× [0.864, 0.885] C|
|iterator_stored|8192|14.5399|13.7525|13.7322|13.7705|7.7126|8.4590|11.5970|0.947× [0.922, 0.986] dev2|0.530× [0.516, 0.539] C|
|iterator_stored|16384|28.8513|27.4811|27.4447|27.5181|15.3621|16.9603|23.0616|0.954× [0.943, 0.969] dev2|0.532× [0.526, 0.540] C|
|iterator_stored|32768|58.2799|55.1446|55.0737|54.9272|30.7288|34.4024|46.4502|0.942× [0.923, 0.961] dev2|0.527× [0.517, 0.537] C|
|option_result|8192|11.3335|10.6148|10.7495|10.7528|16.6811|8.9060|16.7100|0.949× [0.933, 0.967] dev2|0.786× [0.771, 0.800] C|
|option_result|16384|22.6951|21.2897|21.5677|21.5069|33.3234|17.8445|33.3433|0.948× [0.930, 0.963] dev2|0.786× [0.770, 0.797] C|
|option_result|32768|44.9740|42.7899|43.2351|43.0979|66.6641|36.0330|67.0883|0.958× [0.941, 0.977] dev2|0.801× [0.784, 0.815] C|
|box_drop|1024|18.9563|22.8804|18.7265|18.9235|13.3280|13.7007|18.0443|0.998× [0.968, 1.034] inconclusive|0.703× [0.686, 0.747] C|
|box_drop|2048|38.1175|45.5632|37.8133|37.5708|26.6752|26.6578|36.5343|0.986× [0.952, 1.011] inconclusive|0.699× [0.670, 0.720] C|
|box_drop|4096|79.6705|95.9813|80.1407|81.0448|56.5349|56.8302|76.8299|1.017× [0.993, 1.046] inconclusive|0.710× [0.684, 0.731] C|
|string_build|1024|4.9043|6.4154|4.7799|4.7931|2.4124|2.3323|4.2665|0.977× [0.965, 0.995] dev2|0.476× [0.473, 0.482] C|
|string_build|2048|9.5772|12.6521|9.3141|9.3660|4.7241|4.5194|8.3307|0.978× [0.953, 0.999] dev2|0.472× [0.461, 0.489] C|
|string_build|4096|18.8208|25.1117|18.2691|18.4703|9.2434|8.7474|16.4068|0.981× [0.957, 0.997] dev2|0.465× [0.457, 0.470] C|
|string_find|1024|3.6962|14.6108|3.5587|3.5581|0.9519|0.8631|4.0917|0.963× [0.951, 0.972] dev2|0.233× [0.230, 0.238] C|
|string_find|2048|7.1720|28.8840|6.8988|6.9127|1.7931|1.5451|7.9056|0.964× [0.947, 0.983] dev2|0.215× [0.213, 0.220] C|
|string_find|4096|14.0078|57.4505|13.5528|13.4778|3.3846|2.9342|15.4631|0.962× [0.947, 0.973] dev2|0.209× [0.204, 0.214] C|
|string_split|1024|6.5562|22.4073|6.5000|6.4925|6.5621|6.4823|11.1724|0.990× [0.982, 1.007] inconclusive|0.989× [0.977, 1.009] inconclusive|
|string_split|2048|12.8104|44.3747|12.6705|12.6834|12.8893|12.6355|22.1740|0.990× [0.974, 1.012] inconclusive|0.986× [0.972, 1.003] inconclusive|
|string_split|4096|25.0743|89.3151|24.9880|25.0161|25.5697|25.4323|43.9971|0.998× [0.982, 1.010] inconclusive|1.014× [1.005, 1.024] tep|
|string_replace|1024|11.3992|31.8071|11.4588|11.3952|8.4675|8.4749|13.0166|1.000× [0.981, 1.021] inconclusive|0.743× [0.731, 0.754] C|
|string_replace|2048|22.1177|62.7474|22.1750|22.2867|16.6269|16.6389|25.8549|1.008× [0.991, 1.023] inconclusive|0.752× [0.739, 0.761] C|
|string_replace|4096|52.4844|134.2379|53.5763|53.7299|33.2114|33.1937|50.9607|1.024× [1.006, 1.041] tep|0.632× [0.624, 0.640] C|
|utf8_validate|1024|14.8811|34.4245|11.4735|11.6540|5.8922|4.4635|8.4507|0.783× [0.759, 0.802] dev2|0.300× [0.293, 0.304] C|
|utf8_validate|2048|29.5796|69.0344|23.0694|22.8174|11.7659|8.7989|16.7852|0.771× [0.750, 0.789] dev2|0.297× [0.292, 0.303] C|
|utf8_validate|4096|59.7672|139.3970|45.7527|45.6081|23.5692|17.6462|33.6966|0.763× [0.738, 0.781] dev2|0.295× [0.287, 0.303] C|
|format_interpolate|256|11.9874|11.9990|11.6074|11.5342|13.1562|13.4639|12.3607|0.962× [0.940, 0.983] dev2|1.031× [1.008, 1.055] tep|
|format_interpolate|512|23.8723|23.9796|22.7918|22.9867|26.4287|27.0377|24.5549|0.963× [0.927, 0.987] dev2|1.029× [0.988, 1.054] inconclusive|
|format_interpolate|1024|47.2645|45.8961|45.0658|46.1122|52.3441|53.8854|49.1486|0.976× [0.951, 0.990] dev2|1.040× [1.016, 1.070] tep|
|integer_parse|2048|10.8922|10.8957|10.9358|10.9437|23.5877|22.8079|8.7025|1.005× [0.996, 1.011] inconclusive|0.799× [0.793, 0.807] Rust|
|integer_parse|4096|21.8026|21.9117|21.9094|21.9440|47.1905|45.6731|17.4161|1.006× [0.996, 1.019] inconclusive|0.799× [0.793, 0.808] Rust|
|integer_parse|8192|43.7230|43.6522|43.8020|43.7523|94.0710|90.8268|34.8953|1.001× [0.991, 1.012] inconclusive|0.798× [0.790, 0.804] Rust|
|float_parse|256|16.1249|17.8350|16.1195|16.2065|10.8915|10.8681|2.9320|1.005× [0.989, 1.019] inconclusive|0.182× [0.179, 0.184] Rust|
|float_parse|512|32.1882|35.8725|32.2638|32.2624|21.9434|21.5462|5.8546|1.002× [0.985, 1.020] inconclusive|0.182× [0.179, 0.184] Rust|
|float_parse|1024|64.4098|71.5790|64.9790|64.8323|44.0388|43.4684|11.6209|1.007× [0.986, 1.023] inconclusive|0.180× [0.179, 0.183] Rust|
|json_roundtrip|128|23.4641|28.8145|24.8594|24.6430|7.9408|7.6080|4.1060|1.050× [1.041, 1.066] tep|0.175× [0.173, 0.177] Rust|
|json_roundtrip|256|46.1246|56.9449|48.7368|48.6436|15.7344|15.1997|7.8104|1.055× [1.041, 1.074] tep|0.169× [0.167, 0.172] Rust|
|json_roundtrip|512|89.8536|111.6028|94.9150|95.3599|30.7926|30.0050|15.2056|1.061× [1.048, 1.077] tep|0.169× [0.167, 0.173] Rust|
|csv_roundtrip|128|35.7560|38.8038|35.7734|35.6105|12.7974|11.9586|21.0541|0.996× [0.986, 1.010] inconclusive|0.334× [0.330, 0.340] C|
|csv_roundtrip|256|73.9838|79.7066|73.8063|74.0810|24.5523|23.0689|40.6455|1.001× [0.990, 1.013] inconclusive|0.312× [0.306, 0.316] C|
|csv_roundtrip|512|142.7584|154.7098|141.8066|142.6994|49.2979|46.1304|79.7003|1.000× [0.983, 1.013] inconclusive|0.323× [0.318, 0.329] C|
|thread_spawn_join|2|24.0001|24.4255|23.7822|24.8105|23.0751|22.6405|25.0868|1.034× [0.952, 1.133] inconclusive|0.943× [0.882, 1.010] inconclusive|
|thread_spawn_join|4|48.5934|48.2834|47.5144|47.1892|45.7451|46.1037|48.6516|0.971× [0.898, 1.048] inconclusive|0.941× [0.856, 1.020] inconclusive|
|thread_spawn_join|8|95.5223|98.1842|95.8954|94.1867|90.9328|88.6488|96.7073|0.986× [0.916, 1.080] inconclusive|0.928× [0.857, 0.989] C|
|mutex|2048|58.6753|58.9420|56.9912|58.1651|11.2911|11.4259|40.0344|0.991× [0.729, 1.377] inconclusive|0.192× [0.143, 0.270] C|
|mutex|4096|119.6362|112.6720|106.0962|115.5293|22.4449|22.6295|83.6769|0.966× [0.558, 1.677] inconclusive|0.188× [0.103, 0.342] C|
|mutex|8192|293.5088|298.3885|301.1855|282.9150|55.7976|57.3487|218.4027|0.964× [0.699, 1.230] inconclusive|0.190× [0.138, 0.252] C|
|rwlock|1024|143.5376|133.6740|130.9232|140.3754|96.3863|101.7885|45.3198|0.978× [0.611, 1.598] inconclusive|0.316× [0.188, 0.551] Rust|
|rwlock|2048|277.6060|269.9622|273.8107|261.0170|206.8505|202.0195|93.9596|0.940× [0.553, 1.586] inconclusive|0.338× [0.226, 0.533] Rust|
|rwlock|4096|529.6375|538.2473|556.5675|532.1025|399.3685|374.6442|180.4010|1.005× [0.684, 1.491] inconclusive|0.341× [0.234, 0.452] Rust|
|atomic_two_threads|4096|191.5085|164.9907|169.2483|183.3275|134.7762|134.6175|100.2492|0.957× [0.879, 1.159] inconclusive|0.523× [0.469, 0.590] Rust|
|atomic_two_threads|8192|361.1750|366.9015|351.2405|347.6410|263.6303|226.1498|172.1345|0.963× [0.785, 1.229] inconclusive|0.477× [0.380, 0.571] Rust|
|atomic_two_threads|16384|754.4180|809.3335|770.6950|767.8000|493.1265|523.4695|348.1915|1.018× [0.873, 1.217] inconclusive|0.462× [0.390, 0.595] Rust|
|bounded_channel|512|126.7769|135.3237|124.6123|129.8735|99.8386|105.6462|41.2776|1.024× [0.919, 1.131] inconclusive|0.326× [0.301, 0.365] Rust|
|bounded_channel|1024|276.1675|259.0333|258.5768|259.2885|198.0815|210.1400|56.3617|0.939× [0.803, 1.130] inconclusive|0.204× [0.175, 0.235] Rust|
|bounded_channel|2048|496.2365|473.5855|518.9790|514.5145|403.2105|403.8350|102.8653|1.037× [0.923, 1.189] inconclusive|0.207× [0.183, 0.239] Rust|
|thread_pool|64|88.1912|88.1151|86.1571|87.7911|16.9186|17.0295|16.9225|0.995× [0.957, 1.033] inconclusive|0.192× [0.186, 0.200] C|
|thread_pool|128|158.5263|161.2395|157.5677|155.3532|17.3027|17.1237|17.3563|0.980× [0.924, 1.041] inconclusive|0.108× [0.103, 0.114] C|
|thread_pool|256|298.6592|298.2283|298.0130|294.5015|17.4805|17.2145|18.9793|0.986× [0.936, 1.039] inconclusive|0.058× [0.054, 0.062] C|
|parallel_sum_1|65536|119.3741|312.5040|143.5205|144.0373|72.6800|77.0844|73.4728|1.207× [1.164, 1.244] tep|0.609× [0.572, 0.659] C|
|parallel_sum_1|131072|228.6678|613.7910|276.7135|278.8540|146.3330|154.1385|153.6587|1.219× [1.146, 1.302] tep|0.640× [0.560, 0.695] C|
|parallel_sum_1|262144|451.8100|1229.1735|545.3675|534.9135|275.3550|292.1807|291.7515|1.184× [1.132, 1.240] tep|0.609× [0.569, 0.655] C|
|parallel_sum_2|65536|92.4750|288.3320|118.6843|118.6425|66.4432|66.7459|68.0627|1.283× [1.235, 1.368] tep|0.718× [0.694, 0.733] C|
|parallel_sum_2|131072|156.5323|562.0250|204.8105|205.6005|116.2501|119.9709|121.1790|1.313× [1.280, 1.343] tep|0.743× [0.723, 0.782] C|
|parallel_sum_2|262144|284.8330|1101.6030|380.7420|380.0210|213.8655|220.2155|217.8647|1.334× [1.308, 1.367] tep|0.751× [0.711, 0.779] C|
|parallel_sum_4|65536|105.9527|311.1675|131.2824|130.7583|70.1369|71.0441|71.7344|1.234× [1.190, 1.273] tep|0.662× [0.642, 0.680] C|
|parallel_sum_4|131072|164.9513|592.9650|212.8835|214.5560|116.4266|117.6769|118.3974|1.301× [1.241, 1.350] tep|0.706× [0.673, 0.732] C|
|parallel_sum_4|262144|276.3865|1120.4530|383.1705|381.4745|199.5577|205.0193|203.5203|1.380× [1.280, 1.434] tep|0.722× [0.675, 0.748] C|
|parallel_sort_2|2048|85.1648|91.4981|86.5505|87.0158|43.1026|42.3589|31.9495|1.022× [1.005, 1.036] tep|0.375× [0.369, 0.385] Rust|
|parallel_sort_2|4096|146.4633|157.1058|148.5448|148.6343|73.5647|71.6445|47.0182|1.015× [0.997, 1.033] inconclusive|0.321× [0.314, 0.328] Rust|
|parallel_sort_2|8192|275.1980|297.8737|279.4373|280.0075|136.6788|134.2668|80.7608|1.017× [1.000, 1.060] inconclusive|0.293× [0.289, 0.299] Rust|
|async_spawn_yield|128|67.7349|73.9374|63.8954|72.6726|0.6065|0.5785|12.8808|1.073× [0.601, 1.522] inconclusive|0.009× [0.005, 0.013] C|
|async_spawn_yield|256|185.7231|200.6625|183.4126|187.9200|1.5889|1.5647|37.9948|1.012× [0.774, 1.311] inconclusive|0.008× [0.006, 0.011] C|
|async_spawn_yield|512|450.3700|443.3090|437.1300|447.0735|3.7747|3.9590|88.9472|0.993× [0.508, 1.750] inconclusive|0.008× [0.005, 0.014] C|
|cancel_child|512|104.7187|106.2094|107.5579|111.1174|13.3528|12.9599|15.5039|1.061× [0.937, 1.190] inconclusive|0.124× [0.111, 0.134] C|
|cancel_child|1024|232.6972|238.6838|241.0670|239.6970|16.9417|15.8165|22.2870|1.030× [0.750, 1.249] inconclusive|0.068× [0.049, 0.088] C|
|cancel_child|2048|451.2340|429.1285|458.2610|446.4370|20.1984|20.2775|31.4265|0.989× [0.663, 1.464] inconclusive|0.045× [0.030, 0.064] C|
|buffered_lines|512|59.1173|110.4766|59.2728|62.3267|31.3351|31.4857|38.3941|1.054× [0.961, 1.182] inconclusive|0.530× [0.487, 0.582] C|
|buffered_lines|1024|95.4695|202.3935|106.5911|108.5817|44.2394|45.1100|57.8294|1.137× [1.048, 1.208] tep|0.463× [0.429, 0.495] C|
|buffered_lines|2048|200.6053|469.0270|238.9895|242.4050|77.8001|82.5409|116.5264|1.208× [0.801, 1.684] inconclusive|0.388× [0.272, 0.551] C|
|file_roundtrip|32768|86.4411|287.6472|112.4490|112.4665|62.9223|66.1042|56.3909|1.301× [1.020, 1.691] tep|0.652× [0.513, 0.847] Rust|
|file_roundtrip|65536|88.3546|353.0330|118.9014|122.6688|60.1360|57.7221|44.7012|1.388× [0.890, 2.066] inconclusive|0.506× [0.352, 0.772] Rust|
|file_roundtrip|131072|171.3450|794.6440|255.6255|268.1255|127.2081|119.2747|82.1016|1.565× [1.197, 1.957] tep|0.479× [0.363, 0.601] Rust|
|directory_roundtrip|4|90.4606|86.7518|88.4491|89.9788|96.8243|85.7272|92.4011|0.995× [0.771, 1.330] inconclusive|0.948× [0.720, 1.277] inconclusive|
|directory_roundtrip|8|191.7195|199.5853|196.1620|193.5733|189.2415|186.3350|192.2362|1.010× [0.889, 1.205] inconclusive|0.972× [0.825, 1.187] inconclusive|
|directory_roundtrip|16|258.0570|262.0065|252.8255|243.1530|247.1190|231.5025|242.4700|0.942× [0.617, 1.709] inconclusive|0.897× [0.610, 1.561] inconclusive|
|tcp_echo|8|51.0586|53.5101|53.6080|51.0277|50.7368|53.3317|51.1386|0.999× [0.672, 1.501] inconclusive|0.994× [0.652, 1.467] inconclusive|
|tcp_echo|16|90.8948|90.3753|89.8306|88.2709|92.2575|92.2777|83.4092|0.971× [0.576, 1.655] inconclusive|0.918× [0.537, 1.608] inconclusive|
|tcp_echo|32|466.1497|502.3328|456.6696|472.0994|206.5010|181.6826|485.5447|1.013× [0.322, 2.524] inconclusive|0.390× [0.249, 1.125] inconclusive|
|udp_echo|16|85.4789|84.4705|84.4278|86.8260|68.3417|67.3607|67.4638|1.016× [0.675, 1.403] inconclusive|0.788× [0.557, 1.086] inconclusive|
|udp_echo|32|154.5640|143.1284|145.4283|137.8903|112.9496|110.6803|114.0899|0.892× [0.700, 1.313] inconclusive|0.716× [0.541, 0.972] C|
|udp_echo|64|262.6255|249.8570|261.2995|262.4592|210.3215|208.2215|204.3542|0.999× [0.739, 1.403] inconclusive|0.778× [0.545, 1.055] inconclusive|
|process_status|1|628.2655|636.4505|593.0860|636.5580|611.4900|620.3880|594.4350|1.013× [0.799, 1.199] inconclusive|0.946× [0.784, 1.132] inconclusive|
|process_status|2|958.6205|995.4540|951.3025|968.8865|926.9115|970.7275|1013.5605|1.011× [0.777, 1.904] inconclusive|0.967× [0.500, 1.816] inconclusive|
|process_status|4|2102.3690|2153.6330|2136.3820|2301.2210|2248.0045|2184.8510|2252.4210|1.095× [0.462, 2.018] inconclusive|1.039× [0.456, 1.761] inconclusive|
|http_parse|32|45.5333|124.5138|46.4250|50.9684|7.6201|7.1233|11.6660|1.119× [0.669, 1.527] inconclusive|0.156× [0.104, 0.216] C|
|http_parse|64|87.9373|231.2088|84.5068|87.1829|12.9532|12.4758|20.7413|0.991× [0.682, 1.461] inconclusive|0.142× [0.103, 0.210] C|
|http_parse|128|227.8717|594.9890|230.0292|229.4998|35.4642|33.9419|56.8279|1.007× [0.900, 1.209] inconclusive|0.149× [0.128, 0.178] C|
|future_poll|512|171.6670|174.3727|158.4605|175.8360|1.4454|0.9342|27.0667|1.024× [0.524, 2.013] inconclusive|0.005× [0.003, 0.011] C|
|future_poll|1024|205.7713|231.7572|227.5260|212.2968|2.0687|1.2744|35.4636|1.032× [0.724, 1.313] inconclusive|0.006× [0.004, 0.008] C|
|future_poll|2048|471.9885|447.0375|472.2495|472.2965|4.4650|2.6359|73.8558|1.001× [0.750, 1.274] inconclusive|0.006× [0.004, 0.007] C|
|mutex_two_threads|1024|148.6798|155.7830|161.1637|158.3495|107.5910|109.5310|85.9189|1.065× [0.954, 1.244] inconclusive|0.578× [0.513, 0.662] Rust|
|mutex_two_threads|2048|316.6273|322.5515|316.3743|331.1105|177.7432|194.1662|149.7262|1.046× [0.936, 1.134] inconclusive|0.473× [0.430, 0.537] Rust|
|mutex_two_threads|4096|643.3260|653.1745|632.5210|646.4540|378.7335|379.4900|256.0890|1.005× [0.910, 1.055] inconclusive|0.398× [0.341, 0.452] Rust|

### portable · B

tep 9 · C 44 · Rust 12 · inconclusive 28 · unavailable 0

|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|integer_mix|8192|12.9790|13.0386|13.0057|12.9795|12.9713|12.9846|12.9660|1.000× [0.993, 1.006] inconclusive|0.999× [0.991, 1.006] inconclusive|
|integer_mix|16384|25.9494|26.0723|26.0727|26.0725|25.9537|26.0954|25.9267|1.005× [0.992, 1.008] inconclusive|0.999× [0.991, 1.008] inconclusive|
|integer_mix|32768|51.9127|52.1631|52.1797|52.2017|51.9182|51.9219|51.8912|1.006× [0.993, 1.009] inconclusive|1.000× [0.992, 1.007] inconclusive|
|float_recurrence|4096|9.8077|9.8102|9.8176|9.7719|9.7985|9.7286|9.8061|0.996× [0.991, 1.007] inconclusive|0.992× [0.985, 1.000] C|
|float_recurrence|8192|19.7449|19.7480|19.7427|19.7205|19.7229|19.5693|19.7630|0.999× [0.990, 1.004] inconclusive|0.991× [0.982, 0.999] C|
|float_recurrence|16384|39.5200|39.4985|39.5103|39.5092|39.5797|39.2117|39.5281|1.000× [0.995, 1.008] inconclusive|0.992× [0.985, 1.001] inconclusive|
|vector_add|4096|6.4574|31.4095|9.4865|9.4931|6.9488|6.8252|6.9365|1.470× [1.444, 1.496] tep|1.057× [1.036, 1.078] tep|
|vector_add|8192|13.3365|63.0166|19.2533|19.2198|14.1772|13.9619|14.2190|1.441× [1.408, 1.462] tep|1.047× [1.026, 1.066] tep|
|vector_add|16384|26.7278|125.6216|38.4934|38.2268|28.1992|27.6851|28.2647|1.430× [1.422, 1.452] tep|1.036× [1.029, 1.051] tep|
|dot_product|4096|5.8036|30.6501|8.7833|8.7888|6.2405|6.1110|6.2093|1.514× [1.496, 1.526] tep|1.053× [1.047, 1.064] tep|
|dot_product|8192|11.6469|61.2259|17.5670|17.5801|12.5027|12.2689|12.4923|1.509× [1.500, 1.528] tep|1.053× [1.045, 1.066] tep|
|dot_product|16384|23.3286|122.4124|34.9887|34.9855|24.9380|24.5002|24.9213|1.500× [1.492, 1.509] tep|1.050× [1.044, 1.060] tep|
|matrix_multiply|16|1.3866|5.2334|3.7778|3.7810|1.3914|1.6684|2.1045|2.727× [2.521, 2.819] tep|1.003× [0.961, 1.037] inconclusive|
|matrix_multiply|32|9.4125|33.3912|35.2907|35.1721|9.4669|11.8582|18.8406|3.737× [3.376, 3.854] tep|1.006× [0.943, 1.053] inconclusive|
|matrix_multiply|64|77.4292|237.7318|233.6250|234.1925|78.1347|93.5367|144.8342|3.025× [2.963, 3.062] tep|1.009× [0.995, 1.023] inconclusive|
|integer_reduction|32768|8.3876|17.6852|17.4555|17.4544|12.2090|12.6932|12.0899|2.081× [2.033, 2.125] tep|1.441× [1.398, 1.473] tep|
|integer_reduction|65536|16.6780|35.8188|34.9091|34.9105|24.4426|25.6366|24.2267|2.093× [2.070, 2.123] tep|1.453× [1.417, 1.478] tep|
|integer_reduction|131072|33.0888|73.3736|69.8113|69.8672|48.8477|52.0598|48.4029|2.112× [2.089, 2.141] tep|1.463× [1.434, 1.489] tep|
|midpoint_integral|8192|10.5428|10.8264|10.6584|10.5630|10.5839|8.7305|10.4195|1.002× [0.970, 1.038] inconclusive|0.828× [0.820, 0.838] C|
|midpoint_integral|16384|20.6410|20.8471|20.6124|20.6595|20.4786|17.4227|20.5869|1.001× [0.989, 1.015] inconclusive|0.844× [0.835, 0.850] C|
|midpoint_integral|32768|40.8827|40.9665|41.0898|40.8638|40.6565|34.9341|40.9545|1.000× [0.990, 1.007] inconclusive|0.854× [0.846, 0.863] C|
|polynomial|8192|9.2664|9.6212|9.6256|9.6572|9.2960|9.3573|9.2837|1.042× [1.033, 1.052] tep|1.002× [0.987, 1.015] inconclusive|
|polynomial|16384|18.5198|19.2499|19.2897|19.2284|18.5714|18.8254|18.4947|1.038× [1.029, 1.047] tep|0.999× [0.990, 1.005] inconclusive|
|polynomial|32768|37.0098|38.5331|38.4265|38.5698|37.0615|37.8102|37.0085|1.042× [1.030, 1.051] tep|1.000× [0.987, 1.010] inconclusive|
|mandelbrot|16|8.1132|8.1032|8.1241|8.0932|8.0320|7.8708|7.9936|0.998× [0.990, 1.008] inconclusive|0.970× [0.961, 0.978] C|
|mandelbrot|32|32.5179|32.4708|32.5420|32.6546|32.5058|31.5752|32.2581|1.004× [0.993, 1.012] inconclusive|0.971× [0.959, 0.980] C|
|mandelbrot|64|131.9352|132.3259|131.4219|131.9025|131.2911|130.9928|131.4458|1.000× [0.992, 1.009] inconclusive|0.993× [0.984, 1.003] inconclusive|
|harmonic_oscillator|4096|15.1878|15.1872|15.1882|15.2035|15.1995|15.1988|15.1863|1.001× [0.994, 1.011] inconclusive|1.000× [0.992, 1.005] inconclusive|
|harmonic_oscillator|8192|30.4661|30.4878|30.4861|30.4483|30.4765|30.4713|30.4545|0.999× [0.988, 1.012] inconclusive|1.000× [0.986, 1.012] inconclusive|
|harmonic_oscillator|16384|61.0139|61.0048|61.0558|61.3746|61.0357|61.0867|61.1229|1.006× [0.994, 1.009] inconclusive|1.000× [0.994, 1.009] inconclusive|
|heapsort|1024|30.8740|34.0081|37.1460|37.9955|20.2594|30.2485|20.3622|1.231× [1.162, 1.289] tep|0.656× [0.634, 0.671] C|
|heapsort|2048|99.5159|103.9947|104.6093|104.0167|47.9402|94.1391|48.4738|1.045× [1.032, 1.063] tep|0.482× [0.473, 0.490] C|
|heapsort|4096|234.7353|245.7340|234.4332|234.1965|108.8709|220.7330|108.1058|0.998× [0.989, 1.009] inconclusive|0.461× [0.442, 0.474] Rust|
|binary_search|4096|1.0066|13.9381|2.9098|2.9171|0.9626|1.3989|1.1613|2.898× [2.788, 2.992] tep|0.956× [0.916, 0.986] C|
|binary_search|8192|1.9402|27.2009|6.5635|6.5737|1.8761|2.6518|2.0735|3.388× [3.315, 3.474] tep|0.967× [0.950, 0.991] C|
|binary_search|16384|3.1633|53.6376|13.0080|13.0191|3.0985|4.3240|3.3530|4.116× [4.062, 4.169] tep|0.980× [0.967, 0.991] C|
|linear_search|1024|14.3216|23.8430|20.8881|20.8842|13.9905|13.9970|14.0567|1.458× [1.442, 1.471] tep|0.977× [0.964, 0.986] C|
|linear_search|2048|27.4846|46.8249|41.0478|41.1198|27.3178|27.1867|27.2581|1.496× [1.471, 1.506] tep|0.989× [0.977, 0.998] C|
|linear_search|4096|56.2365|96.0615|84.9561|84.9929|55.9970|55.9613|55.9703|1.511× [1.500, 1.529] tep|0.995× [0.987, 1.004] inconclusive|
|breadth_first|2048|8.2730|22.9956|9.7559|9.7646|7.9256|11.9082|7.8534|1.180× [1.147, 1.212] tep|0.949× [0.926, 0.971] Rust|
|breadth_first|4096|20.3838|53.8925|28.2596|28.2736|17.4369|24.1088|16.3776|1.387× [1.341, 1.445] tep|0.803× [0.786, 0.833] Rust|
|breadth_first|8192|56.7458|118.2894|76.1673|76.1477|53.9012|51.9127|42.3326|1.342× [1.313, 1.381] tep|0.746× [0.724, 0.783] Rust|
|shortest_path_dag|4096|10.6818|21.2935|12.1601|12.1569|8.5667|7.3463|9.0176|1.138× [1.127, 1.154] tep|0.688× [0.679, 0.699] C|
|shortest_path_dag|8192|21.3892|42.4883|24.3418|24.3337|17.1408|14.6569|18.9084|1.138× [1.125, 1.141] tep|0.685× [0.678, 0.693] C|
|shortest_path_dag|16384|42.7146|84.7475|48.6533|48.6235|34.2401|29.3280|37.8731|1.138× [1.121, 1.150] tep|0.687× [0.681, 0.691] C|
|tree_depth_first|4096|15.6536|28.1091|16.0571|16.0823|8.9511|5.7145|8.6414|1.027× [1.020, 1.039] tep|0.365× [0.361, 0.370] C|
|tree_depth_first|8192|31.3916|55.9561|32.1366|32.1191|17.8255|11.6489|17.2278|1.023× [1.011, 1.038] tep|0.371× [0.364, 0.377] C|
|tree_depth_first|16384|63.2991|112.7780|64.4333|64.4349|35.6725|23.8236|34.4857|1.018× [1.005, 1.034] tep|0.376× [0.370, 0.385] C|
|substring_scan|8192|12.3145|35.0371|13.1244|13.0128|8.7123|8.9380|4.6402|1.057× [1.048, 1.073] tep|0.377× [0.374, 0.382] Rust|
|substring_scan|16384|24.5134|69.1619|25.9951|26.0399|17.2325|17.4671|9.2529|1.062× [1.049, 1.072] tep|0.377× [0.375, 0.383] Rust|
|substring_scan|32768|49.0907|138.9101|51.9063|51.7602|34.3201|34.4112|18.4784|1.054× [1.045, 1.067] tep|0.376× [0.374, 0.381] Rust|
|levenshtein|64|5.1276|9.7219|9.2011|9.2160|3.3741|6.2914|3.5112|1.797× [1.787, 1.815] tep|0.658× [0.654, 0.664] C|
|levenshtein|128|20.2127|37.9990|36.9282|36.9262|13.3862|25.8541|13.8767|1.827× [1.817, 1.843] tep|0.662× [0.656, 0.668] C|
|levenshtein|256|79.2114|148.1292|146.8350|146.9958|53.8818|104.6765|59.1870|1.856× [1.817, 1.873] tep|0.680× [0.670, 0.686] C|
|sequential_read|4096|47.3426|58.3218|48.5009|48.2341|43.2185|16.3695|43.3228|1.019× [0.999, 1.043] inconclusive|0.346× [0.338, 0.352] C|
|sequential_read|8192|93.3913|116.0909|98.2086|97.9004|86.3206|32.5701|86.4001|1.048× [1.031, 1.063] tep|0.349× [0.343, 0.354] C|
|sequential_read|16384|186.5705|231.9720|195.5502|195.5670|172.5953|65.2127|172.4983|1.048× [1.014, 1.060] tep|0.350× [0.338, 0.354] C|
|random_read|4096|57.8277|69.1375|58.7817|58.0706|29.5432|29.4732|34.8633|1.004× [0.970, 1.069] inconclusive|0.510× [0.496, 0.526] C|
|random_read|8192|116.4045|142.0170|116.6005|117.1552|59.7964|62.6726|85.0995|1.006× [0.984, 1.045] inconclusive|0.514× [0.504, 0.528] C|
|random_read|16384|224.1202|272.5830|230.6905|231.6788|130.7179|137.2866|164.9338|1.034× [1.008, 1.068] tep|0.583× [0.568, 0.595] C|
|pointer_chase|2048|49.4751|55.0023|50.0729|50.3647|49.3173|49.3548|49.4561|1.018× [1.010, 1.022] tep|0.997× [0.989, 1.001] inconclusive|
|pointer_chase|4096|98.8586|110.4217|100.7785|100.6468|98.7607|99.0979|98.9222|1.018× [1.004, 1.022] tep|0.999× [0.990, 1.008] inconclusive|
|pointer_chase|8192|301.3930|323.5500|306.7552|306.4148|300.7967|301.3927|301.7468|1.017× [1.006, 1.029] tep|0.998× [0.990, 1.004] inconclusive|
|stack_histogram|16384|8.8092|8.8239|8.8183|8.8173|5.6436|6.8289|5.7628|1.001× [0.997, 1.009] inconclusive|0.641× [0.636, 0.649] C|
|stack_histogram|32768|17.5633|17.5682|17.5393|17.5756|11.3135|13.6022|11.4664|1.001× [0.990, 1.010] inconclusive|0.644× [0.633, 0.653] C|
|stack_histogram|65536|34.9906|34.9911|34.9911|34.9909|22.6072|27.1082|22.8026|1.000× [0.991, 1.003] inconclusive|0.646× [0.637, 0.655] C|
|linear_search_miss|1024|18.9070|30.6051|27.3987|27.4311|18.4568|18.3039|18.5648|1.451× [1.405, 1.471] tep|0.968× [0.936, 0.982] C|
|linear_search_miss|2048|36.4715|60.3334|54.2917|54.1892|36.0164|35.9077|36.0718|1.486× [1.427, 1.507] tep|0.985× [0.946, 0.999] C|
|linear_search_miss|4096|71.6623|119.0817|107.7924|107.8683|71.1281|71.3379|71.3057|1.505× [1.489, 1.521] tep|0.993× [0.983, 1.005] inconclusive|
|vec_borrowed|8192|9.5436|33.0408|10.2413|10.3207|8.2704|7.6591|7.5942|1.081× [1.063, 1.125] tep|0.796× [0.784, 0.805] Rust|
|vec_borrowed|16384|18.9838|66.1176|20.4905|20.5673|16.2868|15.2951|14.8668|1.083× [1.076, 1.101] tep|0.783× [0.780, 0.790] Rust|
|vec_borrowed|32768|37.9033|132.4360|40.9091|41.1432|32.3924|30.6765|29.6817|1.085× [1.069, 1.089] tep|0.783× [0.773, 0.805] Rust|
|vec_owned|8192|9.4971|32.7934|10.3082|10.2531|8.2483|7.6747|7.5737|1.080× [1.073, 1.093] tep|0.797× [0.791, 0.809] Rust|
|vec_owned|16384|19.0240|65.5840|20.6139|20.6226|16.3174|15.3254|14.9567|1.084× [1.065, 1.108] tep|0.786× [0.773, 0.801] Rust|
|vec_owned|32768|37.9948|131.1413|40.8844|41.1501|32.4156|30.6614|31.0843|1.083× [1.066, 1.099] tep|0.807× [0.784, 0.815] C|
|direct_call|32768|52.3983|52.3491|52.4137|52.3507|52.3916|34.9485|52.4156|0.999× [0.993, 1.006] inconclusive|0.667× [0.662, 0.671] C|
|direct_call|65536|105.1117|105.2763|105.2597|105.1346|104.7958|69.9566|104.9202|1.000× [0.990, 1.005] inconclusive|0.666× [0.660, 0.672] C|
|direct_call|131072|210.0108|209.8215|209.8013|209.8075|210.0623|139.7554|209.8615|0.999× [0.986, 1.007] inconclusive|0.665× [0.659, 0.671] C|
|indirect_call|32768|52.5172|52.8922|52.7167|52.6314|52.8501|35.0322|52.8395|1.002× [0.993, 1.011] inconclusive|0.667× [0.660, 0.673] C|
|indirect_call|65536|105.0194|105.5901|105.0691|105.0685|105.2906|69.8184|105.1566|1.000× [0.992, 1.008] inconclusive|0.665× [0.660, 0.671] C|
|indirect_call|131072|210.4193|210.3405|210.1220|210.4963|210.3125|140.0020|210.3257|1.000× [0.995, 1.010] inconclusive|0.665× [0.661, 0.674] C|
|generic_trait|32768|35.0503|35.0421|35.1172|35.0091|35.0504|43.5782|35.0103|0.999× [0.992, 1.002] inconclusive|0.999× [0.993, 1.004] inconclusive|
|generic_trait|65536|70.6652|70.4377|70.3696|70.1069|70.2683|87.4116|70.2277|0.992× [0.987, 1.005] inconclusive|0.994× [0.988, 1.006] inconclusive|
|generic_trait|131072|140.1567|140.4400|140.7982|140.5314|140.2322|174.5443|140.7434|1.003× [0.993, 1.009] inconclusive|1.001× [0.992, 1.007] inconclusive|
|closure|32768|35.0114|35.0997|35.0258|34.9976|35.0074|43.5790|35.0129|1.000× [0.990, 1.006] inconclusive|1.000× [0.994, 1.008] inconclusive|
|closure|65536|70.1885|70.1102|70.1164|70.1091|70.0634|87.1710|70.4395|0.999× [0.992, 1.009] inconclusive|0.998× [0.992, 1.004] inconclusive|
|closure|131072|140.0520|140.4111|140.3783|140.0433|140.0051|175.4020|140.6800|1.000× [0.993, 1.010] inconclusive|1.000× [0.992, 1.007] inconclusive|
|enum_match|8192|16.6079|16.5856|16.6625|16.6217|14.4770|12.3290|14.7654|1.001× [0.989, 1.018] inconclusive|0.742× [0.733, 0.750] C|
|enum_match|16384|33.1612|33.1244|33.1018|33.1487|28.8326|24.6212|29.3935|1.000× [0.986, 1.009] inconclusive|0.742× [0.733, 0.753] C|
|enum_match|32768|66.4633|66.3109|66.2539|66.3144|57.6502|49.2604|58.7604|0.998× [0.963, 1.010] inconclusive|0.741× [0.715, 0.754] C|
|sqlite_insert_sum|64|133.2758|124.4457|129.9028|118.4029|124.8022|120.3197|131.6349|0.888× [0.755, 1.117] inconclusive|0.903× [0.735, 1.106] inconclusive|
|sqlite_insert_sum|128|110.0573|113.5441|112.6160|110.8604|111.1607|113.3462|111.6478|1.007× [0.915, 1.606] inconclusive|1.010× [0.918, 1.188] inconclusive|
|sqlite_insert_sum|256|210.5217|223.8632|211.6015|219.2730|214.8420|208.5093|210.0107|1.042× [0.733, 1.519] inconclusive|0.990× [0.727, 1.371] inconclusive|

### portable · C

tep 0 · C 3 · Rust 3 · inconclusive 0 · unavailable 0

|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|simd_u32x4|4096|10.0337|10.1027|10.1116|10.1107|10.0007|9.9863|4.3701|1.008× [1.001, 1.018] tep|0.436× [0.432, 0.440] Rust|
|simd_u32x4|8192|20.0063|20.2776|20.2960|20.2563|20.0089|19.9559|8.7231|1.012× [1.008, 1.016] tep|0.436× [0.434, 0.438] Rust|
|simd_u32x4|16384|40.0703|40.5883|40.6194|40.5999|40.0266|40.0476|17.4489|1.013× [1.004, 1.019] tep|0.435× [0.433, 0.441] Rust|
|matrix_transposed|16|1.5748|2.9569|1.6056|1.6142|1.3188|1.3141|1.3321|1.025× [1.003, 1.058] tep|0.834× [0.818, 0.854] C|
|matrix_transposed|32|9.5973|15.7370|10.2729|10.2978|9.1889|9.3053|9.2834|1.073× [1.059, 1.124] tep|0.957× [0.948, 0.975] C|
|matrix_transposed|64|78.2716|104.7088|82.5605|82.5620|77.8053|77.2408|78.4749|1.055× [1.040, 1.069] tep|0.987× [0.976, 0.996] C|

### native · A

tep 5 · C 91 · Rust 44 · inconclusive 19 · unavailable 0

|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|stable_filter|8192|8.8947|51.7933|31.0888|31.0152|5.4202|8.7382|5.3889|3.487× [3.434, 3.528] tep|0.606× [0.597, 0.617] Rust|
|stable_filter|16384|18.4495|103.3191|62.7591|62.6536|11.4505|17.4921|11.3724|3.396× [3.356, 3.432] tep|0.616× [0.609, 0.622] Rust|
|stable_filter|32768|36.7938|207.0493|125.6492|125.8020|22.8343|34.9944|22.6830|3.419× [3.371, 3.473] tep|0.616× [0.608, 0.624] Rust|
|allocate_32b|1024|6.3036|13.9787|6.3008|6.3046|5.2850|5.2862|7.4813|1.000× [0.992, 1.015] inconclusive|0.838× [0.829, 0.849] C|
|allocate_32b|2048|12.3047|27.9310|12.6448|12.6617|10.6909|10.6982|14.9989|1.029× [1.015, 1.044] tep|0.869× [0.854, 0.879] C|
|allocate_32b|4096|24.3483|55.9722|25.3608|25.4017|21.3727|21.3463|30.2273|1.043× [1.028, 1.053] tep|0.877× [0.867, 0.886] C|
|allocate_256kib|512|9.4502|11.8172|8.8925|8.8459|8.1866|8.1747|9.1319|0.936× [0.902, 0.968] dev2|0.865× [0.829, 0.891] C|
|allocate_256kib|1024|19.2659|23.7578|17.6624|17.7428|16.4338|16.2514|18.2751|0.921× [0.890, 0.947] dev2|0.844× [0.818, 0.867] C|
|allocate_256kib|2048|38.5601|48.1748|35.6263|35.6812|32.9377|32.7686|36.9625|0.925× [0.889, 0.955] dev2|0.850× [0.817, 0.873] C|
|byte_reallocation|16384|15.5180|62.1724|15.5461|15.5512|7.7879|9.5902|9.9460|1.002× [0.994, 1.011] inconclusive|0.502× [0.498, 0.506] C|
|byte_reallocation|32768|30.8616|124.7790|30.8433|30.8478|15.4434|19.0613|19.8809|1.000× [0.988, 1.009] inconclusive|0.500× [0.495, 0.503] C|
|byte_reallocation|65536|61.4359|251.8440|61.4484|61.5527|30.7253|37.8611|44.0887|1.002× [0.993, 1.008] inconclusive|0.500× [0.496, 0.503] C|
|arena_slots|1024|15.9781|15.9041|15.9134|15.9117|1.5227|3.2172|1.6678|0.996× [0.991, 1.006] inconclusive|0.095× [0.095, 0.096] C|
|arena_slots|2048|31.8454|31.7958|31.7753|31.7333|3.0302|6.4203|3.3241|0.996× [0.985, 1.004] inconclusive|0.095× [0.094, 0.096] C|
|arena_slots|4096|63.5149|63.5818|63.3643|63.3830|6.3125|12.8823|8.3702|0.998× [0.993, 1.002] inconclusive|0.099× [0.099, 0.100] C|
|memory_copy|65536|11.1707|11.1500|11.1432|11.1580|11.4213|11.3383|11.3475|0.999× [0.990, 1.010] inconclusive|1.015× [1.007, 1.033] tep|
|memory_copy|131072|21.8742|21.9188|21.9147|21.8411|22.4247|22.6020|22.4418|0.998× [0.989, 1.005] inconclusive|1.025× [1.018, 1.046] tep|
|memory_copy|262144|132.3291|132.2900|132.2939|133.0998|132.0771|132.3729|132.1705|1.006× [0.994, 1.027] inconclusive|0.998× [0.985, 1.016] inconclusive|
|memory_fill|65536|8.5284|8.5512|8.5596|8.5562|8.5904|8.5911|8.5751|1.003× [0.995, 1.012] inconclusive|1.005× [0.995, 1.011] inconclusive|
|memory_fill|131072|16.9956|17.0063|16.9931|16.9908|17.0395|17.0211|17.0243|1.000× [0.992, 1.008] inconclusive|1.002× [0.995, 1.009] inconclusive|
|memory_fill|262144|33.8799|33.8475|33.8961|33.8805|33.8570|33.9220|33.9199|1.000× [0.992, 1.008] inconclusive|0.999× [0.990, 1.008] inconclusive|
|heap_churn|512|7.2164|17.1097|8.7270|8.7981|5.1552|5.1173|7.9730|1.219× [1.191, 1.247] tep|0.709× [0.689, 0.730] C|
|heap_churn|1024|32.6344|49.7804|35.4372|35.3491|27.8252|27.4109|32.6981|1.083× [1.075, 1.095] tep|0.840× [0.831, 0.850] C|
|heap_churn|2048|70.6929|100.7505|74.2046|74.1510|61.1926|60.3191|70.5648|1.049× [1.036, 1.061] tep|0.853× [0.845, 0.864] C|
|vec_growth|8192|9.4472|30.8888|10.3826|10.3916|7.9566|7.7290|7.7200|1.100× [1.069, 1.111] tep|0.817× [0.792, 0.850] Rust|
|vec_growth|16384|18.8199|61.4932|20.5858|20.5695|15.8756|15.1626|15.2291|1.093× [1.069, 1.112] tep|0.806× [0.787, 0.820] C|
|vec_growth|32768|37.3072|122.7721|41.0111|41.0014|30.2991|30.0323|30.1283|1.099× [1.088, 1.113] tep|0.805× [0.795, 0.818] C|
|hashmap_lookup|1024|12.0147|25.1819|11.7564|11.7411|5.2648|5.1082|18.7664|0.977× [0.955, 0.992] dev2|0.425× [0.416, 0.435] C|
|hashmap_lookup|2048|32.4837|57.2506|28.3210|28.5280|13.6004|12.4865|38.2895|0.878× [0.847, 0.905] dev2|0.384× [0.375, 0.393] C|
|hashmap_lookup|4096|82.1496|125.7614|72.6223|72.5031|48.8502|37.1098|77.3346|0.883× [0.860, 0.920] dev2|0.452× [0.442, 0.464] C|
|hashmap_remove|1024|15.8762|28.5126|16.1216|15.8749|5.3183|5.0893|21.4163|1.000× [0.977, 1.016] inconclusive|0.321× [0.311, 0.328] C|
|hashmap_remove|2048|46.8893|66.4858|47.0761|47.1969|12.5910|14.1358|42.8734|1.007× [0.983, 1.023] inconclusive|0.269× [0.262, 0.275] C|
|hashmap_remove|4096|114.3186|151.6308|114.6584|115.1949|34.3087|51.7951|86.3399|1.008× [0.995, 1.023] inconclusive|0.300× [0.293, 0.309] C|
|hashset|1024|10.2128|24.1912|9.8011|9.8449|7.3593|8.0875|25.5994|0.964× [0.929, 0.990] dev2|0.721× [0.699, 0.737] C|
|hashset|2048|36.4962|59.8907|33.7167|34.2739|21.9559|36.9318|51.1344|0.939× [0.890, 1.003] inconclusive|0.602× [0.576, 0.664] C|
|hashset|4096|112.0058|160.7097|109.5282|108.4620|93.0941|102.1255|103.1422|0.968× [0.948, 0.999] dev2|0.831× [0.811, 0.865] C|
|treemap|512|45.4649|52.9528|47.5159|47.2880|62.0972|60.9556|23.9585|1.040× [1.025, 1.066] tep|0.527× [0.518, 0.539] Rust|
|treemap|1024|110.2403|125.7207|117.0225|115.7470|138.0292|134.5873|71.7586|1.050× [1.030, 1.076] tep|0.651× [0.640, 0.664] Rust|
|treemap|2048|259.0840|277.3325|265.2690|266.1440|297.4290|287.6477|159.2375|1.027× [1.016, 1.038] tep|0.615× [0.605, 0.623] Rust|
|treeset|512|54.1609|54.7651|52.8561|52.6280|90.4740|88.9447|30.4655|0.972× [0.952, 0.991] dev2|0.562× [0.541, 0.598] Rust|
|treeset|1024|130.6880|129.3654|124.6907|124.6665|202.6707|195.6470|87.5127|0.954× [0.932, 0.977] dev2|0.670× [0.654, 0.686] Rust|
|treeset|2048|290.8245|292.0775|277.2303|277.0217|504.2260|457.5380|211.3777|0.953× [0.932, 0.975] dev2|0.727× [0.712, 0.741] Rust|
|deque|2048|10.4584|20.4939|10.6668|10.6292|2.2606|2.5014|5.1069|1.016× [0.986, 1.040] inconclusive|0.216× [0.210, 0.220] C|
|deque|4096|21.7070|42.4130|22.2474|22.4409|4.4861|4.9664|10.2112|1.034× [1.015, 1.052] tep|0.207× [0.204, 0.210] C|
|deque|8192|45.5535|81.9050|46.5376|46.3715|8.9427|9.8998|20.2952|1.018× [0.993, 1.042] inconclusive|0.196× [0.192, 0.199] C|
|binary_heap|1024|47.7259|52.8571|55.0260|55.3354|23.9539|27.8710|21.1631|1.159× [1.127, 1.203] tep|0.443× [0.433, 0.457] Rust|
|binary_heap|2048|121.9719|132.8518|134.8876|135.2866|50.1430|94.6374|49.3783|1.109× [1.084, 1.131] tep|0.405× [0.397, 0.412] Rust|
|binary_heap|4096|267.9293|295.0227|298.6725|295.5372|97.4974|221.9935|113.2622|1.103× [1.075, 1.128] tep|0.364× [0.353, 0.373] C|
|sort_dedup|1024|16.9983|21.2741|18.3608|18.9946|34.0219|32.8906|8.7569|1.117× [1.059, 1.208] tep|0.515× [0.492, 0.544] Rust|
|sort_dedup|2048|78.8211|84.5806|83.3505|84.2853|84.1837|80.7333|17.5034|1.069× [1.012, 1.140] tep|0.222× [0.213, 0.237] Rust|
|sort_dedup|4096|190.2983|208.8230|202.2088|203.4882|187.6035|179.1468|37.3188|1.069× [1.042, 1.111] tep|0.196× [0.192, 0.200] Rust|
|dynamic_trait|32768|43.7177|43.6130|43.6589|43.6456|43.6219|43.6095|43.6315|0.998× [0.989, 1.009] inconclusive|0.998× [0.990, 1.001] inconclusive|
|dynamic_trait|65536|87.6775|87.2194|87.2241|87.1853|87.1723|87.2964|87.1933|0.994× [0.991, 1.009] inconclusive|0.994× [0.988, 1.007] inconclusive|
|dynamic_trait|131072|175.1107|174.3903|174.8150|174.3827|174.3530|174.3748|174.6718|0.996× [0.985, 1.006] inconclusive|0.996× [0.983, 1.006] inconclusive|
|iterator_fused|8192|8.7840|8.7843|8.7751|8.7614|8.7745|8.4818|8.0103|0.997× [0.981, 1.006] inconclusive|0.912× [0.899, 0.922] Rust|
|iterator_fused|16384|17.5321|17.5424|17.5401|17.5351|16.9865|17.0423|16.0637|1.000× [0.987, 1.010] inconclusive|0.916× [0.901, 0.927] Rust|
|iterator_fused|32768|35.1039|35.0980|35.1132|35.0771|33.6001|34.0422|31.9644|0.999× [0.980, 1.013] inconclusive|0.911× [0.895, 0.925] Rust|
|iterator_stored|8192|13.6032|13.6140|13.6011|13.6031|8.3527|8.4688|183.2183|1.000× [0.988, 1.020] inconclusive|0.614× [0.597, 0.640] C|
|iterator_stored|16384|27.1946|27.1590|27.2139|27.1903|16.7636|17.0192|367.7670|1.000× [0.983, 1.009] inconclusive|0.616× [0.600, 0.633] C|
|iterator_stored|32768|54.3880|54.4266|54.4133|54.4021|33.6505|34.2803|734.3760|1.000× [0.991, 1.003] inconclusive|0.619× [0.596, 0.630] C|
|option_result|8192|11.0712|10.5463|11.7936|11.7107|9.2307|8.9217|8.9938|1.058× [1.040, 1.072] tep|0.806× [0.794, 0.819] C|
|option_result|16384|22.4903|21.9554|23.8147|23.7193|18.4380|17.9736|18.2275|1.055× [1.037, 1.075] tep|0.799× [0.780, 0.819] C|
|option_result|32768|45.0544|42.2597|47.4300|47.4697|36.7261|35.9936|36.5190|1.054× [1.030, 1.082] tep|0.799× [0.782, 0.818] C|
|box_drop|1024|18.8103|23.3967|18.3579|18.4505|13.1458|13.1159|18.2249|0.981× [0.956, 1.009] inconclusive|0.697× [0.681, 0.719] C|
|box_drop|2048|38.0932|47.5844|37.7519|37.5716|26.2567|26.4235|37.2121|0.986× [0.962, 1.009] inconclusive|0.689× [0.677, 0.710] C|
|box_drop|4096|80.4969|101.7506|80.6893|80.7903|56.4224|56.0831|78.5067|1.004× [0.978, 1.030] inconclusive|0.697× [0.677, 0.715] C|
|string_build|1024|5.3375|6.5170|4.8797|4.8697|1.9445|2.5672|3.8358|0.912× [0.899, 0.926] dev2|0.364× [0.359, 0.379] C|
|string_build|2048|10.2584|12.7043|9.4766|9.4391|3.7514|4.9506|7.4977|0.920× [0.903, 0.929] dev2|0.366× [0.357, 0.376] C|
|string_build|4096|20.0533|25.2616|18.6291|18.6589|7.3686|9.5184|14.7624|0.930× [0.917, 0.942] dev2|0.367× [0.361, 0.375] C|
|string_find|1024|3.8169|16.2365|3.5773|3.5989|0.9522|0.9449|4.1048|0.943× [0.928, 0.960] dev2|0.248× [0.244, 0.253] C|
|string_find|2048|7.3892|32.2676|6.9376|6.8839|1.7831|1.6417|8.0083|0.932× [0.926, 0.946] dev2|0.222× [0.220, 0.230] C|
|string_find|4096|14.4859|64.2389|13.5020|13.4671|3.3702|3.2297|15.8129|0.930× [0.923, 0.942] dev2|0.223× [0.214, 0.231] C|
|string_split|1024|6.7305|21.9316|6.5176|6.5234|6.5656|6.4256|11.5050|0.969× [0.958, 0.984] dev2|0.955× [0.943, 0.969] C|
|string_split|2048|13.0285|43.4765|12.6056|12.6558|13.0103|12.5944|22.8195|0.971× [0.958, 0.989] dev2|0.967× [0.956, 0.984] C|
|string_split|4096|25.5322|86.4915|24.6723|24.6548|26.1811|25.1643|45.2838|0.966× [0.960, 0.976] dev2|0.986× [0.981, 1.002] inconclusive|
|string_replace|1024|11.4623|31.5750|11.3300|11.4817|7.8646|8.7007|12.4003|1.002× [0.981, 1.016] inconclusive|0.686× [0.672, 0.706] C|
|string_replace|2048|22.3615|62.3634|22.2301|22.1652|15.4455|16.9874|24.5024|0.991× [0.983, 1.001] inconclusive|0.691× [0.682, 0.727] C|
|string_replace|4096|53.6536|132.9207|54.3068|54.4837|30.6248|33.7918|48.7729|1.015× [0.984, 1.037] inconclusive|0.571× [0.558, 0.586] C|
|utf8_validate|1024|14.3167|39.8397|11.2791|11.2219|5.4833|4.6449|8.0023|0.784× [0.773, 0.804] dev2|0.324× [0.320, 0.336] C|
|utf8_validate|2048|28.3496|78.9506|22.5595|22.6072|10.9813|9.2096|16.1447|0.797× [0.773, 0.822] dev2|0.325× [0.317, 0.337] C|
|utf8_validate|4096|55.5759|157.3387|44.8409|44.7987|21.7055|18.4407|32.3199|0.806× [0.786, 0.823] dev2|0.332× [0.322, 0.353] C|
|format_interpolate|256|11.5546|11.5822|11.5969|11.6383|13.3832|13.4214|12.8351|1.007× [0.978, 1.032] inconclusive|1.111× [1.062, 1.153] tep|
|format_interpolate|512|23.0892|23.1359|22.9692|22.9832|26.7943|26.7995|25.4004|0.995× [0.976, 1.032] inconclusive|1.100× [1.065, 1.150] tep|
|format_interpolate|1024|45.4189|45.6624|45.4213|45.6791|52.8928|53.7403|49.7467|1.006× [0.985, 1.036] inconclusive|1.095× [1.066, 1.144] tep|
|integer_parse|2048|11.1331|11.1281|11.2129|11.1380|22.9599|22.5054|9.1985|1.000× [0.990, 1.011] inconclusive|0.826× [0.814, 0.835] Rust|
|integer_parse|4096|22.2527|22.2573|22.2815|22.2352|45.6798|44.7441|18.4680|0.999× [0.986, 1.012] inconclusive|0.830× [0.822, 0.844] Rust|
|integer_parse|8192|44.4755|44.5520|44.6549|44.5323|91.7608|89.3477|36.7792|1.001× [0.996, 1.020] inconclusive|0.827× [0.824, 0.839] Rust|
|float_parse|256|15.7162|17.4942|15.9535|15.9465|10.7827|10.7658|2.9532|1.015× [1.001, 1.031] tep|0.188× [0.185, 0.190] Rust|
|float_parse|512|31.1875|35.1144|31.9629|31.8332|21.5333|21.6202|5.8570|1.021× [1.005, 1.037] tep|0.188× [0.185, 0.190] Rust|
|float_parse|1024|62.2374|69.8127|63.4256|63.9326|43.1836|43.1821|11.6464|1.027× [1.008, 1.046] tep|0.187× [0.185, 0.190] Rust|
|json_roundtrip|128|23.1766|29.0344|24.6947|24.7442|7.8325|7.6994|4.2825|1.068× [1.054, 1.099] tep|0.185× [0.181, 0.191] Rust|
|json_roundtrip|256|45.4545|57.5959|48.7196|48.6611|15.6195|15.5169|8.2066|1.071× [1.051, 1.082] tep|0.181× [0.175, 0.187] Rust|
|json_roundtrip|512|88.4525|112.2951|94.5228|94.4313|30.2924|29.8763|16.1926|1.068× [1.046, 1.084] tep|0.183× [0.176, 0.188] Rust|
|csv_roundtrip|128|35.8830|37.8131|37.7365|37.7595|12.5502|11.9317|20.6526|1.052× [1.035, 1.067] tep|0.333× [0.328, 0.342] C|
|csv_roundtrip|256|74.9976|79.2999|78.9268|79.2595|24.3518|24.0055|39.4021|1.057× [1.031, 1.075] tep|0.320× [0.305, 0.331] C|
|csv_roundtrip|512|144.6573|152.4160|151.5860|152.7992|48.9359|46.4556|76.7061|1.056× [1.039, 1.077] tep|0.321× [0.315, 0.330] C|
|thread_spawn_join|2|24.0266|24.4642|24.4530|24.5797|22.7774|22.9557|25.2401|1.023× [0.938, 1.083] inconclusive|0.948× [0.875, 1.029] inconclusive|
|thread_spawn_join|4|47.6246|49.1243|48.4801|48.4953|44.2717|44.2635|48.7236|1.018× [0.945, 1.100] inconclusive|0.929× [0.865, 0.966] C|
|thread_spawn_join|8|97.9676|96.3927|95.9221|97.2927|91.1928|90.8967|100.6217|0.993× [0.911, 1.079] inconclusive|0.928× [0.862, 0.992] C|
|mutex|2048|56.4008|54.6838|55.2987|54.8890|10.6362|10.6277|39.8969|0.973× [0.805, 1.217] inconclusive|0.188× [0.158, 0.236] C|
|mutex|4096|113.5058|111.7487|121.8608|108.1092|23.2451|21.4141|83.0709|0.952× [0.607, 1.576] inconclusive|0.189× [0.122, 0.321] C|
|mutex|8192|239.9083|238.6747|228.5027|235.5315|49.7249|48.4108|186.7155|0.982× [0.621, 1.777] inconclusive|0.202× [0.120, 0.321] C|
|rwlock|1024|163.5608|162.6330|162.2830|159.7308|120.5815|120.3765|53.5636|0.977× [0.841, 1.083] inconclusive|0.327× [0.281, 0.378] Rust|
|rwlock|2048|319.4200|317.6542|311.4045|321.7805|240.4913|234.1095|105.7259|1.007× [0.909, 1.169] inconclusive|0.331× [0.302, 0.376] Rust|
|rwlock|4096|400.6910|359.6160|389.7545|366.0985|279.1550|280.3885|130.2643|0.914× [0.710, 1.462] inconclusive|0.325× [0.243, 0.430] Rust|
|atomic_two_threads|4096|185.1542|192.5775|183.3202|178.4470|143.7012|139.2623|98.3050|0.964× [0.783, 1.296] inconclusive|0.531× [0.429, 0.639] Rust|
|atomic_two_threads|8192|353.6510|373.5425|371.3485|373.7088|242.7925|252.4050|182.9705|1.057× [0.819, 1.208] inconclusive|0.517× [0.423, 0.609] Rust|
|atomic_two_threads|16384|760.6530|775.3465|750.6970|729.7155|478.0785|530.2475|342.5960|0.959× [0.822, 1.150] inconclusive|0.450× [0.387, 0.551] Rust|
|bounded_channel|512|128.5308|118.6867|129.7906|130.0205|97.7391|101.7666|40.1944|1.012× [0.866, 1.266] inconclusive|0.313× [0.285, 0.359] Rust|
|bounded_channel|1024|266.2043|252.0730|265.7080|265.1135|193.6485|210.6248|56.5469|0.996× [0.800, 1.206] inconclusive|0.212× [0.184, 0.256] Rust|
|bounded_channel|2048|555.4570|473.2610|484.7460|485.9905|394.4525|431.5990|104.4694|0.875× [0.692, 1.091] inconclusive|0.188× [0.130, 0.234] Rust|
|thread_pool|64|86.8741|87.4574|85.9940|86.7800|17.0762|16.9822|17.2160|0.999× [0.963, 1.035] inconclusive|0.195× [0.190, 0.203] C|
|thread_pool|128|157.5753|157.1862|156.4883|158.9630|17.3290|17.1032|17.2114|1.009× [0.964, 1.042] inconclusive|0.109× [0.103, 0.113] C|
|thread_pool|256|296.0970|297.4287|294.5478|296.5322|16.9951|16.9870|18.5844|1.001× [0.966, 1.039] inconclusive|0.057× [0.055, 0.060] C|
|parallel_sum_1|65536|128.6446|318.5437|136.7495|138.4726|81.8432|74.4975|89.2107|1.076× [1.048, 1.113] tep|0.579× [0.527, 0.623] C|
|parallel_sum_1|131072|250.8082|612.2655|265.3915|266.4180|168.3640|162.5935|185.1340|1.062× [1.017, 1.144] tep|0.648× [0.516, 0.704] C|
|parallel_sum_1|262144|510.1715|1261.3580|545.1915|532.9290|312.1990|297.8675|336.5385|1.045× [0.912, 1.238] inconclusive|0.584× [0.483, 0.646] C|
|parallel_sum_2|65536|103.1869|290.4435|112.4306|111.5627|74.9306|66.1843|77.1315|1.081× [1.051, 1.108] tep|0.641× [0.626, 0.653] C|
|parallel_sum_2|131072|178.1610|574.9845|196.4478|195.6685|138.5377|116.0120|136.9885|1.098× [1.046, 1.151] tep|0.651× [0.619, 0.718] C|
|parallel_sum_2|262144|328.1825|1099.0120|365.6460|370.0625|250.0617|213.1032|259.9558|1.128× [1.081, 1.179] tep|0.649× [0.625, 0.671] C|
|parallel_sum_4|65536|119.3152|314.2600|127.2292|127.6574|79.1185|70.0105|82.5072|1.070× [1.017, 1.123] tep|0.587× [0.561, 0.609] C|
|parallel_sum_4|131072|185.3532|582.9925|201.0462|201.3265|132.9350|112.8356|137.5963|1.086× [1.045, 1.159] tep|0.609× [0.579, 0.636] C|
|parallel_sum_4|262144|316.2670|1097.0815|358.6600|356.4200|233.2800|202.0157|240.7750|1.127× [1.057, 1.196] tep|0.639× [0.589, 0.657] C|
|parallel_sort_2|2048|84.4205|91.9966|86.5480|86.6421|42.3642|45.7085|31.5858|1.026× [1.005, 1.051] tep|0.374× [0.363, 0.391] Rust|
|parallel_sort_2|4096|143.3955|160.6453|149.8730|149.8250|71.3455|77.1547|46.6882|1.045× [1.031, 1.057] tep|0.326× [0.317, 0.338] Rust|
|parallel_sort_2|8192|270.5910|307.2702|281.6972|282.5325|134.5043|150.1775|79.8019|1.044× [1.025, 1.071] tep|0.295× [0.287, 0.305] Rust|
|async_spawn_yield|128|112.8731|108.0252|108.9949|111.5816|0.9458|0.9297|21.4824|0.989× [0.795, 1.220] inconclusive|0.008× [0.007, 0.010] C|
|async_spawn_yield|256|207.3559|217.2620|198.4566|206.8637|1.8839|1.7118|40.5198|0.998× [0.784, 1.200] inconclusive|0.008× [0.007, 0.010] C|
|async_spawn_yield|512|418.2430|430.8855|402.6460|417.5655|3.6738|3.6070|85.5884|0.998× [0.860, 1.212] inconclusive|0.009× [0.007, 0.010] C|
|cancel_child|512|125.5412|128.9454|125.1195|139.6242|17.6971|15.3974|17.9240|1.112× [0.635, 1.591] inconclusive|0.123× [0.078, 0.184] C|
|cancel_child|1024|223.1130|224.3500|222.2645|223.3865|15.8995|15.1193|21.4739|1.001× [0.844, 1.307] inconclusive|0.068× [0.056, 0.085] C|
|cancel_child|2048|423.0095|421.4190|409.1060|416.8845|18.2781|16.6339|27.3693|0.986× [0.876, 1.163] inconclusive|0.039× [0.034, 0.044] C|
|buffered_lines|512|101.5939|201.9860|108.3107|106.9069|55.2441|55.2064|69.4281|1.052× [0.914, 1.229] inconclusive|0.543× [0.458, 0.654] C|
|buffered_lines|1024|181.2826|381.6290|193.2796|197.2930|81.4224|82.6029|108.0038|1.088× [0.948, 1.228] inconclusive|0.449× [0.391, 0.520] C|
|buffered_lines|2048|287.0557|624.5560|288.1015|312.6477|111.6097|112.3047|159.2845|1.089× [0.722, 1.518] inconclusive|0.389× [0.272, 0.563] C|
|file_roundtrip|32768|73.2470|297.0935|109.4855|110.0273|57.4464|64.2441|50.7669|1.502× [1.017, 2.361] tep|0.693× [0.483, 1.108] inconclusive|
|file_roundtrip|65536|76.7027|381.5880|134.8300|126.1970|56.9535|72.2086|45.5249|1.645× [1.159, 2.822] tep|0.594× [0.387, 0.957] Rust|
|file_roundtrip|131072|148.0324|835.9835|279.2075|299.8173|101.3090|125.7498|61.8476|2.025× [1.537, 2.549] tep|0.418× [0.333, 0.582] Rust|
|directory_roundtrip|4|87.7619|87.9849|94.9271|85.3661|81.5009|84.3299|94.1333|0.973× [0.545, 1.648] inconclusive|0.929× [0.535, 1.568] inconclusive|
|directory_roundtrip|8|192.7050|188.0575|174.4855|187.3303|178.8360|178.0413|186.6155|0.972× [0.768, 1.345] inconclusive|0.924× [0.703, 1.262] inconclusive|
|directory_roundtrip|16|362.4405|367.3595|354.6230|374.2200|350.7220|346.7090|375.0730|1.033× [0.857, 1.309] inconclusive|0.957× [0.764, 1.293] inconclusive|
|tcp_echo|8|63.6725|65.9596|61.9813|66.2514|64.3184|63.4314|62.7058|1.041× [0.735, 1.486] inconclusive|0.985× [0.645, 1.414] inconclusive|
|tcp_echo|16|111.5166|108.0044|112.3358|106.7853|106.8881|113.2141|111.6633|0.958× [0.728, 1.332] inconclusive|0.958× [0.729, 1.343] inconclusive|
|tcp_echo|32|187.6358|190.1267|185.2195|189.0460|185.7937|179.5343|187.3523|1.008× [0.803, 1.322] inconclusive|0.957× [0.719, 1.282] inconclusive|
|udp_echo|16|87.1207|89.6570|89.7081|87.7451|65.7024|67.6976|70.0890|1.007× [0.903, 1.129] inconclusive|0.754× [0.690, 0.837] C|
|udp_echo|32|152.6978|156.3622|150.9198|154.3120|115.6040|118.2323|116.0555|1.011× [0.810, 1.239] inconclusive|0.757× [0.590, 0.921] C|
|udp_echo|64|299.2990|311.7202|298.0213|311.1305|234.7347|227.0410|238.7953|1.040× [0.735, 1.308] inconclusive|0.759× [0.569, 0.998] C|
|process_status|1|529.2775|532.4230|554.5055|534.1850|519.1250|528.8050|523.6935|1.009× [0.840, 1.173] inconclusive|0.981× [0.826, 1.091] inconclusive|
|process_status|2|1181.6370|1173.7290|1204.7530|1098.8465|1200.9175|1142.2720|1217.2225|0.930× [0.781, 1.276] inconclusive|0.967× [0.757, 1.283] inconclusive|
|process_status|4|1810.0965|1911.1515|2000.7175|1710.0865|1873.7295|1811.6460|1808.6785|0.945× [0.470, 2.452] inconclusive|0.999× [0.402, 2.122] inconclusive|
|http_parse|32|28.0863|70.7646|25.9457|26.2083|4.0955|3.9836|6.6130|0.933× [0.893, 0.983] dev2|0.142× [0.135, 0.149] C|
|http_parse|64|56.5370|143.7457|54.1078|52.7382|8.3384|8.1276|13.6512|0.933× [0.902, 0.975] dev2|0.144× [0.138, 0.150] C|
|http_parse|128|169.4840|453.6800|161.7747|161.8335|25.5685|24.1662|37.9698|0.955× [0.737, 1.285] inconclusive|0.143× [0.111, 0.193] C|
|future_poll|512|142.6622|159.8450|142.8275|145.5687|1.4402|0.8746|26.4319|1.020× [0.524, 2.021] inconclusive|0.006× [0.003, 0.012] C|
|future_poll|1024|305.2417|309.4218|305.5208|323.6768|3.3526|1.8479|50.0792|1.060× [0.813, 1.377] inconclusive|0.006× [0.004, 0.008] C|
|future_poll|2048|540.7290|537.7215|529.9075|576.4115|5.6872|3.0041|88.3416|1.066× [0.779, 1.342] inconclusive|0.006× [0.004, 0.007] C|
|mutex_two_threads|1024|132.8260|138.4875|98.5965|100.0985|100.9132|109.0305|84.9860|0.754× [0.604, 1.272] inconclusive|0.640× [0.541, 0.683] Rust|
|mutex_two_threads|2048|299.5035|302.9028|303.2197|312.7085|174.3235|166.5793|150.2593|1.044× [0.913, 1.106] inconclusive|0.502× [0.443, 0.573] Rust|
|mutex_two_threads|4096|647.8045|646.9090|651.5815|653.0620|366.0815|376.0760|295.0560|1.008× [0.915, 1.099] inconclusive|0.455× [0.370, 0.529] Rust|

### native · B

tep 10 · C 42 · Rust 14 · inconclusive 27 · unavailable 0

|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|integer_mix|8192|13.0635|13.0750|13.0829|13.1105|13.0270|13.0793|13.1114|1.004× [0.986, 1.006] inconclusive|0.997× [0.984, 1.005] inconclusive|
|integer_mix|16384|26.1625|26.1784|26.1698|26.1453|26.1423|26.1466|26.1431|0.999× [0.993, 1.003] inconclusive|0.999× [0.992, 1.002] inconclusive|
|integer_mix|32768|52.4101|52.3471|52.4426|52.3340|52.3996|52.3669|52.3048|0.999× [0.992, 1.008] inconclusive|0.998× [0.992, 1.007] inconclusive|
|float_recurrence|4096|9.7726|9.7695|9.7774|9.7699|9.7706|9.7745|9.7804|1.000× [0.993, 1.008] inconclusive|1.000× [0.992, 1.007] inconclusive|
|float_recurrence|8192|19.5903|19.6175|19.6424|19.5885|19.6023|19.5819|19.5892|1.000× [0.989, 1.002] inconclusive|1.000× [0.995, 1.003] inconclusive|
|float_recurrence|16384|39.2274|39.2601|39.2773|39.2620|39.2589|39.2368|39.2051|1.001× [0.992, 1.014] inconclusive|0.999× [0.991, 1.009] inconclusive|
|vector_add|4096|4.0929|31.3405|8.8877|8.8807|4.6575|6.6769|4.6664|2.170× [2.132, 2.193] tep|1.138× [1.126, 1.145] tep|
|vector_add|8192|8.8484|62.9355|18.0905|18.1247|9.6432|13.5275|9.6690|2.048× [2.027, 2.076] tep|1.090× [1.077, 1.101] tep|
|vector_add|16384|17.5812|125.3470|35.9620|35.8901|19.0997|26.7413|19.1414|2.041× [2.027, 2.066] tep|1.086× [1.078, 1.096] tep|
|dot_product|4096|3.5524|30.6120|8.2219|8.2348|4.0180|6.0499|4.0250|2.318× [2.280, 2.330] tep|1.131× [1.118, 1.138] tep|
|dot_product|8192|7.2268|61.2196|16.4176|16.3258|8.0515|11.6754|8.0294|2.259× [2.235, 2.284] tep|1.111× [1.101, 1.115] tep|
|dot_product|16384|14.4697|122.3161|32.8157|32.8991|16.0295|23.6391|16.0261|2.274× [2.237, 2.286] tep|1.108× [1.098, 1.117] tep|
|matrix_multiply|16|1.4808|5.2140|3.7449|3.6044|1.4968|1.9836|2.2020|2.434× [2.282, 2.597] tep|1.011× [0.994, 1.030] inconclusive|
|matrix_multiply|32|9.7024|37.5099|27.8257|27.8642|9.8133|14.4925|18.1902|2.872× [2.841, 2.913] tep|1.011× [1.003, 1.023] tep|
|matrix_multiply|64|81.3552|260.6495|217.4748|216.3893|81.1169|113.6192|141.5045|2.660× [2.635, 2.674] tep|0.997× [0.989, 1.010] inconclusive|
|integer_reduction|32768|3.3257|17.4543|17.6609|17.6797|4.8159|15.8867|4.7556|5.316× [5.264, 5.375] tep|1.430× [1.381, 1.495] tep|
|integer_reduction|65536|6.8431|34.9157|35.8201|35.8987|9.5496|31.6818|9.4127|5.246× [5.137, 5.386] tep|1.376× [1.344, 1.438] tep|
|integer_reduction|131072|13.4859|69.8570|71.3952|72.8019|19.0882|63.4059|18.8868|5.398× [5.160, 5.548] tep|1.400× [1.380, 1.479] tep|
|midpoint_integral|8192|9.8752|9.9008|9.9440|9.9170|9.9721|8.7301|9.9230|1.004× [0.991, 1.017] inconclusive|0.884× [0.876, 0.890] C|
|midpoint_integral|16384|19.8832|19.9234|19.9269|19.9511|20.0277|17.4484|19.8901|1.003× [0.989, 1.024] inconclusive|0.878× [0.868, 0.888] C|
|midpoint_integral|32768|39.6385|39.6687|39.6170|39.5480|39.7125|34.9158|39.6950|0.998× [0.989, 1.008] inconclusive|0.881× [0.874, 0.888] C|
|polynomial|8192|9.0807|9.8241|9.8119|9.8067|9.0560|9.0987|9.0894|1.080× [1.072, 1.088] tep|0.997× [0.992, 1.005] inconclusive|
|polynomial|16384|18.1384|19.5740|19.4925|19.5045|18.0772|18.1820|18.1603|1.075× [1.066, 1.082] tep|0.997× [0.986, 1.002] inconclusive|
|polynomial|32768|36.2555|39.0784|39.0842|38.9822|36.2470|36.2563|36.3286|1.075× [1.068, 1.084] tep|1.000× [0.994, 1.009] inconclusive|
|mandelbrot|16|7.9127|7.9081|7.9161|7.9364|7.9589|7.8212|7.9234|1.003× [0.991, 1.011] inconclusive|0.988× [0.979, 0.997] C|
|mandelbrot|32|31.5798|31.4945|31.5485|31.5255|31.6170|31.1943|31.5861|0.998× [0.988, 1.008] inconclusive|0.988× [0.974, 0.997] C|
|mandelbrot|64|128.4495|127.5757|127.5969|127.4709|127.8211|128.4390|127.4870|0.992× [0.986, 0.999] dev2|0.993× [0.987, 1.001] inconclusive|
|harmonic_oscillator|4096|15.1586|15.0787|15.1700|15.0916|15.0733|15.1492|15.1423|0.996× [0.993, 1.006] inconclusive|0.994× [0.992, 1.006] inconclusive|
|harmonic_oscillator|8192|30.4808|30.4820|30.4644|30.4811|30.4374|30.4454|30.4021|1.000× [0.994, 1.010] inconclusive|0.997× [0.990, 1.008] inconclusive|
|harmonic_oscillator|16384|61.0594|61.0326|61.0505|61.0954|60.9974|61.1728|60.9928|1.001× [0.991, 1.015] inconclusive|0.999× [0.983, 1.007] inconclusive|
|heapsort|1024|30.3153|33.5855|37.8282|37.5537|19.4882|31.6652|19.4723|1.239× [1.187, 1.289] tep|0.642× [0.620, 0.657] Rust|
|heapsort|2048|96.1486|104.5201|105.5693|105.2761|46.0590|94.5426|46.2547|1.095× [1.082, 1.107] tep|0.479× [0.471, 0.490] C|
|heapsort|4096|228.6718|244.5530|235.4048|235.2622|107.7214|226.4220|106.8042|1.029× [1.017, 1.044] tep|0.467× [0.460, 0.474] Rust|
|binary_search|4096|1.1840|13.9669|2.9098|2.9059|1.0630|1.2387|1.2083|2.454× [2.423, 2.494] tep|0.898× [0.888, 0.907] C|
|binary_search|8192|2.3383|27.2091|6.5991|6.5804|2.2149|2.4057|2.3728|2.814× [2.785, 2.836] tep|0.947× [0.938, 0.956] C|
|binary_search|16384|3.9826|53.7180|12.9555|12.9992|3.8223|4.1112|4.0263|3.264× [3.212, 3.293] tep|0.960× [0.949, 0.970] C|
|linear_search|1024|14.0675|23.7203|20.9637|20.9897|14.0518|6.4385|14.0672|1.492× [1.476, 1.507] tep|0.458× [0.447, 0.474] C|
|linear_search|2048|27.2621|46.6623|41.1609|41.1876|27.2207|11.7587|27.1823|1.511× [1.499, 1.530] tep|0.431× [0.424, 0.445] C|
|linear_search|4096|56.0282|96.0637|85.0531|85.0487|55.9921|23.1205|56.1302|1.518× [1.505, 1.524] tep|0.413× [0.402, 0.422] C|
|breadth_first|2048|8.3148|23.1043|9.8184|9.7113|7.5391|11.9579|7.5283|1.168× [1.135, 1.207] tep|0.905× [0.874, 0.935] Rust|
|breadth_first|4096|18.8276|55.2298|24.7270|25.1452|16.5788|24.4798|15.3955|1.336× [1.280, 1.413] tep|0.818× [0.790, 0.857] Rust|
|breadth_first|8192|52.5808|119.8268|68.4419|68.4137|54.6606|53.0352|42.9162|1.301× [1.276, 1.344] tep|0.816× [0.790, 0.861] Rust|
|shortest_path_dag|4096|10.5963|21.2308|12.3080|12.2937|8.0344|7.3361|9.0495|1.160× [1.147, 1.168] tep|0.692× [0.687, 0.699] C|
|shortest_path_dag|8192|21.1456|42.4034|24.6372|24.6337|16.0731|14.6516|18.9216|1.165× [1.149, 1.177] tep|0.693× [0.688, 0.698] C|
|shortest_path_dag|16384|42.1730|84.6293|49.1001|49.0445|32.0397|29.2315|37.7080|1.163× [1.152, 1.172] tep|0.693× [0.685, 0.698] C|
|tree_depth_first|4096|13.7759|28.0312|16.0952|16.0787|9.4545|5.5331|8.0099|1.167× [1.159, 1.177] tep|0.402× [0.396, 0.407] C|
|tree_depth_first|8192|27.9666|55.8993|32.1342|32.1510|19.2867|11.2064|16.6755|1.150× [1.138, 1.159] tep|0.401× [0.398, 0.405] C|
|tree_depth_first|16384|56.5584|112.1931|64.6442|64.5725|38.7008|23.0115|32.8063|1.142× [1.112, 1.161] tep|0.407× [0.395, 0.413] C|
|substring_scan|8192|11.8411|34.0993|13.2155|13.2939|5.6054|5.6695|3.4644|1.123× [1.097, 1.141] tep|0.293× [0.287, 0.309] Rust|
|substring_scan|16384|23.6528|67.5870|26.4254|26.4399|11.1142|11.0558|6.9198|1.118× [1.101, 1.135] tep|0.293× [0.289, 0.300] Rust|
|substring_scan|32768|47.2692|135.1283|52.8629|52.6963|21.9262|22.0098|13.8373|1.115× [1.097, 1.132] tep|0.293× [0.287, 0.302] Rust|
|levenshtein|64|5.1524|9.7485|9.2404|9.2252|2.7600|6.2207|3.4293|1.790× [1.770, 1.803] tep|0.536× [0.529, 0.546] C|
|levenshtein|128|20.1938|38.1298|37.0972|37.0902|11.1630|25.8380|13.6617|1.837× [1.823, 1.841] tep|0.553× [0.546, 0.561] C|
|levenshtein|256|78.8770|149.6457|147.6740|147.5670|73.4428|104.7129|59.3083|1.871× [1.867, 1.882] tep|0.752× [0.748, 0.761] Rust|
|sequential_read|4096|47.3589|58.3700|48.5549|48.5607|27.6191|16.2955|27.2748|1.025× [1.007, 1.044] tep|0.344× [0.338, 0.350] C|
|sequential_read|8192|96.2959|116.5096|98.4839|98.5187|54.7525|33.1236|55.1239|1.023× [0.989, 1.047] inconclusive|0.344× [0.332, 0.351] C|
|sequential_read|16384|187.2960|231.9572|194.6432|196.0630|108.2755|65.8566|108.3247|1.047× [1.014, 1.058] tep|0.352× [0.341, 0.355] C|
|random_read|4096|58.2670|67.7619|57.3389|57.4033|37.9137|29.2108|34.2582|0.985× [0.975, 1.032] inconclusive|0.501× [0.495, 0.519] C|
|random_read|8192|117.3420|134.2966|115.5350|115.4674|75.4514|62.2135|84.5276|0.984× [0.967, 1.022] inconclusive|0.530× [0.520, 0.544] C|
|random_read|16384|222.2757|268.4262|231.2953|231.1277|154.6625|138.9936|166.9613|1.040× [1.030, 1.057] tep|0.625× [0.618, 0.634] C|
|pointer_chase|2048|49.4973|55.4094|50.4581|50.4992|49.4844|49.4720|49.4922|1.020× [1.016, 1.028] tep|0.999× [0.989, 1.006] inconclusive|
|pointer_chase|4096|99.0937|110.3759|100.7442|100.6788|98.8851|98.9287|99.6532|1.016× [1.010, 1.020] tep|0.998× [0.990, 1.003] inconclusive|
|pointer_chase|8192|303.3757|324.0295|307.0732|306.9633|302.0210|301.5048|301.7710|1.012× [1.003, 1.025] tep|0.994× [0.987, 1.004] inconclusive|
|stack_histogram|16384|8.8079|8.8009|8.8029|8.8044|5.0814|6.8577|5.0358|1.000× [0.992, 1.007] inconclusive|0.572× [0.565, 0.576] Rust|
|stack_histogram|32768|17.5214|17.5286|17.5069|17.5354|10.0380|13.7010|10.0386|1.001× [0.994, 1.009] inconclusive|0.573× [0.567, 0.580] C|
|stack_histogram|65536|34.9877|35.0094|34.9831|35.0381|20.1623|27.3061|20.1413|1.001× [0.992, 1.012] inconclusive|0.576× [0.567, 0.590] Rust|
|linear_search_miss|1024|18.3942|30.2177|27.4453|27.4389|18.3707|8.2988|18.2761|1.492× [1.478, 1.499] tep|0.451× [0.436, 0.461] C|
|linear_search_miss|2048|35.9355|59.6987|54.1852|54.1949|35.9174|15.3327|35.8244|1.508× [1.502, 1.518] tep|0.427× [0.413, 0.434] C|
|linear_search_miss|4096|71.1607|118.7690|107.5869|107.9013|71.1016|29.0363|71.0489|1.516× [1.500, 1.528] tep|0.408× [0.394, 0.417] C|
|vec_borrowed|8192|9.2105|30.6295|10.2249|10.2272|7.6268|7.5834|7.5852|1.110× [1.096, 1.115] tep|0.823× [0.816, 0.844] C|
|vec_borrowed|16384|18.3948|61.3491|20.4009|20.4191|14.9866|14.9891|15.0169|1.110× [1.098, 1.116] tep|0.815× [0.809, 0.823] C|
|vec_borrowed|32768|36.7374|122.3406|40.9470|40.8452|29.9678|29.8527|29.8281|1.112× [1.107, 1.120] tep|0.812× [0.804, 0.820] Rust|
|vec_owned|8192|9.2201|30.6137|10.2418|10.2437|7.5799|7.5861|7.6152|1.111× [1.098, 1.124] tep|0.822× [0.810, 0.831] C|
|vec_owned|16384|18.4014|61.2697|20.4199|20.4685|15.3356|15.1199|15.0369|1.112× [1.099, 1.124] tep|0.817× [0.806, 0.823] Rust|
|vec_owned|32768|36.7243|122.3713|40.8506|40.8674|30.1455|30.0063|29.9885|1.113× [1.103, 1.123] tep|0.817× [0.804, 0.832] Rust|
|direct_call|32768|52.3737|52.3894|52.3603|52.3569|52.3686|34.8838|52.3584|1.000× [0.990, 1.007] inconclusive|0.666× [0.657, 0.668] C|
|direct_call|65536|104.7383|104.7484|104.7305|104.7320|104.7294|69.6448|104.9109|1.000× [0.992, 1.014] inconclusive|0.665× [0.660, 0.675] C|
|direct_call|131072|209.9780|210.0735|209.4910|209.9100|209.9183|139.4232|209.8918|1.000× [0.985, 1.006] inconclusive|0.664× [0.657, 0.669] C|
|indirect_call|32768|52.4915|52.4605|52.4910|52.5977|52.4590|43.7592|52.5105|1.002× [0.996, 1.014] inconclusive|0.834× [0.829, 0.844] C|
|indirect_call|65536|104.9996|105.4371|105.1297|104.9886|104.9198|87.2012|104.9142|1.000× [0.991, 1.016] inconclusive|0.830× [0.825, 0.839] C|
|indirect_call|131072|209.7587|209.7460|209.9872|209.8775|210.0850|174.4510|210.3420|1.001× [0.994, 1.012] inconclusive|0.832× [0.829, 0.856] C|
|generic_trait|32768|34.9134|34.9480|34.9175|35.0089|34.9078|43.5668|34.9619|1.003× [0.997, 1.016] inconclusive|1.000× [0.993, 1.016] inconclusive|
|generic_trait|65536|69.8944|69.9285|69.8881|69.8881|69.8849|87.1688|69.8833|1.000× [0.993, 1.010] inconclusive|1.000× [0.987, 1.009] inconclusive|
|generic_trait|131072|139.6165|140.1302|140.0196|140.1384|140.2804|174.3540|140.2261|1.004× [0.995, 1.020] inconclusive|1.004× [0.994, 1.013] inconclusive|
|closure|32768|34.9830|34.9935|34.9850|35.0140|34.9427|43.5807|35.0737|1.001× [0.990, 1.014] inconclusive|0.999× [0.985, 1.012] inconclusive|
|closure|65536|69.9291|70.0079|70.1384|70.1077|69.8860|87.1801|70.1388|1.003× [0.994, 1.011] inconclusive|0.999× [0.992, 1.004] inconclusive|
|closure|131072|139.9040|140.6814|140.1618|140.2895|140.0819|174.3897|140.7460|1.003× [0.992, 1.016] inconclusive|1.001× [0.989, 1.013] inconclusive|
|enum_match|8192|15.9672|15.9841|15.9779|15.9515|13.8823|12.3934|16.5027|0.999× [0.985, 1.008] inconclusive|0.776× [0.766, 0.786] C|
|enum_match|16384|31.9186|31.9395|31.9326|31.8987|27.7493|24.6180|33.0344|0.999× [0.989, 1.009] inconclusive|0.771× [0.759, 0.784] C|
|enum_match|32768|63.7947|63.8856|63.7919|63.8040|55.4781|49.2695|66.0324|1.000× [0.990, 1.009] inconclusive|0.772× [0.767, 0.779] C|
|sqlite_insert_sum|64|121.4308|122.4355|124.1372|118.9897|122.0007|119.7840|121.2790|0.980× [0.857, 1.242] inconclusive|0.986× [0.811, 1.195] inconclusive|
|sqlite_insert_sum|128|155.5503|152.2960|138.2413|138.5757|149.9373|162.3070|148.1272|0.891× [0.541, 1.783] inconclusive|0.952× [0.568, 1.745] inconclusive|
|sqlite_insert_sum|256|273.7615|280.0910|271.4060|275.1590|255.2315|248.9060|258.3305|1.005× [0.713, 1.484] inconclusive|0.909× [0.674, 1.353] inconclusive|

### native · C

tep 0 · C 2 · Rust 1 · inconclusive 3 · unavailable 0

|Kernel|N|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|dev.2 / dev.3|Fastest rival / dev.3|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|simd_u32x4|4096|12.4763|12.4533|12.4528|12.4597|12.4498|12.3938|12.4512|0.999× [0.992, 1.004] inconclusive|0.993× [0.985, 1.001] inconclusive|
|simd_u32x4|8192|24.9990|24.9892|24.9747|24.9510|24.9652|24.8241|24.9701|0.998× [0.984, 1.006] inconclusive|0.993× [0.982, 0.998] C|
|simd_u32x4|16384|49.9181|49.8833|49.8366|49.9499|49.5731|49.5611|49.6144|1.001× [0.992, 1.009] inconclusive|0.993× [0.984, 1.002] inconclusive|
|matrix_transposed|16|1.5426|3.1550|1.7257|1.7254|1.2790|1.4535|1.2683|1.118× [1.099, 1.146] tep|0.822× [0.807, 0.853] Rust|
|matrix_transposed|32|9.6030|16.3714|10.6982|10.7137|9.3887|10.2786|9.4314|1.116× [1.083, 1.134] tep|0.978× [0.945, 1.004] inconclusive|
|matrix_transposed|64|84.9148|112.2970|89.6817|89.9211|83.6123|79.0893|83.7327|1.059× [1.052, 1.069] tep|0.931× [0.924, 0.936] C|
