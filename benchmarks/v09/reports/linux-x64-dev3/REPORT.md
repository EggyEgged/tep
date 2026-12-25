# Native execution · tep 0.9.0-dev.3

[Offline dashboard](index.html) · [CSV](../../results/linux-x64-dev3/measurements.csv) · [Initial experiment](FIRST.md) · [Raw trials](../../results/linux-x64-dev3/raw.json.gz) · [Reproduction](../../dev3/README.md) · [Generated code](../../../../docs/performance/CODEGEN.md)

516 workload, size and profile combinations. Each median uses 60 fresh processes. Each process makes two warmup calls before the timed batch. Ratios divide the rival median by dev.3. A value above one favors dev.3. Where available, intervals cover all seven population medians within a row at ≥95% under stable independent sampling. Results across the suite have no joint guarantee. Small differences require separate confirmation across code placements.

Reused measurements from dev3-main for portable/compute, native/compute. All seven timed binaries and all seven allocation links in each reused group had identical SHA-256 hashes. Changed groups were repeated in full. The CSV identifies each trial source. Build observations describe the candidate rebuild.

## Decisions

C uses the faster observed C compiler. The fastest-rival comparison uses all three controls. A loss names the language of the lowest observed competitor median. Another competitor may be statistically indistinguishable. Previous tep versions have separate comparisons.

|Profile|Rival|dev.3 wins|C leads|Rust leads|Earlier tep leads|Inconclusive|Unavailable|
|---|---|---:|---:|---:|---:|---:|---:|
|portable|GCC|44|169|0|0|45|0|
|portable|Clang|29|162|0|0|67|0|
|portable|C|25|181|0|0|52|0|
|portable|Rust|41|0|154|0|63|0|
|portable|Fastest C or Rust|15|136|58|0|49|0|
|portable|0.8|144|0|0|6|108|0|
|portable|dev.1|102|0|0|16|140|0|
|portable|dev.2|102|0|0|15|141|0|
|native|GCC|45|159|0|0|54|0|
|native|Clang|30|153|0|0|75|0|
|native|C|27|175|0|0|56|0|
|native|Rust|44|0|141|0|73|0|
|native|Fastest C or Rust|16|133|58|0|51|0|
|native|0.8|150|0|0|6|102|0|
|native|dev.1|108|0|0|7|143|0|
|native|dev.2|109|0|0|7|142|0|
|Both|GCC|89|328|0|0|99|0|
|Both|Clang|59|315|0|0|142|0|
|Both|C|52|356|0|0|108|0|
|Both|Rust|85|0|295|0|136|0|
|Both|Fastest C or Rust|31|269|116|0|100|0|
|Both|0.8|294|0|0|12|210|0|
|Both|dev.1|210|0|0|23|283|0|
|Both|dev.2|211|0|0|22|283|0|

## Wins by implementation class

These columns count separate wins against each language. Only means the other comparison did not establish a win. A row beating one language can lose to the other.

|Profile|Class|Both|C only|Rust only|Neither|
|---|---|---:|---:|---:|---:|
|portable|A|6|10|20|123|
|portable|B|9|0|6|78|
|portable|C|0|0|0|6|
|portable|All|15|10|26|207|
|native|A|6|11|21|121|
|native|B|10|0|7|76|
|native|C|0|0|0|6|
|native|All|16|11|28|203|

## Resource scope

Hardware counters were available for 216,720 of 216,720 processes. Counters cover user mode on the calling thread. Allocator wrappers cover direct requests only. Peak RSS includes the process. Stripped sizes and setup builds each describe a whole group. Builds are single observations.

First CPU frequency sampled after each row ranged from 0.40 to 3.80 GHz with median 3.16 GHz.

Package temperature sampled after each row ranged from 47.00 to 64.00 °C with median 54.00 °C.

One-minute system load sampled after each row ranged from 1.65 to 4.60 with median 2.12.

### Linked bytes and setup time

Each cell pairs stripped executable bytes and build milliseconds. Controls and candidate were built in separate stages. Use repeated compiler tests for latency claims.

|Profile|Group|dev.3|0.8|dev.1|dev.2|Clang|GCC|Rust|
|---|---|---:|---:|---:|---:|---:|---:|---:|
|portable|compute|51,520 / 1799.5|47,432 / 1917.0|47,432 / 2108.2|47,432 / 1870.2|39,184 / 294.8|26,896 / 335.1|349,296 / 561.9|
|portable|library|92,504 / 2460.2|92,512 / 3326.5|92,512 / 2650.8|92,512 / 2921.3|27,072 / 208.1|27,072 / 421.3|402,560 / 946.5|
|portable|systems|150,816 / 5240.2|150,824 / 7133.8|150,824 / 6227.8|150,824 / 5684.4|35,624 / 191.7|35,544 / 405.5|488,552 / 1574.6|
|native|compute|55,616 / 1869.6|51,528 / 2152.9|51,528 / 1961.5|51,528 / 1913.1|59,664 / 429.0|35,088 / 540.9|361,584 / 571.5|
|native|library|92,488 / 2559.5|92,496 / 2614.9|96,592 / 2578.6|96,592 / 2504.4|35,264 / 244.9|31,168 / 443.2|410,752 / 983.1|
|native|systems|150,816 / 5454.5|150,824 / 7104.9|150,824 / 5834.1|150,824 / 6209.4|39,720 / 181.1|35,544 / 393.4|492,648 / 1631.1|

## Regression ledger

Time flags require an interval below one. Resource flags mark an increase in direct allocation count or over 5% growth in requested bytes or stripped size. A single binary change can flag several rows. Deltas subtract dev.2 from dev.3 per-call counter medians. Review placement and sampling before attribution.

|Profile|Workload|N|dev.2 / dev.3|0.8 / dev.3|Δ cycles|Δ instructions|Δ branch misses|Δ cache misses|Flags|
|---|---|---:|---|---|---:|---:|---:|---:|---|
|portable|allocate_256kib|512|0.948× [0.893, 0.993] dev2|1.166× [1.093, 1.220] tep|+1,302.2|-5,120.0|-0.1|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|portable|hashmap_lookup|1024|0.973× [0.955, 0.995] dev2|2.150× [2.115, 2.212] tep|+1,303.0|+2,048.1|+17.1|-0.1|time vs dev.2|
|portable|hashmap_lookup|2048|0.942× [0.894, 0.994] dev2|1.944× [1.858, 2.022] tep|+5,549.0|+4,096.8|+114.9|+0.1|time vs dev.2|
|portable|hashset|1024|0.857× [0.814, 0.909] dev2|2.085× [1.977, 2.215] tep|+6,328.2|+3.2|+152.0|+0.0|time vs dev.2|
|portable|hashset|2048|0.614× [0.593, 0.658] dev2|1.324× [1.286, 1.395] tep|+81,058.3|+7.3|+1,976.7|+0.2|time vs dev.2|
|portable|hashset|4096|0.864× [0.828, 0.883] dev2|1.327× [1.279, 1.347] tep|+67,316.0|+1.2|+2,007.2|+0.2|time vs dev.2|
|portable|treemap|512|0.972× [0.959, 0.992] dev2|0.934× [0.924, 0.952] tep08|+4,825.3|+1,022.1|+44.5|+0.1|time vs dev.2, time vs 0.8|
|portable|treemap|1024|0.985× [0.978, 0.998] dev2|0.961× [0.948, 0.976] tep08|+7,041.6|+2,045.8|+113.8|+0.1|time vs dev.2, time vs 0.8|
|portable|treeset|512|0.976× [0.962, 0.996] dev2|1.012× [0.998, 1.028] inconclusive|+4,361.5|+2.0|+22.5|+0.0|time vs dev.2|
|portable|option_result|8192|0.970× [0.945, 0.998] dev2|0.958× [0.921, 0.992] tep08|+482.6|-1.3|+9.7|+0.0|time vs dev.2, time vs 0.8|
|portable|option_result|16384|0.958× [0.936, 0.990] dev2|0.958× [0.922, 0.998] tep08|+2,551.0|-0.6|+69.2|+0.8|time vs dev.2, time vs 0.8|
|portable|format_interpolate|512|0.965× [0.939, 0.998] dev2|1.023× [0.998, 1.053] inconclusive|+2,968.7|+511.4|-0.1|+0.0|time vs dev.2|
|portable|csv_roundtrip|128|0.937× [0.927, 0.951] dev2|1.017× [1.003, 1.037] tep|+9,161.2|+4,148.9|-0.6|-0.3|time vs dev.2|
|portable|csv_roundtrip|256|0.933× [0.921, 0.950] dev2|1.006× [0.997, 1.024] inconclusive|+20,716.7|+7,763.4|+1.0|+0.4|time vs dev.2|
|portable|csv_roundtrip|512|0.924× [0.905, 0.936] dev2|1.006× [0.985, 1.019] inconclusive|+43,306.1|+15,832.1|+35.0|+0.1|time vs dev.2|
|native|mandelbrot|64|0.992× [0.986, 0.999] dev2|0.993× [0.988, 1.001] inconclusive|+3,703.5|+1.8|+67.1|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_256kib|512|0.936× [0.902, 0.968] dev2|1.250× [1.200, 1.298] tep|+2,318.7|-5,119.0|-0.5|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_256kib|1024|0.921× [0.890, 0.947] dev2|1.233× [1.201, 1.267] tep|+5,494.2|-10,239.0|-0.6|+0.0|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|allocate_256kib|2048|0.925× [0.889, 0.955] dev2|1.249× [1.197, 1.282] tep|+11,022.9|-20,478.0|-0.4|+0.1|time vs dev.2, stripped_bytes vs dev.2, stripped_bytes vs 0.8|
|native|format_interpolate|256|0.944× [0.928, 0.965] dev2|0.960× [0.934, 0.996] tep08|+2,272.9|+256.3|-0.2|+0.0|time vs dev.2, time vs 0.8|
|native|format_interpolate|512|0.950× [0.921, 0.975] dev2|0.952× [0.919, 0.983] tep08|+4,330.8|+512.8|+0.4|+0.0|time vs dev.2, time vs 0.8|
|native|format_interpolate|1024|0.958× [0.936, 0.975] dev2|0.965× [0.934, 0.988] tep08|+7,663.4|+1,024.0|+0.3|+0.0|time vs dev.2, time vs 0.8|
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
|portable|sort_dedup|1024|1.078× [0.999, 1.167] inconclusive|0.801× [0.742, 0.865] tep08|-8,275.0|-33,814.8|-67.6|+0.0|time vs 0.8|
|portable|option_result|32768|0.969× [0.934, 1.007] inconclusive|0.951× [0.915, 0.987] tep08|+3,389.9|-1.0|+60.5|+1.2|time vs 0.8|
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
|native|option_result|8192|1.069× [1.040, 1.099] tep|0.952× [0.932, 0.972] tep08|-2,288.4|+0.0|-53.8|-0.2|time vs 0.8|
|native|option_result|16384|1.057× [1.034, 1.084] tep|0.963× [0.947, 0.992] tep08|-4,540.4|+0.0|-124.3|-0.3|time vs 0.8|
|native|option_result|32768|1.040× [1.011, 1.073] tep|0.927× [0.907, 0.957] tep08|-7,482.7|+1.7|-197.9|-0.8|time vs 0.8|

## Per-call median times in µs

A includes idiomatic library and systems code, B uses matched algorithms and C covers explicit optimized variants. All include input generation, work, observation and teardown.

### portable · A

tep 6 · C 89 · Rust 43 · inconclusive 21 · unavailable 0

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
|vec_growth|8192|9.8118|33.1594|10.5156|10.4151|8.3561|7.7506|7.7290|1.061× [1.046, 1.084] tep|0.788× [0.772, 0.807] Rust|
|vec_growth|16384|19.5297|66.1917|20.6228|20.9409|16.6098|15.3977|15.0611|1.072× [1.042, 1.107] tep|0.771× [0.754, 0.780] Rust|
|vec_growth|32768|39.7200|133.4278|42.8982|42.0683|33.0626|30.9540|30.3842|1.059× [1.020, 1.114] tep|0.765× [0.725, 0.813] Rust|
|hashmap_lookup|1024|11.8064|25.3851|11.4719|11.4923|5.3702|4.9925|18.9174|0.973× [0.955, 0.995] dev2|0.423× [0.414, 0.434] C|
|hashmap_lookup|2048|28.9450|56.2551|27.6779|27.2517|13.1818|13.8890|38.3217|0.942× [0.894, 0.994] dev2|0.455× [0.437, 0.476] C|
|hashmap_lookup|4096|73.3361|126.5564|69.1672|72.9910|44.9496|53.6818|77.8820|0.995× [0.943, 1.058] inconclusive|0.613× [0.585, 0.659] C|
|hashmap_remove|1024|14.6162|30.0756|16.1347|15.9485|5.2873|5.0422|21.7361|1.091× [1.046, 1.124] tep|0.345× [0.332, 0.354] C|
|hashmap_remove|2048|37.2660|70.2017|40.3789|40.6544|13.0904|12.0134|43.2155|1.091× [1.042, 1.138] tep|0.322× [0.307, 0.336] C|
|hashmap_remove|4096|100.6820|159.8030|104.6547|105.0569|42.1577|35.5969|86.6508|1.043× [1.011, 1.071] tep|0.354× [0.337, 0.365] C|
|hashset|1024|11.9759|24.9743|10.2463|10.2682|7.7280|8.7209|25.8112|0.857× [0.814, 0.909] dev2|0.645× [0.615, 0.685] C|
|hashset|2048|56.6354|74.9577|35.3292|34.7955|29.2293|26.9390|51.9074|0.614× [0.593, 0.658] dev2|0.476× [0.456, 0.501] C|
|hashset|4096|131.5946|174.6863|112.6377|113.6737|97.9194|99.2934|104.5965|0.864× [0.828, 0.883] dev2|0.744× [0.715, 0.773] C|
|treemap|512|51.6791|48.2899|50.1174|50.2283|61.9813|60.3765|18.2948|0.972× [0.959, 0.992] dev2|0.354× [0.348, 0.362] Rust|
|treemap|1024|122.0296|117.2463|120.3577|120.2262|138.5447|134.8104|75.0620|0.985× [0.978, 0.998] dev2|0.615× [0.600, 0.628] Rust|
|treemap|2048|271.1010|268.0917|267.0740|269.0810|298.4455|288.6567|166.0440|0.993× [0.974, 1.009] inconclusive|0.612× [0.602, 0.625] Rust|
|treeset|512|53.3912|54.0146|52.0087|52.1354|90.3405|86.7601|39.6961|0.976× [0.962, 0.996] dev2|0.743× [0.730, 0.763] Rust|
|treeset|1024|126.9496|128.0962|124.5414|124.5951|204.4952|194.2753|95.5240|0.981× [0.962, 1.002] inconclusive|0.752× [0.736, 0.769] Rust|
|treeset|2048|278.2630|287.3908|277.1080|275.7785|510.8085|456.8775|211.9315|0.991× [0.975, 1.013] inconclusive|0.762× [0.751, 0.772] Rust|
|deque|2048|10.4793|20.5221|11.3171|11.2478|2.4276|2.5460|4.8873|1.073× [1.048, 1.102] tep|0.232× [0.227, 0.238] C|
|deque|4096|22.2244|41.3025|23.4954|23.7571|4.8011|5.0973|9.7385|1.069× [1.017, 1.104] tep|0.216× [0.209, 0.224] C|
|deque|8192|46.3019|82.1142|49.3675|48.8736|9.5488|10.0126|19.4930|1.056× [1.021, 1.097] tep|0.206× [0.201, 0.213] C|
|binary_heap|1024|46.6031|52.3342|51.8003|51.7750|24.6553|29.7361|22.1736|1.111× [1.044, 1.155] tep|0.476× [0.450, 0.487] Rust|
|binary_heap|2048|122.4537|132.3967|129.9311|129.6466|51.1804|99.7567|52.3213|1.059× [1.034, 1.088] tep|0.418× [0.403, 0.436] C|
|binary_heap|4096|269.9187|296.6810|293.5032|292.9990|93.0630|229.8328|116.0348|1.086× [1.068, 1.109] tep|0.345× [0.339, 0.358] C|
|sort_dedup|1024|26.7315|21.4113|29.0385|28.8099|34.8125|33.0747|8.9694|1.078× [0.999, 1.167] inconclusive|0.336× [0.316, 0.350] Rust|
|sort_dedup|2048|85.6917|87.0262|91.8488|91.2138|85.2763|80.9438|18.0221|1.064× [1.023, 1.105] tep|0.210× [0.204, 0.217] Rust|
|sort_dedup|4096|195.3770|212.8218|204.2070|203.4913|190.0047|180.8353|38.1684|1.042× [1.014, 1.070] tep|0.195× [0.191, 0.199] Rust|
|dynamic_trait|32768|43.5954|43.6223|43.5921|43.5870|43.6608|43.5307|43.5950|1.000× [0.988, 1.006] inconclusive|0.999× [0.985, 1.001] inconclusive|
|dynamic_trait|65536|87.2845|87.1889|87.1852|87.1860|87.2362|87.1882|87.6556|0.999× [0.990, 1.007] inconclusive|0.999× [0.992, 1.008] inconclusive|
|dynamic_trait|131072|174.3583|174.3670|174.3655|174.4947|174.3832|174.3830|174.6062|1.001× [0.994, 1.011] inconclusive|1.000× [0.988, 1.011] inconclusive|
|iterator_fused|8192|8.7700|8.7573|8.7721|8.7602|7.6852|8.4555|7.9620|0.999× [0.984, 1.009] inconclusive|0.876× [0.862, 0.891] C|
|iterator_fused|16384|17.6022|17.5356|17.6504|17.5641|15.3670|16.9753|16.1452|0.998× [0.982, 1.009] inconclusive|0.873× [0.860, 0.886] C|
|iterator_fused|32768|35.2828|35.0860|35.0655|35.1266|30.7123|34.2048|31.9399|0.996× [0.975, 1.009] inconclusive|0.870× [0.858, 0.884] C|
|iterator_stored|8192|13.7249|13.7552|13.7777|13.7482|7.6783|8.4964|11.5404|1.002× [0.994, 1.020] inconclusive|0.559× [0.555, 0.569] C|
|iterator_stored|16384|27.4442|27.4844|27.4673|27.6562|15.4716|17.1015|23.0595|1.008× [0.992, 1.024] inconclusive|0.564× [0.555, 0.571] C|
|iterator_stored|32768|54.8744|54.8732|54.8332|55.0318|30.6948|34.3300|45.9853|1.003× [0.981, 1.018] inconclusive|0.559× [0.549, 0.572] C|
|option_result|8192|11.0905|10.6224|10.7260|10.7615|16.6552|8.8787|16.6843|0.970× [0.945, 0.998] dev2|0.801× [0.777, 0.820] C|
|option_result|16384|22.3424|21.3947|21.4524|21.3985|33.2857|17.7817|33.2475|0.958× [0.936, 0.990] dev2|0.796× [0.775, 0.823] C|
|option_result|32768|44.7710|42.5610|43.0509|43.3965|66.6139|36.0802|66.5042|0.969× [0.934, 1.007] inconclusive|0.806× [0.780, 0.834] C|
|box_drop|1024|18.8821|22.7055|18.6569|18.7063|13.2550|13.3444|17.8886|0.991× [0.962, 1.016] inconclusive|0.702× [0.677, 0.722] C|
|box_drop|2048|37.7908|45.6942|37.7690|37.7698|26.4270|26.8094|36.0814|0.999× [0.977, 1.041] inconclusive|0.699× [0.684, 0.738] C|
|box_drop|4096|79.1762|95.1363|79.0669|79.4502|55.7633|56.0273|76.6105|1.003× [0.962, 1.027] inconclusive|0.704× [0.678, 0.725] C|
|string_build|1024|4.8185|6.4260|4.7636|4.7478|2.3911|2.3218|4.2540|0.985× [0.975, 1.013] inconclusive|0.482× [0.478, 0.491] C|
|string_build|2048|9.3876|12.6578|9.2691|9.3262|4.6912|4.5086|8.3483|0.993× [0.972, 1.013] inconclusive|0.480× [0.470, 0.495] C|
|string_build|4096|18.5023|25.1616|18.3117|18.3949|9.3578|8.7381|16.4042|0.994× [0.969, 1.014] inconclusive|0.472× [0.467, 0.481] C|
|string_find|1024|3.5846|14.6692|3.5534|3.5601|0.9538|0.8661|4.0781|0.993× [0.980, 1.010] inconclusive|0.242× [0.236, 0.246] C|
|string_find|2048|6.8661|28.7853|6.8503|6.8523|1.7806|1.5433|7.9425|0.998× [0.980, 1.010] inconclusive|0.225× [0.220, 0.228] C|
|string_find|4096|13.4426|57.4304|13.4717|13.4219|3.3894|2.8990|15.2430|0.998× [0.984, 1.007] inconclusive|0.216× [0.213, 0.219] C|
|string_split|1024|6.4795|22.5446|6.4927|6.4859|6.5737|6.4393|11.1477|1.001× [0.988, 1.017] inconclusive|0.994× [0.983, 1.010] inconclusive|
|string_split|2048|12.5041|44.2610|12.5867|12.6560|12.9102|12.6629|22.0608|1.012× [0.998, 1.030] inconclusive|1.013× [0.996, 1.025] inconclusive|
|string_split|4096|24.5719|87.8763|24.6969|24.7054|25.5038|25.3385|43.7324|1.005× [0.996, 1.018] inconclusive|1.031× [1.022, 1.042] tep|
|string_replace|1024|11.3368|31.9348|11.3656|11.3972|8.4374|8.5409|13.0015|1.005× [0.991, 1.023] inconclusive|0.744× [0.736, 0.756] C|
|string_replace|2048|22.0486|63.0197|22.1476|22.1363|16.6001|16.7057|25.7356|1.004× [0.984, 1.015] inconclusive|0.753× [0.738, 0.760] C|
|string_replace|4096|53.2753|133.8111|53.9899|53.6358|33.3306|32.9901|50.5653|1.007× [0.991, 1.023] inconclusive|0.619× [0.611, 0.628] C|
|utf8_validate|1024|10.1455|34.3100|11.6014|11.4849|5.8998|4.4332|8.4368|1.132× [1.114, 1.156] tep|0.437× [0.432, 0.444] C|
|utf8_validate|2048|20.2587|69.8090|22.9795|22.9242|11.8383|8.8134|16.8737|1.132× [1.109, 1.149] tep|0.435× [0.431, 0.444] C|
|utf8_validate|4096|40.5980|137.4866|45.4476|45.6701|23.5224|17.5519|33.7063|1.125× [1.094, 1.141] tep|0.432× [0.426, 0.438] C|
|format_interpolate|256|11.7100|12.0343|11.4434|11.4054|13.1604|13.3883|12.4518|0.974× [0.940, 1.013] inconclusive|1.063× [1.025, 1.106] tep|
|format_interpolate|512|23.7940|24.3519|22.9721|22.9649|26.5100|26.9521|24.6651|0.965× [0.939, 0.998] dev2|1.037× [1.006, 1.074] tep|
|format_interpolate|1024|46.0546|47.3492|45.5403|45.1266|52.5441|54.1426|49.3338|0.980× [0.956, 1.011] inconclusive|1.071× [1.043, 1.096] tep|
|integer_parse|2048|10.9279|10.8723|11.0046|10.9238|23.6951|22.7377|8.7107|1.000× [0.982, 1.019] inconclusive|0.797× [0.784, 0.807] Rust|
|integer_parse|4096|21.8333|21.7689|21.8421|21.8400|47.2912|45.5295|17.3695|1.000× [0.983, 1.010] inconclusive|0.796× [0.780, 0.803] Rust|
|integer_parse|8192|43.4995|43.3666|43.6222|43.7115|93.4054|90.7077|34.7579|1.005× [0.992, 1.010] inconclusive|0.799× [0.787, 0.802] Rust|
|float_parse|256|15.9893|17.9928|16.1517|16.2120|10.9907|10.7469|2.9223|1.014× [0.999, 1.033] inconclusive|0.183× [0.180, 0.186] Rust|
|float_parse|512|31.5205|35.6461|32.2869|32.1945|22.1036|21.6444|5.8520|1.021× [1.002, 1.037] tep|0.186× [0.182, 0.187] Rust|
|float_parse|1024|63.8098|71.3790|64.8971|64.6651|43.9289|43.8024|11.6843|1.013× [0.988, 1.034] inconclusive|0.183× [0.179, 0.187] Rust|
|json_roundtrip|128|23.1926|28.6044|24.6978|24.6717|7.9354|7.5738|4.1376|1.064× [1.045, 1.083] tep|0.178× [0.175, 0.181] Rust|
|json_roundtrip|256|45.9161|57.3026|48.8982|48.8422|15.7355|15.2620|7.8330|1.064× [1.041, 1.081] tep|0.171× [0.167, 0.173] Rust|
|json_roundtrip|512|89.7986|111.3124|95.0956|95.3184|30.5941|29.8468|15.2797|1.061× [1.044, 1.083] tep|0.170× [0.168, 0.173] Rust|
|csv_roundtrip|128|38.1669|38.7971|35.7830|35.7571|12.7997|11.9485|21.0458|0.937× [0.927, 0.951] dev2|0.313× [0.309, 0.319] C|
|csv_roundtrip|256|79.2548|79.7321|74.0529|73.9251|24.4844|23.1243|40.7042|0.933× [0.921, 0.950] dev2|0.292× [0.287, 0.298] C|
|csv_roundtrip|512|154.2165|155.0947|142.3887|142.4640|49.4519|46.2813|79.5945|0.924× [0.905, 0.936] dev2|0.300× [0.293, 0.305] C|
|thread_spawn_join|2|24.7644|24.0939|24.6192|24.4182|23.3742|23.8008|25.1829|0.986× [0.820, 1.086] inconclusive|0.944× [0.761, 1.046] inconclusive|
|thread_spawn_join|4|48.2040|48.0976|47.4656|48.2702|45.5524|44.7539|48.8025|1.001× [0.934, 1.073] inconclusive|0.928× [0.871, 1.018] inconclusive|
|thread_spawn_join|8|98.0294|97.1360|97.0611|98.0561|87.9347|90.6377|102.0359|1.000× [0.931, 1.213] inconclusive|0.897× [0.848, 0.977] C|
|mutex|2048|41.0490|40.3107|42.1346|39.1167|8.2125|8.1589|27.8758|0.953× [0.651, 1.471] inconclusive|0.199× [0.127, 0.294] C|
|mutex|4096|70.3602|69.0510|69.7251|69.8473|14.1097|13.9112|49.2236|0.993× [0.772, 1.252] inconclusive|0.198× [0.152, 0.281] C|
|mutex|8192|215.8418|216.9172|198.3833|202.4760|38.9416|38.2398|149.8168|0.938× [0.596, 1.638] inconclusive|0.177× [0.121, 0.311] C|
|rwlock|1024|165.1928|159.7675|164.3505|165.9975|120.2589|121.8235|54.7817|1.005× [0.856, 1.202] inconclusive|0.332× [0.288, 0.383] Rust|
|rwlock|2048|307.3060|313.5630|317.2722|303.3130|236.6595|233.4685|103.7668|0.987× [0.839, 1.185] inconclusive|0.338× [0.299, 0.406] Rust|
|rwlock|4096|482.5025|489.9875|488.6665|450.6050|354.8293|371.0780|161.9140|0.934× [0.794, 1.145] inconclusive|0.336× [0.270, 0.413] Rust|
|atomic_two_threads|4096|187.8758|166.5670|166.7792|171.4190|112.6855|123.0092|99.7017|0.912× [0.754, 1.121] inconclusive|0.531× [0.458, 0.623] Rust|
|atomic_two_threads|8192|372.5007|355.9020|360.3745|336.9840|242.4270|228.0195|176.5643|0.905× [0.772, 1.153] inconclusive|0.474× [0.432, 0.565] Rust|
|atomic_two_threads|16384|801.8670|806.0200|749.8825|777.0990|508.0905|490.0360|359.4180|0.969× [0.843, 1.128] inconclusive|0.448× [0.407, 0.512] Rust|
|bounded_channel|512|124.4702|127.7871|135.8451|131.8576|99.8864|106.8399|41.4508|1.059× [0.902, 1.176] inconclusive|0.333× [0.288, 0.375] Rust|
|bounded_channel|1024|255.8535|271.3510|250.8562|265.5735|188.9145|196.9070|57.8586|1.038× [0.884, 1.257] inconclusive|0.226× [0.195, 0.278] Rust|
|bounded_channel|2048|460.9980|483.0000|501.9735|481.3040|378.5610|392.9175|89.1975|1.044× [0.833, 1.244] inconclusive|0.193× [0.156, 0.248] Rust|
|thread_pool|64|87.8436|88.5545|87.6742|87.3031|17.2704|17.0570|17.0408|0.994× [0.936, 1.078] inconclusive|0.194× [0.180, 0.206] Rust|
|thread_pool|128|158.4237|158.0152|158.5325|157.7863|17.0541|17.3436|17.3698|0.996× [0.937, 1.041] inconclusive|0.108× [0.103, 0.113] C|
|thread_pool|256|300.5177|303.9663|295.4912|298.6293|17.2540|17.0812|18.9012|0.994× [0.942, 1.037] inconclusive|0.057× [0.053, 0.060] C|
|parallel_sum_1|65536|118.9884|313.4085|142.4223|142.1287|78.3489|81.3874|78.2702|1.194× [1.170, 1.226] tep|0.658× [0.604, 0.728] Rust|
|parallel_sum_1|131072|226.4692|618.9695|275.7920|276.8650|151.1100|153.9412|151.7675|1.223× [1.168, 1.290] tep|0.667× [0.607, 0.733] C|
|parallel_sum_1|262144|458.4610|1239.6500|560.5300|560.6475|285.3795|316.8615|302.7265|1.223× [1.056, 1.342] tep|0.622× [0.531, 0.709] C|
|parallel_sum_2|65536|95.3432|291.0280|122.2035|119.5507|66.3734|67.9051|68.7670|1.254× [1.134, 1.347] tep|0.696× [0.636, 0.727] C|
|parallel_sum_2|131072|157.3847|572.3985|205.6987|205.8830|116.5410|118.6030|119.0203|1.308× [1.282, 1.346] tep|0.740× [0.725, 0.798] C|
|parallel_sum_2|262144|285.7038|1110.9890|382.9155|382.7845|218.3653|225.3180|229.9490|1.340× [1.292, 1.401] tep|0.764× [0.718, 0.794] C|
|parallel_sum_4|65536|107.4683|316.4060|132.6804|132.7536|70.1388|70.7619|72.2806|1.235× [1.160, 1.277] tep|0.653× [0.614, 0.672] C|
|parallel_sum_4|131072|165.0215|586.2180|214.3755|209.9988|116.4146|116.8683|117.9389|1.273× [1.213, 1.380] tep|0.705× [0.663, 0.778] C|
|parallel_sum_4|262144|290.7247|1128.6440|400.5900|398.5185|206.9515|219.5188|208.0122|1.371× [1.144, 1.511] tep|0.712× [0.593, 0.794] C|
|parallel_sort_2|2048|84.8996|90.6726|86.3300|86.3098|42.9114|42.1544|31.5156|1.017× [1.001, 1.041] tep|0.371× [0.364, 0.385] Rust|
|parallel_sort_2|4096|144.8847|157.6558|148.0067|147.5843|72.2229|71.3670|46.7199|1.019× [1.002, 1.034] tep|0.322× [0.315, 0.332] Rust|
|parallel_sort_2|8192|273.7285|299.7188|281.8230|281.4237|136.9189|133.8878|80.3197|1.028× [0.998, 1.066] inconclusive|0.293× [0.285, 0.300] Rust|
|async_spawn_yield|128|90.4166|82.9698|93.9054|87.7851|0.7660|0.7221|16.0171|0.971× [0.584, 1.745] inconclusive|0.008× [0.005, 0.015] C|
|async_spawn_yield|256|163.3695|165.2505|171.5405|166.5660|1.4337|1.3775|35.1074|1.020× [0.653, 1.484] inconclusive|0.008× [0.005, 0.012] C|
|async_spawn_yield|512|370.6390|385.0045|374.5905|381.8685|3.2088|3.1301|76.2168|1.030× [0.741, 1.359] inconclusive|0.008× [0.006, 0.011] C|
|cancel_child|512|106.1896|107.9276|109.5906|106.4864|13.1184|13.5616|15.1765|1.003× [0.943, 1.088] inconclusive|0.124× [0.112, 0.138] C|
|cancel_child|1024|217.3920|228.1770|226.3475|222.2930|16.1946|15.1169|21.9665|1.023× [0.813, 1.288] inconclusive|0.070× [0.056, 0.084] C|
|cancel_child|2048|406.5960|405.2685|405.5275|406.4080|18.3547|17.1111|29.6246|1.000× [0.956, 1.242] inconclusive|0.042× [0.038, 0.048] C|
|buffered_lines|512|117.1696|206.1881|106.7994|108.6173|58.9171|58.6458|71.9547|0.927× [0.815, 1.101] inconclusive|0.501× [0.427, 0.583] C|
|buffered_lines|1024|145.7628|290.6495|138.8697|153.3291|60.8209|64.0404|79.3491|1.052× [0.621, 1.639] inconclusive|0.417× [0.246, 0.665] C|
|buffered_lines|2048|201.2615|388.2145|199.7473|205.0975|68.8892|69.5491|97.9183|1.019× [0.924, 1.149] inconclusive|0.342× [0.316, 0.374] C|
|file_roundtrip|32768|39.9648|145.6150|59.5699|59.2694|34.3388|33.3540|29.5248|1.483× [1.370, 1.595] tep|0.739× [0.673, 0.775] Rust|
|file_roundtrip|65536|57.3707|261.2000|91.7229|91.4497|46.1073|45.0699|35.1140|1.594× [1.535, 1.650] tep|0.612× [0.590, 0.641] Rust|
|file_roundtrip|131072|102.7436|524.8245|166.1440|172.0480|80.2155|80.9509|56.5366|1.675× [1.481, 1.967] tep|0.550× [0.462, 0.680] Rust|
|directory_roundtrip|4|58.9040|59.4603|59.0512|59.3564|58.4873|58.4818|59.1603|1.008× [0.931, 1.073] inconclusive|0.993× [0.930, 1.064] inconclusive|
|directory_roundtrip|8|108.4409|109.8609|108.7740|109.5307|105.7915|103.6725|109.0696|1.010× [0.897, 1.277] inconclusive|0.956× [0.861, 1.038] inconclusive|
|directory_roundtrip|16|256.4268|250.8660|260.5985|250.5270|251.5142|241.7983|245.9060|0.977× [0.850, 1.187] inconclusive|0.943× [0.796, 1.194] inconclusive|
|tcp_echo|8|46.5897|41.2231|43.8435|41.5220|40.7371|41.6442|46.4196|0.891× [0.679, 1.613] inconclusive|0.874× [0.609, 1.500] inconclusive|
|tcp_echo|16|109.0918|103.8640|106.6096|109.6777|101.2928|101.3162|105.2444|1.005× [0.803, 1.378] inconclusive|0.929× [0.728, 1.263] inconclusive|
|tcp_echo|32|140.0970|137.3865|124.3845|133.9887|129.4238|124.5250|135.6740|0.956× [0.649, 1.517] inconclusive|0.889× [0.623, 1.458] inconclusive|
|udp_echo|16|82.7059|87.8761|87.0010|84.9597|66.1853|65.5390|68.0204|1.027× [0.846, 1.236] inconclusive|0.792× [0.650, 0.937] C|
|udp_echo|32|141.5993|141.0593|146.0317|150.3483|111.1288|113.3754|110.5030|1.062× [0.768, 1.362] inconclusive|0.780× [0.532, 1.038] inconclusive|
|udp_echo|64|224.8682|223.9370|234.6630|221.8738|170.7998|179.8715|170.7538|0.987× [0.796, 1.274] inconclusive|0.759× [0.547, 0.940] Rust|
|process_status|1|566.1095|571.1175|550.5395|559.3575|610.1660|575.1255|601.0230|0.988× [0.756, 1.414] inconclusive|1.016× [0.744, 1.243] inconclusive|
|process_status|2|1169.9535|1093.2850|1080.0765|1131.0945|1118.6045|1093.1435|1089.4250|0.967× [0.718, 1.242] inconclusive|0.931× [0.687, 1.162] inconclusive|
|process_status|4|2073.9380|2159.6480|2209.9525|2096.2475|2115.3445|2046.1940|2019.5140|1.011× [0.773, 1.292] inconclusive|0.974× [0.739, 1.188] inconclusive|
|http_parse|32|47.1123|132.3503|48.8649|49.2632|7.7937|7.5665|12.0318|1.046× [0.844, 1.354] inconclusive|0.161× [0.117, 0.204] C|
|http_parse|64|108.5289|269.6350|107.5516|103.6988|16.3699|15.5799|25.2603|0.955× [0.831, 1.197] inconclusive|0.144× [0.121, 0.178] C|
|http_parse|128|113.9796|311.0342|109.8614|110.8934|17.6834|17.6437|27.2049|0.973× [0.846, 1.239] inconclusive|0.155× [0.126, 0.194] C|
|future_poll|512|200.8314|198.9722|201.1312|205.8197|1.7597|1.1297|32.2276|1.025× [0.844, 1.210] inconclusive|0.006× [0.005, 0.006] C|
|future_poll|1024|322.2335|335.6420|344.4755|326.2035|2.9237|1.8610|53.8233|1.012× [0.846, 1.208] inconclusive|0.006× [0.005, 0.007] C|
|future_poll|2048|572.9410|539.2930|544.8235|545.6125|4.7959|2.9235|85.9332|0.952× [0.718, 1.404] inconclusive|0.005× [0.004, 0.008] C|
|mutex_two_threads|1024|142.3600|154.5577|117.4975|148.9005|107.2783|107.2380|83.3863|1.046× [0.799, 1.237] inconclusive|0.586× [0.493, 0.639] Rust|
|mutex_two_threads|2048|337.9058|328.9745|334.1115|344.9708|214.2025|183.9853|159.7363|1.021× [0.884, 1.078] inconclusive|0.473× [0.424, 0.519] Rust|
|mutex_two_threads|4096|683.6390|679.2205|675.4860|690.5530|424.7835|432.1723|306.7485|1.010× [0.935, 1.086] inconclusive|0.449× [0.406, 0.486] Rust|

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
|vec_borrowed|8192|9.6120|33.0469|10.3322|10.2477|8.2583|7.6437|7.5374|1.066× [1.045, 1.092] tep|0.784× [0.768, 0.805] Rust|
|vec_borrowed|16384|19.1028|65.7657|20.3679|20.4437|16.2674|15.2324|14.8019|1.070× [1.048, 1.092] tep|0.775× [0.761, 0.789] Rust|
|vec_borrowed|32768|39.0160|133.5169|41.3069|41.2280|32.6785|30.8909|30.0595|1.057× [1.024, 1.093] tep|0.770× [0.742, 0.787] Rust|
|vec_owned|8192|9.6615|32.8210|10.2777|10.3093|8.2567|7.6657|7.5948|1.067× [1.046, 1.091] tep|0.786× [0.770, 0.799] Rust|
|vec_owned|16384|19.3163|65.7358|20.5878|20.5632|16.2920|15.3869|14.8993|1.065× [1.049, 1.089] tep|0.771× [0.763, 0.783] Rust|
|vec_owned|32768|38.8387|131.2985|40.9928|40.8533|32.5438|30.5703|30.8827|1.052× [1.035, 1.065] tep|0.787× [0.765, 0.798] C|
|direct_call|32768|52.4181|52.3632|52.3796|52.3446|52.3627|34.8835|52.3927|0.999× [0.986, 1.010] inconclusive|0.665× [0.655, 0.671] C|
|direct_call|65536|104.8097|105.2191|105.0176|104.8827|104.8034|69.7569|104.8014|1.001× [0.991, 1.009] inconclusive|0.666× [0.658, 0.669] C|
|direct_call|131072|209.9667|209.7895|209.8345|209.7908|210.0898|139.4106|210.0693|0.999× [0.996, 1.016] inconclusive|0.664× [0.662, 0.672] C|
|indirect_call|32768|52.5354|52.5502|52.5379|52.5057|52.4529|34.9096|52.4600|0.999× [0.992, 1.005] inconclusive|0.664× [0.660, 0.672] C|
|indirect_call|65536|105.4303|104.9943|104.8747|105.2594|104.9230|69.8003|104.9752|0.998× [0.977, 1.008] inconclusive|0.662× [0.646, 0.666] C|
|indirect_call|131072|210.5033|209.7635|210.7748|210.4020|210.2835|139.6641|210.2908|1.000× [0.988, 1.009] inconclusive|0.663× [0.657, 0.672] C|
|generic_trait|32768|34.9994|35.0271|35.0293|34.9925|34.9762|43.5976|35.0174|1.000× [0.990, 1.004] inconclusive|0.999× [0.986, 1.004] inconclusive|
|generic_trait|65536|70.0275|70.0706|69.9799|70.0810|70.0568|87.1698|70.0710|1.001× [0.990, 1.013] inconclusive|1.000× [0.992, 1.012] inconclusive|
|generic_trait|131072|139.7848|140.4399|140.3985|140.1756|140.0011|174.5905|140.8716|1.003× [0.992, 1.012] inconclusive|1.002× [0.992, 1.011] inconclusive|
|closure|32768|34.9496|34.9950|35.0314|34.9577|34.9711|43.5404|35.1016|1.000× [0.990, 1.014] inconclusive|1.001× [0.990, 1.006] inconclusive|
|closure|65536|69.4284|69.6383|69.5390|69.6286|69.5694|86.4673|69.7028|1.003× [0.994, 1.010] inconclusive|1.002× [0.994, 1.008] inconclusive|
|closure|131072|139.0577|139.5017|139.5214|139.3541|139.5687|173.9638|139.6801|1.002× [0.995, 1.008] inconclusive|1.004× [0.995, 1.008] inconclusive|
|enum_match|8192|16.5821|16.5515|16.6294|16.4753|14.3901|12.3413|14.7419|0.994× [0.982, 1.007] inconclusive|0.744× [0.734, 0.758] C|
|enum_match|16384|33.0802|33.1060|33.1130|33.1204|28.8226|24.7243|29.3836|1.001× [0.989, 1.017] inconclusive|0.747× [0.740, 0.761] C|
|enum_match|32768|66.2004|66.4119|66.5684|66.2199|57.5624|49.2451|58.8089|1.000× [0.986, 1.002] inconclusive|0.744× [0.735, 0.750] C|
|sqlite_insert_sum|64|87.8639|92.4610|91.9305|92.2722|92.5180|95.8213|95.7206|1.050× [0.760, 1.338] inconclusive|1.053× [0.735, 1.340] inconclusive|
|sqlite_insert_sum|128|185.0928|174.0425|183.7615|179.2970|176.2947|169.4773|184.1488|0.969× [0.754, 1.278] inconclusive|0.916× [0.723, 1.228] inconclusive|
|sqlite_insert_sum|256|221.4323|220.8967|233.4275|214.7072|220.1668|226.8293|226.8140|0.970× [0.784, 1.297] inconclusive|0.994× [0.757, 1.261] inconclusive|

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

tep 6 · C 87 · Rust 45 · inconclusive 21 · unavailable 0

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
|vec_growth|8192|9.5072|30.9074|10.3966|10.3739|7.8854|7.7063|7.7624|1.091× [1.073, 1.111] tep|0.811× [0.793, 0.832] C|
|vec_growth|16384|18.8970|61.5508|20.6804|20.6896|15.8787|15.2275|15.2629|1.095× [1.077, 1.109] tep|0.806× [0.790, 0.827] C|
|vec_growth|32768|37.9262|123.0630|41.0348|41.2279|30.1951|30.3067|30.1101|1.087× [1.064, 1.101] tep|0.794× [0.776, 0.804] Rust|
|hashmap_lookup|1024|11.6290|25.5114|11.6524|11.7844|5.2908|5.1325|18.8068|1.013× [0.996, 1.027] inconclusive|0.441× [0.433, 0.452] C|
|hashmap_lookup|2048|28.3643|56.4028|28.8260|28.6998|13.7371|12.6113|38.0438|1.012× [0.967, 1.060] inconclusive|0.445× [0.427, 0.458] C|
|hashmap_lookup|4096|73.6938|126.0948|70.7199|70.8067|49.0399|36.9468|77.0331|0.961× [0.927, 1.017] inconclusive|0.501× [0.481, 0.518] C|
|hashmap_remove|1024|14.7381|29.1773|15.8983|16.0285|5.3301|5.0879|21.3135|1.088× [1.063, 1.106] tep|0.345× [0.333, 0.351] C|
|hashmap_remove|2048|37.1230|66.3858|47.1600|46.7603|12.4803|14.0768|42.7973|1.260× [1.222, 1.293] tep|0.336× [0.326, 0.344] C|
|hashmap_remove|4096|100.3078|152.4108|115.1500|115.5888|34.9727|52.1860|86.8743|1.152× [1.131, 1.179] tep|0.349× [0.337, 0.367] C|
|hashset|1024|9.5944|24.2903|9.9574|9.8582|7.4870|8.1858|25.4761|1.027× [0.991, 1.056] inconclusive|0.780× [0.759, 0.805] C|
|hashset|2048|27.7841|60.7935|33.5976|34.1683|22.6888|36.8593|51.1153|1.230× [1.162, 1.284] tep|0.817× [0.771, 0.848] C|
|hashset|4096|105.2125|162.4813|107.8520|109.6380|94.0395|102.3090|103.0038|1.042× [0.986, 1.073] inconclusive|0.894× [0.845, 0.926] C|
|treemap|512|47.9790|53.4622|47.7938|47.8833|62.1580|61.7054|24.5479|0.998× [0.981, 1.019] inconclusive|0.512× [0.498, 0.526] Rust|
|treemap|1024|114.0422|125.3333|116.9197|115.8381|138.4150|135.3303|71.6978|1.016× [0.991, 1.041] inconclusive|0.629× [0.614, 0.643] Rust|
|treemap|2048|261.2570|278.9198|266.8102|266.7655|298.7485|290.0978|159.1712|1.021× [1.002, 1.032] tep|0.609× [0.599, 0.615] Rust|
|treeset|512|48.8450|54.5010|52.4472|52.5305|90.1168|87.4507|29.2098|1.075× [1.050, 1.099] tep|0.598× [0.579, 0.611] Rust|
|treeset|1024|118.9871|130.0301|125.0609|125.0769|202.6027|195.2842|88.0506|1.051× [1.025, 1.071] tep|0.740× [0.722, 0.755] Rust|
|treeset|2048|269.8628|292.2435|277.3752|277.3045|505.8620|458.7570|211.1350|1.028× [1.014, 1.048] tep|0.782× [0.774, 0.798] Rust|
|deque|2048|10.1646|20.4754|10.5617|10.6456|2.2579|2.5057|5.0682|1.047× [1.023, 1.064] tep|0.222× [0.217, 0.226] C|
|deque|4096|21.6044|41.2029|22.3839|22.4515|4.4983|4.9698|10.2361|1.039× [0.989, 1.070] inconclusive|0.208× [0.199, 0.214] C|
|deque|8192|44.1703|81.5702|45.9612|45.9977|8.9451|9.9005|20.3362|1.041× [1.020, 1.059] tep|0.203× [0.199, 0.204] C|
|binary_heap|1024|46.3482|53.5180|55.5016|55.8811|24.0306|27.7330|21.2104|1.206× [1.163, 1.249] tep|0.458× [0.445, 0.468] Rust|
|binary_heap|2048|120.3891|133.2741|135.3932|134.2924|50.0123|95.9691|49.6463|1.115× [1.098, 1.141] tep|0.412× [0.400, 0.418] Rust|
|binary_heap|4096|269.7473|295.8777|296.2677|297.7853|97.5515|223.2350|113.5859|1.104× [1.081, 1.126] tep|0.362× [0.352, 0.367] C|
|sort_dedup|1024|17.1879|21.4067|18.6705|18.9498|34.1029|32.9251|8.7668|1.103× [1.048, 1.186] tep|0.510× [0.493, 0.532] Rust|
|sort_dedup|2048|79.3503|85.2085|83.5781|84.6687|84.4555|80.6466|17.5825|1.067× [0.991, 1.138] inconclusive|0.222× [0.214, 0.239] Rust|
|sort_dedup|4096|189.0987|209.5875|200.8930|203.1345|188.2148|179.5935|37.3270|1.074× [1.046, 1.114] tep|0.197× [0.193, 0.202] Rust|
|dynamic_trait|32768|43.6045|43.6128|43.5927|43.5942|43.5863|43.5949|43.6249|1.000× [0.997, 1.011] inconclusive|1.000× [0.994, 1.006] inconclusive|
|dynamic_trait|65536|87.2173|87.4549|87.1819|87.2862|87.1778|87.1958|87.2485|1.001× [0.993, 1.007] inconclusive|1.000× [0.990, 1.008] inconclusive|
|dynamic_trait|131072|174.3988|174.7078|174.3693|174.3600|174.3707|175.1103|175.3408|1.000× [0.989, 1.007] inconclusive|1.000× [0.988, 1.010] inconclusive|
|iterator_fused|8192|8.7717|8.7767|8.8183|8.7670|8.8181|8.5174|8.0358|0.999× [0.987, 1.010] inconclusive|0.916× [0.905, 0.933] Rust|
|iterator_fused|16384|17.5391|17.5473|17.5376|17.5587|17.0751|17.0597|16.0262|1.001× [0.991, 1.016] inconclusive|0.914× [0.903, 0.922] Rust|
|iterator_fused|32768|35.1634|35.0747|35.0721|35.0642|33.8552|34.2996|31.9575|0.997× [0.981, 1.011] inconclusive|0.909× [0.900, 0.918] Rust|
|iterator_stored|8192|13.6627|13.6380|13.6138|13.6279|8.4999|8.5260|182.8157|0.997× [0.986, 1.011] inconclusive|0.622× [0.597, 0.638] C|
|iterator_stored|16384|27.1892|27.1777|27.4012|27.2109|16.7194|17.0752|367.9810|1.001× [0.990, 1.016] inconclusive|0.615× [0.603, 0.635] C|
|iterator_stored|32768|54.4393|54.4446|54.4151|54.4760|33.1291|34.3206|733.3875|1.001× [0.989, 1.017] inconclusive|0.609× [0.590, 0.621] C|
|option_result|8192|11.0902|10.5549|11.7680|11.8499|9.2648|8.9456|9.1650|1.069× [1.040, 1.099] tep|0.807× [0.790, 0.819] C|
|option_result|16384|22.4779|21.6426|23.7559|23.7696|18.3315|17.9942|18.3110|1.057× [1.034, 1.084] tep|0.801× [0.786, 0.823] C|
|option_result|32768|45.9083|42.5532|47.4577|47.7533|36.8745|36.4272|36.5403|1.040× [1.011, 1.073] tep|0.793× [0.770, 0.816] C|
|box_drop|1024|18.7616|23.7762|18.8100|18.8121|13.4460|13.3133|18.4275|1.003× [0.974, 1.023] inconclusive|0.710× [0.682, 0.734] C|
|box_drop|2048|37.7208|48.1322|37.8504|37.5918|26.6386|26.6128|37.2220|0.997× [0.969, 1.019] inconclusive|0.706× [0.683, 0.724] C|
|box_drop|4096|79.6362|101.5190|81.2211|81.1142|56.4958|56.5513|78.3511|1.019× [0.994, 1.057] inconclusive|0.709× [0.680, 0.729] C|
|string_build|1024|4.8091|6.4954|4.8770|4.8659|1.9408|2.5647|3.8174|1.012× [0.995, 1.033] inconclusive|0.404× [0.396, 0.417] C|
|string_build|2048|9.4025|12.7328|9.4637|9.4634|3.7614|4.9301|7.5431|1.006× [0.986, 1.020] inconclusive|0.400× [0.390, 0.413] C|
|string_build|4096|18.5414|25.3632|18.6447|18.6787|7.3720|9.5130|14.7696|1.007× [0.993, 1.026] inconclusive|0.398× [0.391, 0.412] C|
|string_find|1024|3.5645|16.3013|3.5755|3.5780|0.9537|0.9528|4.0884|1.004× [0.987, 1.010] inconclusive|0.267× [0.260, 0.272] C|
|string_find|2048|6.8865|32.4531|6.8935|6.9099|1.7810|1.6511|8.0237|1.003× [0.991, 1.026] inconclusive|0.240× [0.235, 0.245] C|
|string_find|4096|13.4646|64.0872|13.4810|13.5542|3.3850|3.2046|15.7793|1.007× [0.992, 1.014] inconclusive|0.238× [0.225, 0.243] C|
|string_split|1024|6.4905|21.9736|6.5309|6.5510|6.6578|6.4536|11.5209|1.009× [0.991, 1.025] inconclusive|0.994× [0.977, 1.008] inconclusive|
|string_split|2048|12.6457|43.4783|12.6016|12.6520|13.0344|12.6871|23.0428|1.000× [0.979, 1.026] inconclusive|1.003× [0.982, 1.026] inconclusive|
|string_split|4096|24.6543|86.4554|24.7047|24.7127|26.1132|25.2535|45.1611|1.002× [0.991, 1.023] inconclusive|1.024× [1.009, 1.047] tep|
|string_replace|1024|11.2594|31.4863|11.3842|11.3556|7.9042|8.6721|12.5080|1.009× [0.995, 1.028] inconclusive|0.702× [0.691, 0.738] C|
|string_replace|2048|22.0388|62.5559|22.1546|22.1371|15.3898|17.0111|24.7385|1.004× [0.990, 1.017] inconclusive|0.698× [0.686, 0.721] C|
|string_replace|4096|52.9063|133.2245|54.4035|54.7321|30.5270|33.9996|49.2261|1.035× [1.011, 1.051] tep|0.577× [0.568, 0.590] C|
|utf8_validate|1024|10.2366|39.9386|11.2712|11.3261|5.4486|4.6508|8.0444|1.106× [1.085, 1.119] tep|0.454× [0.446, 0.464] C|
|utf8_validate|2048|20.3300|78.7064|22.5377|22.6171|10.7909|9.1947|15.9928|1.112× [1.091, 1.130] tep|0.452× [0.445, 0.463] C|
|utf8_validate|4096|40.7342|157.8287|45.2118|45.0463|22.0541|18.4049|32.1484|1.106× [1.085, 1.127] tep|0.452× [0.441, 0.462] C|
|format_interpolate|256|12.2024|11.7101|11.6096|11.5157|13.4649|13.3981|12.6615|0.944× [0.928, 0.965] dev2|1.038× [1.004, 1.110] tep|
|format_interpolate|512|24.2788|23.1068|23.0930|23.0714|26.8060|27.2493|25.5996|0.950× [0.921, 0.975] dev2|1.054× [1.014, 1.087] tep|
|format_interpolate|1024|47.6608|45.9913|45.8654|45.6497|52.8842|54.4913|49.5321|0.958× [0.936, 0.975] dev2|1.039× [1.012, 1.076] tep|
|integer_parse|2048|11.2295|11.1487|11.1474|11.1337|22.8607|22.4322|9.2770|0.991× [0.975, 1.011] inconclusive|0.826× [0.811, 0.839] Rust|
|integer_parse|4096|22.2423|22.2667|22.3180|22.2297|46.3501|45.2163|18.4487|0.999× [0.984, 1.008] inconclusive|0.829× [0.819, 0.841] Rust|
|integer_parse|8192|44.9380|44.8778|44.6805|44.7724|92.3359|90.3059|37.1182|0.996× [0.978, 1.018] inconclusive|0.826× [0.810, 0.841] Rust|
|float_parse|256|15.8343|17.5323|15.8915|16.0513|10.8106|10.7557|2.9394|1.014× [0.995, 1.037] inconclusive|0.186× [0.183, 0.192] Rust|
|float_parse|512|31.5125|35.0194|31.9661|32.2723|21.5279|21.5050|5.8542|1.024× [1.008, 1.056] tep|0.186× [0.184, 0.190] Rust|
|float_parse|1024|62.8758|69.5332|63.2946|63.3435|43.2068|42.8584|11.6077|1.007× [0.995, 1.025] inconclusive|0.185× [0.183, 0.187] Rust|
|json_roundtrip|128|23.3567|29.2358|24.7780|24.6838|7.8210|7.6896|4.3045|1.057× [1.036, 1.075] tep|0.184× [0.179, 0.190] Rust|
|json_roundtrip|256|46.0038|57.8771|49.0087|49.1479|15.7172|15.4001|8.2992|1.068× [1.046, 1.087] tep|0.180× [0.175, 0.190] Rust|
|json_roundtrip|512|89.7694|112.9359|94.6390|95.1173|30.4723|30.2161|16.3011|1.060× [1.047, 1.072] tep|0.182× [0.176, 0.191] Rust|
|csv_roundtrip|128|36.8785|38.3111|37.9898|38.2179|12.6036|12.0549|20.6077|1.036× [1.015, 1.053] tep|0.327× [0.319, 0.341] C|
|csv_roundtrip|256|76.4815|78.7223|78.8925|78.8447|24.3205|23.6635|39.4640|1.031× [1.014, 1.052] tep|0.309× [0.302, 0.325] C|
|csv_roundtrip|512|148.4802|152.5793|152.1320|153.3305|48.4323|46.5304|76.4146|1.033× [1.013, 1.054] tep|0.313× [0.307, 0.321] C|
|thread_spawn_join|2|24.1735|24.6053|24.9207|25.5289|23.0915|23.4077|25.7015|1.056× [0.915, 1.146] inconclusive|0.955× [0.848, 1.026] inconclusive|
|thread_spawn_join|4|49.1505|47.8622|48.0150|48.2579|45.7097|45.1097|48.9509|0.982× [0.889, 1.068] inconclusive|0.918× [0.829, 1.023] inconclusive|
|thread_spawn_join|8|97.4799|97.9629|97.0719|97.7201|90.7200|93.3856|101.6468|1.002× [0.906, 1.083] inconclusive|0.931× [0.843, 0.997] C|
|mutex|2048|45.0720|44.4839|44.6792|46.0520|8.6287|8.9467|31.0113|1.022× [0.776, 1.267] inconclusive|0.191× [0.154, 0.251] C|
|mutex|4096|75.2377|78.3593|82.2053|74.3412|20.0270|20.2720|52.0957|0.988× [0.565, 1.858] inconclusive|0.266× [0.110, 0.365] C|
|mutex|8192|175.7524|170.1370|170.1002|167.5296|34.8280|33.0469|118.7390|0.953× [0.717, 1.319] inconclusive|0.188× [0.144, 0.252] C|
|rwlock|1024|115.0720|119.3595|113.2532|127.5737|86.4276|87.5816|41.3023|1.109× [0.588, 1.772] inconclusive|0.359× [0.190, 0.563] Rust|
|rwlock|2048|219.4165|231.0405|229.9480|215.8790|170.8690|160.8400|73.2505|0.984× [0.658, 1.587] inconclusive|0.334× [0.207, 0.545] Rust|
|rwlock|4096|413.9597|433.2840|375.1388|395.1855|306.3740|297.0030|136.4320|0.955× [0.768, 1.397] inconclusive|0.330× [0.247, 0.444] Rust|
|atomic_two_threads|4096|188.2503|182.9695|185.4413|197.1098|135.9421|147.1587|100.0866|1.047× [0.870, 1.206] inconclusive|0.532× [0.449, 0.585] Rust|
|atomic_two_threads|8192|359.7700|350.7960|355.8040|372.0690|241.1395|281.5457|177.7462|1.034× [0.771, 1.246] inconclusive|0.494× [0.401, 0.608] Rust|
|atomic_two_threads|16384|794.9065|726.7950|799.0800|768.5005|535.1545|531.3175|344.8370|0.967× [0.827, 1.192] inconclusive|0.434× [0.388, 0.559] Rust|
|bounded_channel|512|128.0284|130.7653|125.5516|132.3399|98.1463|102.7654|40.2673|1.034× [0.893, 1.170] inconclusive|0.315× [0.277, 0.344] Rust|
|bounded_channel|1024|246.5955|246.1840|260.0110|253.5175|199.4812|208.2657|58.2163|1.028× [0.936, 1.197] inconclusive|0.236× [0.212, 0.265] Rust|
|bounded_channel|2048|523.7800|485.9835|484.9500|520.1675|404.8620|424.0025|90.2352|0.993× [0.839, 1.269] inconclusive|0.172× [0.153, 0.212] Rust|
|thread_pool|64|86.3603|86.7162|87.0505|87.8122|17.1887|16.8639|17.0277|1.017× [0.973, 1.053] inconclusive|0.195× [0.187, 0.205] C|
|thread_pool|128|155.0153|159.0132|156.4768|157.3198|16.9324|17.2180|17.2158|1.015× [0.970, 1.063] inconclusive|0.109× [0.105, 0.115] C|
|thread_pool|256|298.3972|297.2862|293.8277|293.0110|16.6860|16.9926|18.6895|0.982× [0.938, 1.043] inconclusive|0.056× [0.054, 0.059] C|
|parallel_sum_1|65536|129.0421|317.4070|137.4050|137.9380|84.4082|74.5088|86.6423|1.069× [1.008, 1.127] tep|0.577× [0.515, 0.640] C|
|parallel_sum_1|131072|248.3903|627.4495|263.9300|265.9910|164.4692|142.0490|180.7380|1.071× [1.018, 1.123] tep|0.572× [0.509, 0.633] C|
|parallel_sum_1|262144|485.4990|1225.8240|519.8830|525.4990|303.9770|280.2195|329.2435|1.082× [1.013, 1.138] tep|0.577× [0.512, 0.610] C|
|parallel_sum_2|65536|103.8548|290.0023|112.4543|112.5969|74.7496|66.0248|76.9272|1.084× [1.040, 1.122] tep|0.636× [0.616, 0.658] C|
|parallel_sum_2|131072|178.0453|578.2790|194.4935|194.2600|135.0618|114.4123|135.1977|1.091× [1.071, 1.121] tep|0.643× [0.628, 0.683] C|
|parallel_sum_2|262144|324.9943|1099.2785|360.2910|361.0575|248.2340|206.1705|250.5958|1.111× [1.094, 1.134] tep|0.634× [0.615, 0.666] C|
|parallel_sum_4|65536|117.6474|314.3105|126.3660|126.9546|79.8121|70.2316|81.6759|1.079× [1.021, 1.132] tep|0.597× [0.566, 0.621] C|
|parallel_sum_4|131072|185.8050|587.1805|204.0640|201.6630|134.1435|113.4680|138.2410|1.085× [1.051, 1.134] tep|0.611× [0.589, 0.646] C|
|parallel_sum_4|262144|324.3342|1109.4725|371.1360|367.1040|239.2140|197.9130|242.1320|1.132× [1.040, 1.202] tep|0.610× [0.566, 0.655] C|
|parallel_sort_2|2048|86.8381|92.5326|86.4191|86.8090|42.1385|46.2707|31.7411|1.000× [0.976, 1.030] inconclusive|0.366× [0.355, 0.381] Rust|
|parallel_sort_2|4096|150.5287|161.8735|149.9043|149.4962|71.7078|79.0486|46.8817|0.993× [0.965, 1.043] inconclusive|0.311× [0.301, 0.350] Rust|
|parallel_sort_2|8192|284.7077|309.7125|286.7110|284.7063|140.8130|161.2883|88.1150|1.000× [0.974, 1.027] inconclusive|0.309× [0.289, 0.341] Rust|
|async_spawn_yield|128|62.6999|62.6170|63.3367|62.8728|0.5862|0.5396|12.2296|1.003× [0.881, 1.191] inconclusive|0.009× [0.008, 0.011] C|
|async_spawn_yield|256|117.3773|126.0514|121.7738|119.0053|1.0760|1.0141|24.3648|1.014× [0.953, 1.057] inconclusive|0.009× [0.008, 0.009] C|
|async_spawn_yield|512|241.0290|260.0942|250.2268|240.9263|2.1988|2.0253|53.0354|1.000× [0.810, 1.292] inconclusive|0.008× [0.007, 0.011] C|
|cancel_child|512|160.3885|157.2570|154.6095|158.1062|18.2986|17.5794|21.6625|0.986× [0.682, 1.322] inconclusive|0.110× [0.077, 0.154] C|
|cancel_child|1024|229.2115|240.5435|243.5640|227.9105|16.5557|16.0514|21.5222|0.994× [0.771, 1.293] inconclusive|0.070× [0.049, 0.087] C|
|cancel_child|2048|402.9350|400.8680|397.7255|402.7390|17.5740|16.1483|28.4002|1.000× [0.944, 1.070] inconclusive|0.040× [0.036, 0.048] C|
|buffered_lines|512|113.5320|214.2404|115.7166|117.7018|60.8656|58.7375|72.3910|1.037× [0.847, 1.211] inconclusive|0.517× [0.427, 0.616] C|
|buffered_lines|1024|176.0905|376.7470|187.2090|191.3260|82.2904|81.4510|109.8164|1.087× [0.775, 1.441] inconclusive|0.463× [0.327, 0.641] C|
|buffered_lines|2048|260.9223|572.3330|279.9455|281.6735|100.0205|101.5541|142.7425|1.080× [0.745, 1.415] inconclusive|0.383× [0.285, 0.524] C|
|file_roundtrip|32768|55.4956|218.7475|85.4401|88.2377|44.0226|50.1872|39.2809|1.590× [1.037, 2.088] tep|0.708× [0.473, 0.953] Rust|
|file_roundtrip|65536|111.1423|562.8010|187.4882|187.5295|75.3880|96.3897|62.1149|1.687× [1.431, 2.166] tep|0.559× [0.480, 0.672] Rust|
|file_roundtrip|131072|119.9833|700.4270|226.6623|233.3785|81.9164|96.4458|53.9845|1.945× [1.485, 2.483] tep|0.450× [0.352, 0.571] Rust|
|directory_roundtrip|4|107.9838|111.8233|103.6535|112.0266|106.8664|112.4949|103.6959|1.037× [0.862, 1.339] inconclusive|0.960× [0.774, 1.273] inconclusive|
|directory_roundtrip|8|102.6511|110.0470|103.2965|109.0678|100.3870|103.3780|107.1580|1.063× [0.578, 1.582] inconclusive|0.978× [0.557, 1.494] inconclusive|
|directory_roundtrip|16|292.2623|285.3177|301.7197|294.1110|285.7320|271.8152|304.3430|1.006× [0.769, 1.376] inconclusive|0.930× [0.746, 1.236] inconclusive|
|tcp_echo|8|69.6792|68.8563|69.0278|68.5279|64.9763|63.8408|67.6368|0.983× [0.726, 1.356] inconclusive|0.916× [0.650, 1.289] inconclusive|
|tcp_echo|16|89.5008|89.0620|91.5705|87.2085|86.7749|81.0203|88.1961|0.974× [0.695, 1.299] inconclusive|0.905× [0.659, 1.240] inconclusive|
|tcp_echo|32|229.6611|228.9505|217.2082|219.3785|185.9215|185.4497|211.1763|0.955× [0.370, 2.709] inconclusive|0.807× [0.312, 1.160] inconclusive|
|udp_echo|16|76.9932|76.9370|78.4516|79.9339|59.9297|58.7184|60.1661|1.038× [0.876, 1.149] inconclusive|0.763× [0.665, 0.864] C|
|udp_echo|32|125.2313|131.1365|126.9035|133.8940|94.7463|98.2095|100.0924|1.069× [0.691, 1.465] inconclusive|0.757× [0.502, 1.107] inconclusive|
|udp_echo|64|299.9855|292.6625|296.9120|291.4120|215.6170|209.3142|232.9785|0.971× [0.755, 1.363] inconclusive|0.698× [0.517, 0.982] C|
|process_status|1|539.9120|529.0885|534.8285|534.1555|532.6820|533.0090|520.3165|0.989× [0.870, 1.191] inconclusive|0.964× [0.849, 1.098] inconclusive|
|process_status|2|1067.1445|1127.8135|1019.1275|1055.5910|1151.3475|1012.0760|1085.3760|0.989× [0.757, 1.351] inconclusive|0.948× [0.765, 1.152] inconclusive|
|process_status|4|1918.9920|1807.1565|1722.3060|1805.1065|1823.8840|1832.4620|1866.9080|0.941× [0.454, 2.280] inconclusive|0.950× [0.446, 1.979] inconclusive|
|http_parse|32|58.2912|148.7143|53.6935|52.1336|8.2700|8.4365|14.0792|0.894× [0.775, 1.051] inconclusive|0.142× [0.119, 0.173] C|
|http_parse|64|102.2668|250.5415|97.5563|91.5436|14.7670|14.2206|24.1050|0.895× [0.499, 1.638] inconclusive|0.139× [0.078, 0.246] C|
|http_parse|128|177.0155|472.7755|157.4437|153.9497|23.5979|25.5276|40.5505|0.870× [0.599, 1.628] inconclusive|0.133× [0.089, 0.256] C|
|future_poll|512|118.3568|110.9887|103.8118|114.9401|1.1134|0.7232|17.7805|0.971× [0.694, 1.491] inconclusive|0.006× [0.004, 0.009] C|
|future_poll|1024|342.3505|349.4812|350.4567|349.1935|3.5288|1.9466|58.2186|1.020× [0.761, 1.340] inconclusive|0.006× [0.004, 0.008] C|
|future_poll|2048|490.3550|472.2895|467.0245|485.9720|5.0769|2.8648|76.6548|0.991× [0.772, 1.276] inconclusive|0.006× [0.005, 0.008] C|
|mutex_two_threads|1024|151.2460|119.4820|147.3345|156.1980|105.4065|111.8150|87.0174|1.033× [0.599, 1.605] inconclusive|0.575× [0.486, 0.865] Rust|
|mutex_two_threads|2048|312.5088|328.5350|329.1180|319.3740|195.0462|190.4675|149.9998|1.022× [0.955, 1.141] inconclusive|0.480× [0.437, 0.559] Rust|
|mutex_two_threads|4096|663.9490|656.7970|642.2005|656.5250|403.3830|394.0925|271.4125|0.989× [0.914, 1.098] inconclusive|0.409× [0.355, 0.504] Rust|

### native · B

tep 10 · C 44 · Rust 12 · inconclusive 27 · unavailable 0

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
|vec_borrowed|8192|9.2475|30.7016|10.2060|10.2236|7.6234|7.6011|7.6175|1.106× [1.097, 1.122] tep|0.822× [0.812, 0.860] C|
|vec_borrowed|16384|18.5607|61.1911|20.4031|20.4037|14.9527|15.0085|15.0396|1.099× [1.091, 1.109] tep|0.806× [0.802, 0.830] C|
|vec_borrowed|32768|37.4223|122.1959|40.8695|40.8365|30.1432|29.8430|29.9973|1.091× [1.078, 1.107] tep|0.797× [0.787, 0.809] C|
|vec_owned|8192|9.2750|30.6565|10.2249|10.2209|7.5790|7.6561|7.6056|1.102× [1.092, 1.121] tep|0.817× [0.808, 0.831] C|
|vec_owned|16384|18.6450|61.2554|20.4348|20.4751|15.0844|15.2052|15.0709|1.098× [1.088, 1.116] tep|0.808× [0.795, 0.826] Rust|
|vec_owned|32768|37.5131|123.1604|40.8580|40.9482|29.7884|30.0069|30.1634|1.092× [1.081, 1.109] tep|0.794× [0.786, 0.810] C|
|direct_call|32768|52.4375|52.3678|52.4057|52.3621|52.3699|34.8859|52.3769|0.999× [0.990, 1.001] inconclusive|0.665× [0.661, 0.671] C|
|direct_call|65536|104.7391|104.7210|104.7725|104.7338|105.2322|69.7786|104.7317|1.000× [0.995, 1.007] inconclusive|0.666× [0.660, 0.669] C|
|direct_call|131072|207.7032|209.5168|209.7663|209.1935|209.8433|139.4305|208.9758|1.007× [0.992, 1.011] inconclusive|0.671× [0.665, 0.676] C|
|indirect_call|32768|52.5209|52.5514|52.5003|52.6729|52.4546|43.7553|52.5136|1.003× [0.994, 1.013] inconclusive|0.833× [0.826, 0.847] C|
|indirect_call|65536|105.2018|105.1024|104.9962|105.0659|104.8570|87.2001|104.9343|0.999× [0.987, 1.011] inconclusive|0.829× [0.821, 0.840] C|
|indirect_call|131072|208.9743|208.9705|209.6920|209.4073|208.0633|173.1785|208.3582|1.002× [0.994, 1.009] inconclusive|0.829× [0.824, 0.837] C|
|generic_trait|32768|34.9775|34.8644|34.9196|34.9528|34.9232|43.5547|34.9781|0.999× [0.988, 1.024] inconclusive|0.998× [0.989, 1.009] inconclusive|
|generic_trait|65536|70.0296|69.9630|70.0053|69.9543|69.9447|87.1852|69.9621|0.999× [0.990, 1.011] inconclusive|0.999× [0.991, 1.006] inconclusive|
|generic_trait|131072|139.9709|140.0509|140.0639|139.9076|139.9991|174.8232|139.9743|1.000× [0.992, 1.007] inconclusive|1.000× [0.992, 1.012] inconclusive|
|closure|32768|35.0774|34.9981|35.0943|35.0158|34.9418|43.5840|35.0755|0.998× [0.983, 1.008] inconclusive|0.996× [0.984, 1.008] inconclusive|
|closure|65536|70.1331|69.9312|70.1656|69.9323|69.9596|87.1865|70.1368|0.997× [0.988, 1.004] inconclusive|0.998× [0.989, 1.010] inconclusive|
|closure|131072|140.8114|140.0456|140.1153|139.9794|139.7316|174.3638|141.0456|0.994× [0.986, 1.009] inconclusive|0.992× [0.985, 1.011] inconclusive|
|enum_match|8192|16.0074|15.9801|15.9894|15.9624|13.8801|12.3782|16.5597|0.997× [0.985, 1.003] inconclusive|0.773× [0.763, 0.789] C|
|enum_match|16384|32.0882|32.1411|31.9405|32.1898|27.8436|24.6251|33.1898|1.003× [0.980, 1.022] inconclusive|0.767× [0.755, 0.776] C|
|enum_match|32768|63.9121|64.0002|63.7882|63.8161|55.5665|49.2559|66.1679|0.998× [0.990, 1.009] inconclusive|0.771× [0.763, 0.785] C|
|sqlite_insert_sum|64|121.3648|115.8091|116.0267|123.5918|118.0948|114.3182|117.7038|1.018× [0.720, 1.621] inconclusive|0.942× [0.657, 1.550] inconclusive|
|sqlite_insert_sum|128|189.5775|184.2852|181.9863|181.3600|172.8702|180.4920|176.3503|0.957× [0.744, 1.262] inconclusive|0.912× [0.737, 1.216] inconclusive|
|sqlite_insert_sum|256|252.6690|250.3880|238.8545|249.2695|258.6065|250.2135|255.1025|0.987× [0.740, 1.406] inconclusive|0.990× [0.723, 1.421] inconclusive|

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
