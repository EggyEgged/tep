# Applications, deployment and optional optimization modes

[Main competition](index.html) · [CSV](../../results/linux-x64-dev3/supplement.csv) · [Raw JSON (gzip)](../../results/linux-x64-dev3/supplement.json.gz) · [Methods](../../../../docs/performance/METHODOLOGY.md)

This separate experiment uses the original five-way harness with 0.8 as its historical reference. The checked-in tuning and deployment runs used the first dev.3 build. The applications used the final build. See the [scope and reproduction notes](../../dev3/STUDIES.md).

Each row is a separate workload and size. Times are medians in µs per call, command or service request. A ratio above one favors current tep. Brackets bound the ratio of population medians with at least 95% coverage per row under independent sampling. Decisions use unrounded values. A dash denotes unavailable comparisons. C uses the faster compiler, with Clang alone on Wasm. When competitors win, the language is the fastest observed median. Intervals do not distinguish tied competitors from each other.

## Regression review

0 slower rows versus 0.8. Also flagged are any additional directly observed allocations or more than 5% growth in requested bytes or stripped size. Size and allocation flags are individual observations. A shared executable can flag several rows.

|Run|Profile|Class|Workload|N|0.8 / current|Review|
|---|---|---|---|---:|---|---|
|dev3-tuning|portable|B|vector_add|4096|4.891× [4.653, 5.123] tep|stripped_bytes|
|dev3-tuning|portable|B|dot_product|4096|5.271× [5.133, 5.389] tep|stripped_bytes|
|dev3-tuning|portable|B|matrix_multiply|16|3.747× [3.545, 3.967] tep|stripped_bytes|
|dev3-tuning|portable|B|integer_reduction|32768|2.085× [2.020, 2.197] tep|stripped_bytes|
|dev3-tuning|portable|B|heapsort|1024|1.066× [1.012, 1.107] tep|stripped_bytes|
|dev3-tuning|portable|B|binary_search|4096|14.100× [13.430, 14.685] tep|stripped_bytes|
|dev3-tuning|portable|C|matrix_transposed|16|1.956× [1.821, 2.073] tep|stripped_bytes|
|dev3-driver-apps|portable|D|parstats|4096|1.088× [0.998, 1.520] inconclusive|stripped_bytes|
|dev3-driver-apps|portable|D|parstats|8192|1.089× [0.990, 1.236] inconclusive|stripped_bytes|
|dev3-driver-apps|portable|D|parstats|16384|1.101× [0.992, 1.179] inconclusive|stripped_bytes|
|dev3-driver-apps|portable|D|mtproc|8|0.975× [0.823, 1.141] inconclusive|stripped_bytes|
|dev3-driver-apps|portable|D|mtproc|16|0.955× [0.549, 1.271] inconclusive|stripped_bytes|
|dev3-driver-apps|portable|D|mtproc|32|1.232× [0.602, 1.916] inconclusive|stripped_bytes|

## Comparisons by run and category

|Run|Build|Class|Rival|tep wins|C wins|Rust wins|0.8 wins|Inconclusive|Unavailable|
|---|---|---|---|---:|---:|---:|---:|---:|---:|
|dev3-tuning|portable|B|C|3|2|0|0|1|0|
|dev3-tuning|portable|B|Rust|5|0|1|0|0|0|
|dev3-tuning|portable|B|best|3|1|1|0|1|0|
|dev3-tuning|portable|B|previous|6|0|0|0|0|0|
|dev3-tuning|portable|C|C|0|1|0|0|0|0|
|dev3-tuning|portable|C|Rust|0|0|1|0|0|0|
|dev3-tuning|portable|C|best|0|1|0|0|0|0|
|dev3-tuning|portable|C|previous|1|0|0|0|0|0|
|dev3-tuning|o2|B|C|3|3|0|0|0|0|
|dev3-tuning|o2|B|Rust|4|0|1|0|1|0|
|dev3-tuning|o2|B|best|3|3|0|0|0|0|
|dev3-tuning|o2|B|previous|6|0|0|0|0|0|
|dev3-tuning|o2|C|C|0|1|0|0|0|0|
|dev3-tuning|o2|C|Rust|0|0|1|0|0|0|
|dev3-tuning|o2|C|best|0|0|1|0|0|0|
|dev3-tuning|o2|C|previous|1|0|0|0|0|0|
|dev3-tuning|lto|B|C|2|2|0|0|2|0|
|dev3-tuning|lto|B|Rust|4|0|2|0|0|0|
|dev3-tuning|lto|B|best|2|1|1|0|2|0|
|dev3-tuning|lto|B|previous|5|0|0|0|1|0|
|dev3-tuning|lto|C|C|0|1|0|0|0|0|
|dev3-tuning|lto|C|Rust|0|0|1|0|0|0|
|dev3-tuning|lto|C|best|0|1|0|0|0|0|
|dev3-tuning|lto|C|previous|0|0|0|0|1|0|
|dev3-tuning|pgo|B|C|3|3|0|0|0|0|
|dev3-tuning|pgo|B|Rust|4|0|2|0|0|0|
|dev3-tuning|pgo|B|best|3|2|1|0|0|0|
|dev3-tuning|pgo|B|previous|6|0|0|0|0|0|
|dev3-tuning|pgo|C|C|0|1|0|0|0|0|
|dev3-tuning|pgo|C|Rust|0|0|1|0|0|0|
|dev3-tuning|pgo|C|best|0|1|0|0|0|0|
|dev3-tuning|pgo|C|previous|1|0|0|0|0|0|
|dev3-deployment|portable|E|C|2|2|0|0|5|0|
|dev3-deployment|portable|E|Rust|4|0|0|0|5|0|
|dev3-deployment|portable|E|best|2|2|0|0|5|0|
|dev3-deployment|portable|E|previous|0|0|0|0|9|0|
|dev3-driver-apps|portable|D|C|0|21|0|0|6|6|
|dev3-driver-apps|portable|D|Rust|0|0|16|0|11|6|
|dev3-driver-apps|portable|D|best|0|10|13|0|4|6|
|dev3-driver-apps|portable|D|previous|3|0|0|0|30|0|
|dev3-driver-apps|native|D|C|0|24|0|0|3|6|
|dev3-driver-apps|native|D|Rust|0|0|17|0|10|6|
|dev3-driver-apps|native|D|best|0|9|15|0|3|6|
|dev3-driver-apps|native|D|previous|3|0|0|0|30|0|

## dev3-tuning · portable · B Matched

tep 3 · C 1 · Rust 1 · inconclusive 1 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|vector_add|4096|32.4838|6.6420|7.2045|7.1148|7.1363|1.071× [1.011, 1.107] tep|1.074× [1.026, 1.122] tep|1.071× [1.011, 1.107] tep|4.891× [4.653, 5.123] tep|
|dot_product|4096|31.1567|5.9108|6.3304|6.2237|6.3361|1.053× [1.021, 1.078] tep|1.072× [1.042, 1.116] tep|1.053× [1.021, 1.078] tep|5.271× [5.133, 5.389] tep|
|matrix_multiply|16|5.3995|1.4412|1.4513|1.7413|2.2363|1.007× [0.956, 1.065] inconclusive|1.552× [1.450, 1.670] tep|1.007× [0.956, 1.065] inconclusive|3.747× [3.545, 3.967] tep|
|integer_reduction|32768|17.7620|8.5185|12.3743|12.9153|12.0958|1.453× [1.406, 1.528] tep|1.420× [1.361, 1.483] tep|1.420× [1.361, 1.483] tep|2.085× [2.020, 2.197] tep|
|heapsort|1024|29.8348|27.9772|20.7463|27.0155|20.6219|0.742× [0.705, 0.784] C|0.737× [0.708, 0.771] Rust|0.737× [0.705, 0.771] Rust|1.066× [1.012, 1.107] tep|
|binary_search|4096|14.1354|1.0025|0.9605|1.4232|1.1877|0.958× [0.920, 0.986] C|1.185× [1.129, 1.231] tep|0.958× [0.920, 0.986] C|14.100× [13.430, 14.685] tep|

## dev3-tuning · portable · C Optimized

tep 0 · C 1 · Rust 0 · inconclusive 0 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|matrix_transposed|16|3.1346|1.6022|1.3595|1.3421|1.3650|0.838× [0.796, 0.878] C|0.852× [0.808, 0.909] Rust|0.838× [0.796, 0.878] C|1.956× [1.821, 2.073] tep|

## dev3-tuning · o2 · B Matched

tep 3 · C 3 · Rust 0 · inconclusive 0 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|vector_add|4096|31.9484|6.7390|7.1298|7.8011|7.0767|1.058× [1.016, 1.091] tep|1.050× [1.008, 1.083] tep|1.050× [1.008, 1.083] tep|4.741× [4.549, 4.947] tep|
|dot_product|4096|31.6220|5.9587|6.4030|6.2705|6.4086|1.052× [1.014, 1.076] tep|1.076× [1.034, 1.114] tep|1.052× [1.014, 1.076] tep|5.307× [5.054, 5.523] tep|
|matrix_multiply|16|5.2446|1.6468|1.3698|1.8356|2.0111|0.832× [0.807, 0.861] C|1.221× [1.183, 1.269] tep|0.832× [0.807, 0.861] C|3.185× [3.062, 3.349] tep|
|integer_reduction|32768|22.9438|8.2241|12.3465|12.9034|11.9617|1.501× [1.421, 1.544] tep|1.454× [1.377, 1.510] tep|1.454× [1.377, 1.510] tep|2.790× [2.618, 2.867] tep|
|heapsort|1024|27.0425|23.6754|20.0814|30.6393|20.2104|0.848× [0.817, 0.872] C|0.854× [0.824, 0.877] Rust|0.848× [0.817, 0.872] C|1.142× [1.096, 1.169] tep|
|binary_search|4096|14.1920|1.1597|0.9225|1.3824|1.1897|0.795× [0.775, 0.820] C|1.026× [1.000, 1.049] inconclusive|0.795× [0.775, 0.820] C|12.237× [11.858, 12.629] tep|

## dev3-tuning · o2 · C Optimized

tep 0 · C 0 · Rust 1 · inconclusive 0 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|matrix_transposed|16|5.0647|1.6531|1.3977|1.7467|1.3660|0.846× [0.819, 0.893] C|0.826× [0.798, 0.882] Rust|0.826× [0.798, 0.882] Rust|3.064× [2.979, 3.222] tep|

## dev3-tuning · lto · B Matched

tep 2 · C 1 · Rust 1 · inconclusive 2 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|vector_add|4096|8.9235|6.6698|7.0997|6.9726|7.0607|1.045× [1.003, 1.084] tep|1.059× [1.019, 1.091] tep|1.045× [1.003, 1.084] tep|1.338× [1.298, 1.387] tep|
|dot_product|4096|8.1820|5.9726|6.3981|6.2819|6.4895|1.052× [0.998, 1.095] inconclusive|1.087× [1.023, 1.139] tep|1.052× [0.998, 1.095] inconclusive|1.370× [1.304, 1.450] tep|
|matrix_multiply|16|3.5992|1.6816|1.6772|1.7237|2.1802|0.997× [0.957, 1.030] inconclusive|1.296× [1.230, 1.356] tep|0.997× [0.957, 1.030] inconclusive|2.140× [2.056, 2.197] tep|
|integer_reduction|32768|17.5919|8.1602|12.0391|12.7309|12.3224|1.475× [1.426, 1.504] tep|1.510× [1.483, 1.529] tep|1.475× [1.426, 1.504] tep|2.156× [2.124, 2.195] tep|
|heapsort|1024|28.3963|27.5474|20.1032|28.2974|19.7636|0.730× [0.702, 0.758] C|0.717× [0.685, 0.751] Rust|0.717× [0.685, 0.751] Rust|1.031× [0.979, 1.066] inconclusive|
|binary_search|4096|8.5922|1.2339|1.0367|1.4072|1.1716|0.840× [0.818, 0.874] C|0.949× [0.923, 0.994] Rust|0.840× [0.818, 0.874] C|6.963× [6.820, 7.206] tep|

## dev3-tuning · lto · C Optimized

tep 0 · C 1 · Rust 0 · inconclusive 0 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|matrix_transposed|16|1.6474|1.6340|1.3560|1.3426|1.3675|0.822× [0.791, 0.845] C|0.837× [0.804, 0.879] Rust|0.822× [0.791, 0.845] C|1.008× [0.980, 1.044] inconclusive|

## dev3-tuning · pgo · B Matched

tep 3 · C 2 · Rust 1 · inconclusive 0 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|vector_add|4096|22.8281|6.5933|7.2444|6.9965|7.1106|1.061× [1.033, 1.100] tep|1.078× [1.049, 1.127] tep|1.061× [1.033, 1.100] tep|3.462× [3.361, 3.580] tep|
|dot_product|4096|22.6340|5.9873|6.4025|6.3086|6.3456|1.054× [1.016, 1.105] tep|1.060× [1.027, 1.119] tep|1.054× [1.016, 1.105] tep|3.780× [3.629, 3.971] tep|
|matrix_multiply|16|4.8047|1.4302|1.2875|1.6829|3.8927|0.900× [0.866, 0.934] C|2.722× [2.566, 2.812] tep|0.900× [0.866, 0.934] C|3.360× [3.207, 3.470] tep|
|integer_reduction|32768|17.9309|8.3205|12.1656|12.6894|12.1127|1.462× [1.415, 1.499] tep|1.456× [1.390, 1.513] tep|1.456× [1.390, 1.499] tep|2.155× [2.088, 2.226] tep|
|heapsort|1024|32.0102|26.9758|19.7281|26.1286|19.6792|0.731× [0.694, 0.758] C|0.730× [0.687, 0.764] Rust|0.730× [0.687, 0.758] Rust|1.187× [1.115, 1.244] tep|
|binary_search|4096|9.5515|1.2679|0.9419|1.0347|1.0938|0.743× [0.718, 0.762] C|0.863× [0.831, 0.900] Rust|0.743× [0.718, 0.762] C|7.534× [7.263, 7.762] tep|

## dev3-tuning · pgo · C Optimized

tep 0 · C 1 · Rust 0 · inconclusive 0 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|matrix_transposed|16|3.8157|1.4888|1.3230|1.3423|1.3240|0.889× [0.866, 0.909] C|0.889× [0.864, 0.915] Rust|0.889× [0.864, 0.909] C|2.563× [2.496, 2.659] tep|

## dev3-deployment · portable · E Deployment

tep 2 · C 2 · Rust 0 · inconclusive 5 · unavailable 0

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|startup_empty|1|412.3675|401.3955|346.7670|345.4280|508.1245|0.861× [0.807, 0.927] C|1.266× [1.198, 1.346] tep|0.861× [0.807, 0.927] C|1.027× [0.964, 1.132] inconclusive|
|startup_args|1|447.0455|438.1290|388.5765|383.0065|533.1650|0.874× [0.777, 0.928] C|1.217× [1.093, 1.359] tep|0.874× [0.777, 0.928] C|1.020× [0.916, 1.129] inconclusive|
|freestanding_trace|1|208.1350|207.8445|210.7715|203.2990|206.7660|0.978× [0.691, 1.280] inconclusive|0.995× [0.713, 1.346] inconclusive|0.978× [0.691, 1.280] inconclusive|1.001× [0.730, 1.339] inconclusive|
|wasm_count|16384|6.4269|6.5078|7.0095|—|6.9589|1.077× [0.999, 1.530] inconclusive|1.069× [0.993, 1.311] inconclusive|1.069× [0.993, 1.311] inconclusive|0.988× [0.948, 1.040] inconclusive|
|wasm_count|32768|11.8392|12.1031|13.2762|—|13.2878|1.097× [1.064, 1.179] tep|1.098× [1.066, 1.240] tep|1.097× [1.064, 1.179] tep|0.978× [0.950, 1.040] inconclusive|
|wasm_count|65536|23.5484|23.4024|26.4530|—|26.4101|1.130× [1.100, 1.152] tep|1.129× [1.099, 1.143] tep|1.129× [1.099, 1.143] tep|1.006× [0.976, 1.047] inconclusive|
|wasm_escape|256|7.2974|6.9340|11.0693|—|8.0944|1.596× [0.380, 3.360] inconclusive|1.167× [0.372, 3.151] inconclusive|1.167× [0.372, 3.151] inconclusive|1.052× [0.500, 3.182] inconclusive|
|wasm_escape|512|10.1519|20.7696|12.6065|—|16.5439|0.607× [0.314, 2.741] inconclusive|0.797× [0.324, 2.482] inconclusive|0.607× [0.314, 2.482] inconclusive|0.489× [0.318, 2.925] inconclusive|
|wasm_escape|1024|40.1847|44.8943|34.6875|—|31.0797|0.773× [0.388, 2.340] inconclusive|0.692× [0.386, 2.204] inconclusive|0.692× [0.386, 2.204] inconclusive|0.895× [0.392, 2.336] inconclusive|

## dev3-driver-apps · portable · D Applications

tep 0 · C 10 · Rust 13 · inconclusive 4 · unavailable 6

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|jsonfmt|256|771.5820|728.1650|503.7280|495.8485|742.4235|0.681× [0.494, 0.906] C|1.020× [0.775, 1.348] inconclusive|0.681× [0.494, 0.906] C|1.060× [0.800, 1.459] inconclusive|
|jsonfmt|512|1009.2120|995.9995|552.9725|567.1770|958.7050|0.555× [0.484, 0.648] C|0.963× [0.841, 1.173] inconclusive|0.555× [0.484, 0.648] C|1.013× [0.918, 1.217] inconclusive|
|jsonfmt|1024|1790.2430|1674.0445|790.0390|793.5565|1477.0945|0.472× [0.354, 0.688] C|0.882× [0.652, 1.287] inconclusive|0.472× [0.354, 0.688] C|1.069× [0.822, 1.356] inconclusive|
|wordfreq|2048|1591.7890|1530.9450|1260.7875|1294.0170|901.6615|0.824× [0.750, 0.852] C|0.589× [0.535, 0.697] Rust|0.589× [0.535, 0.697] Rust|1.040× [0.971, 1.141] inconclusive|
|wordfreq|4096|2707.2800|2632.9140|1997.1795|2098.3415|1307.2645|0.759× [0.585, 0.903] C|0.497× [0.386, 0.577] Rust|0.497× [0.386, 0.577] Rust|1.028× [0.811, 1.153] inconclusive|
|wordfreq|8192|4801.2840|4555.6775|3252.2410|3291.4025|1936.2375|0.714× [0.659, 0.757] C|0.425× [0.389, 0.487] Rust|0.425× [0.389, 0.487] Rust|1.054× [0.985, 1.125] inconclusive|
|search|4096|956.0410|714.0650|651.0405|629.3600|571.0710|0.881× [0.719, 1.126] inconclusive|0.800× [0.706, 0.938] Rust|0.800× [0.706, 0.938] Rust|1.339× [1.151, 1.680] tep|
|search|8192|1594.2645|967.5335|801.8335|772.1210|710.4955|0.798× [0.656, 0.967] C|0.734× [0.608, 0.909] Rust|0.734× [0.608, 0.909] Rust|1.648× [1.378, 2.167] tep|
|search|16384|2682.9385|1498.1295|1021.8030|1014.4715|1010.3830|0.677× [0.585, 0.789] C|0.674× [0.590, 0.761] Rust|0.674× [0.585, 0.761] Rust|1.791× [1.605, 1.982] tep|
|csvstats|2048|1531.7165|1502.4370|850.3140|875.0965|712.7350|0.566× [0.455, 0.639] C|0.474× [0.371, 0.554] Rust|0.474× [0.371, 0.554] Rust|1.019× [0.828, 1.168] inconclusive|
|csvstats|4096|2704.6160|2566.8545|1153.4225|1238.5865|871.2390|0.449× [0.411, 0.478] C|0.339× [0.315, 0.384] Rust|0.339× [0.315, 0.384] Rust|1.054× [0.982, 1.119] inconclusive|
|csvstats|8192|5263.5120|4906.5460|1970.7920|2134.0425|1460.1150|0.402× [0.334, 0.472] C|0.298× [0.235, 0.362] Rust|0.298× [0.235, 0.362] Rust|1.073× [0.910, 1.176] inconclusive|
|calc|256|616.0605|655.8485|573.1455|548.7085|638.0375|0.837× [0.720, 0.997] C|0.973× [0.851, 1.097] inconclusive|0.837× [0.720, 0.997] C|0.939× [0.826, 1.161] inconclusive|
|calc|512|879.8695|917.9750|699.9720|725.2840|829.2210|0.763× [0.499, 0.906] C|0.903× [0.579, 1.123] inconclusive|0.763× [0.499, 0.906] C|0.958× [0.628, 1.223] inconclusive|
|calc|1024|1363.6335|1384.9555|1007.1970|1018.6490|1126.4855|0.727× [0.567, 0.799] C|0.813× [0.641, 0.955] Rust|0.727× [0.567, 0.799] C|0.985× [0.768, 1.173] inconclusive|
|parstats|4096|1417.2080|1302.3210|910.3085|911.9205|747.5105|0.699× [0.642, 0.754] C|0.574× [0.530, 0.629] Rust|0.574× [0.530, 0.629] Rust|1.088× [0.998, 1.520] inconclusive|
|parstats|8192|2323.7555|2133.1565|1416.2220|1414.3850|932.2210|0.663× [0.591, 0.721] C|0.437× [0.401, 0.470] Rust|0.437× [0.401, 0.470] Rust|1.089× [0.990, 1.236] inconclusive|
|parstats|16384|4174.1125|3790.0995|2306.1395|2388.0035|1276.6435|0.608× [0.535, 0.654] C|0.337× [0.296, 0.361] Rust|0.337× [0.296, 0.361] Rust|1.101× [0.992, 1.179] inconclusive|
|mtproc|8|648.0700|665.0240|—|—|—|—|—|—|0.975× [0.823, 1.141] inconclusive|
|mtproc|16|741.9360|776.7285|—|—|—|—|—|—|0.955× [0.549, 1.271] inconclusive|
|mtproc|32|1308.6715|1062.0460|—|—|—|—|—|—|1.232× [0.602, 1.916] inconclusive|
|http_fresh|64|94.4463|92.1639|79.3831|80.8581|79.9153|0.861× [0.732, 0.981] C|0.867× [0.735, 1.024] inconclusive|0.861× [0.732, 0.981] C|1.025× [0.849, 1.370] inconclusive|
|http_fresh|128|90.6673|89.9026|80.8754|79.5209|79.8254|0.885× [0.777, 1.005] inconclusive|0.888× [0.784, 0.987] Rust|0.885× [0.777, 0.987] C|1.009× [0.898, 1.189] inconclusive|
|http_fresh|256|91.4349|87.9004|77.2339|76.4151|75.8788|0.869× [0.733, 0.969] C|0.863× [0.734, 0.948] Rust|0.863× [0.733, 0.948] Rust|1.040× [0.848, 1.163] inconclusive|
|http_keepalive|64|84.9363|109.5360|78.4294|99.6057|67.3065|0.716× [0.408, 1.444] inconclusive|0.614× [0.422, 1.499] inconclusive|0.614× [0.408, 1.444] inconclusive|0.775× [0.501, 1.892] inconclusive|
|http_keepalive|128|66.5259|63.7869|54.4824|52.6857|53.3809|0.826× [0.783, 0.918] C|0.837× [0.784, 1.072] inconclusive|0.826× [0.783, 0.918] C|1.043× [0.973, 1.156] inconclusive|
|http_keepalive|256|65.1038|63.3493|52.3230|51.7145|52.2032|0.816× [0.766, 0.916] C|0.824× [0.770, 0.879] Rust|0.816× [0.766, 0.879] C|1.028× [0.957, 1.134] inconclusive|
|http_concurrent|64|190.5204|177.0124|155.5880|165.0095|161.0102|0.879× [0.586, 1.368] inconclusive|0.910× [0.593, 1.414] inconclusive|0.879× [0.586, 1.368] inconclusive|1.076× [0.706, 1.479] inconclusive|
|http_concurrent|128|160.5846|155.9987|140.9061|135.8454|147.4872|0.871× [0.594, 1.534] inconclusive|0.945× [0.605, 1.634] inconclusive|0.871× [0.594, 1.534] inconclusive|1.029× [0.683, 1.755] inconclusive|
|http_concurrent|256|110.4140|115.8762|94.7066|90.9314|92.5522|0.785× [0.410, 1.357] inconclusive|0.799× [0.392, 1.352] inconclusive|0.785× [0.392, 1.352] inconclusive|0.953× [0.505, 1.655] inconclusive|
|taskapi_sqlite|64|162.3572|146.3607|—|—|—|—|—|—|1.109× [0.579, 1.818] inconclusive|
|taskapi_sqlite|128|141.1396|141.0902|—|—|—|—|—|—|1.000× [0.776, 1.354] inconclusive|
|taskapi_sqlite|256|120.8815|115.7537|—|—|—|—|—|—|1.044× [0.866, 1.157] inconclusive|

## dev3-driver-apps · native · D Applications

tep 0 · C 9 · Rust 15 · inconclusive 3 · unavailable 6

|Workload|N|0.8|tep|Clang|GCC|Rust|C / tep|Rust / tep|Best / tep|0.8 / tep|
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
|jsonfmt|256|764.5210|751.3025|522.7580|509.3690|752.8415|0.678× [0.552, 0.861] C|1.002× [0.847, 1.318] inconclusive|0.678× [0.552, 0.861] C|1.018× [0.863, 1.356] inconclusive|
|jsonfmt|512|1000.0085|967.9410|605.0485|561.8075|975.5680|0.580× [0.527, 0.640] C|1.008× [0.882, 1.097] inconclusive|0.580× [0.527, 0.640] C|1.033× [0.939, 1.156] inconclusive|
|jsonfmt|1024|1789.1110|1715.7295|833.3140|826.7955|1553.8650|0.482× [0.348, 0.541] C|0.906× [0.669, 1.106] inconclusive|0.482× [0.348, 0.541] C|1.043× [0.763, 1.250] inconclusive|
|wordfreq|2048|1611.6555|1576.7200|1332.0185|1333.6590|974.8745|0.845× [0.723, 0.948] C|0.618× [0.526, 0.689] Rust|0.618× [0.526, 0.689] Rust|1.022× [0.917, 1.352] inconclusive|
|wordfreq|4096|2855.2170|2669.4620|2006.9010|1993.4270|1280.9580|0.747× [0.695, 0.826] C|0.480× [0.447, 0.537] Rust|0.480× [0.447, 0.537] Rust|1.070× [0.965, 1.158] inconclusive|
|wordfreq|8192|4941.1705|4747.8260|3358.9145|3315.0650|1966.9970|0.698× [0.638, 0.782] C|0.414× [0.383, 0.464] Rust|0.414× [0.383, 0.464] Rust|1.041× [0.986, 1.119] inconclusive|
|search|4096|938.2910|678.0560|638.3525|620.1295|592.3600|0.915× [0.837, 1.004] inconclusive|0.874× [0.786, 1.013] inconclusive|0.874× [0.786, 1.004] inconclusive|1.384× [1.300, 1.535] tep|
|search|8192|1521.3565|919.2460|787.2765|799.9350|708.3860|0.856× [0.736, 0.943] C|0.771× [0.687, 0.877] Rust|0.771× [0.687, 0.877] Rust|1.655× [1.496, 1.866] tep|
|search|16384|2692.1870|1472.6910|1022.3905|1004.4150|1010.3160|0.682× [0.592, 0.765] C|0.686× [0.618, 0.781] Rust|0.682× [0.592, 0.765] C|1.828× [1.684, 1.968] tep|
|csvstats|2048|1595.1715|1465.3270|831.7105|888.4870|708.0930|0.568× [0.500, 0.606] C|0.483× [0.424, 0.534] Rust|0.483× [0.424, 0.534] Rust|1.089× [0.941, 1.139] inconclusive|
|csvstats|4096|2774.3510|2652.9695|1165.8750|1300.5640|944.5985|0.439× [0.404, 0.491] C|0.356× [0.323, 0.458] Rust|0.356× [0.323, 0.458] Rust|1.046× [0.928, 1.195] inconclusive|
|csvstats|8192|4905.7185|4853.9980|1801.0730|1974.3565|1318.1155|0.371× [0.340, 0.425] C|0.272× [0.248, 0.309] Rust|0.272× [0.248, 0.309] Rust|1.011× [0.938, 1.143] inconclusive|
|calc|256|624.3405|625.4855|528.6940|568.1430|649.3540|0.845× [0.767, 0.948] C|1.038× [0.901, 1.182] inconclusive|0.845× [0.767, 0.948] C|0.998× [0.896, 1.164] inconclusive|
|calc|512|978.7865|935.9225|757.4690|819.4165|1056.2910|0.809× [0.410, 1.318] inconclusive|1.129× [0.483, 1.635] inconclusive|0.809× [0.410, 1.318] inconclusive|1.046× [0.501, 1.604] inconclusive|
|calc|1024|1372.1220|1372.6380|1053.0180|1095.9165|1206.1565|0.767× [0.671, 0.912] C|0.879× [0.742, 1.065] inconclusive|0.767× [0.671, 0.912] C|1.000× [0.890, 1.150] inconclusive|
|parstats|4096|1370.1145|1320.3115|889.3570|924.0845|750.5680|0.674× [0.601, 0.768] C|0.568× [0.503, 0.682] Rust|0.568× [0.503, 0.682] Rust|1.038× [0.935, 1.166] inconclusive|
|parstats|8192|2203.4830|2055.6765|1276.9160|1313.6120|859.6635|0.621× [0.580, 0.675] C|0.418× [0.382, 0.458] Rust|0.418× [0.382, 0.458] Rust|1.072× [0.997, 1.130] inconclusive|
|parstats|16384|4285.5455|3884.0470|2337.1130|2610.1605|1246.0140|0.602× [0.509, 0.695] C|0.321× [0.272, 0.426] Rust|0.321× [0.272, 0.426] Rust|1.103× [0.931, 1.447] inconclusive|
|mtproc|8|691.1705|650.1180|—|—|—|—|—|—|1.063× [0.830, 1.295] inconclusive|
|mtproc|16|812.0650|780.2145|—|—|—|—|—|—|1.041× [0.815, 2.077] inconclusive|
|mtproc|32|978.4260|960.7765|—|—|—|—|—|—|1.018× [0.758, 1.538] inconclusive|
|http_fresh|64|111.1908|108.5461|85.0840|85.8007|85.6036|0.784× [0.597, 0.960] C|0.789× [0.599, 1.061] inconclusive|0.784× [0.597, 0.960] C|1.024× [0.734, 1.401] inconclusive|
|http_fresh|128|93.9808|89.1877|76.5582|75.5357|77.0260|0.847× [0.757, 0.906] C|0.864× [0.758, 0.945] Rust|0.847× [0.757, 0.906] C|1.054× [0.913, 1.139] inconclusive|
|http_fresh|256|93.4559|91.0105|78.8785|79.9128|77.0025|0.867× [0.794, 0.990] C|0.846× [0.786, 0.996] Rust|0.846× [0.786, 0.990] Rust|1.027× [0.926, 1.150] inconclusive|
|http_keepalive|64|72.7044|69.8475|56.1926|57.6197|55.6658|0.805× [0.708, 0.929] C|0.797× [0.724, 0.902] Rust|0.797× [0.708, 0.902] Rust|1.041× [0.937, 1.247] inconclusive|
|http_keepalive|128|71.1993|71.9731|54.1389|53.7951|53.1066|0.747× [0.632, 0.885] C|0.738× [0.631, 0.922] Rust|0.738× [0.631, 0.885] Rust|0.989× [0.821, 1.185] inconclusive|
|http_keepalive|256|70.0503|66.5022|53.1214|52.6731|51.8869|0.792× [0.730, 0.869] C|0.780× [0.727, 0.896] Rust|0.780× [0.727, 0.869] Rust|1.053× [0.943, 1.211] inconclusive|
|http_concurrent|64|85.2389|86.0449|73.8985|72.6191|71.7524|0.844× [0.703, 1.030] inconclusive|0.834× [0.691, 1.010] inconclusive|0.834× [0.691, 1.010] inconclusive|0.991× [0.818, 1.244] inconclusive|
|http_concurrent|128|77.2367|76.2754|66.3705|66.4766|65.9524|0.870× [0.762, 0.984] C|0.865× [0.767, 0.976] Rust|0.865× [0.762, 0.976] Rust|1.013× [0.880, 1.229] inconclusive|
|http_concurrent|256|73.8914|72.8273|63.5367|63.2290|64.3529|0.868× [0.800, 0.963] C|0.884× [0.817, 1.001] inconclusive|0.868× [0.800, 0.963] C|1.015× [0.939, 1.136] inconclusive|
|taskapi_sqlite|64|155.5128|157.8483|—|—|—|—|—|—|0.985× [0.557, 1.533] inconclusive|
|taskapi_sqlite|128|143.7607|132.7508|—|—|—|—|—|—|1.083× [0.829, 1.602] inconclusive|
|taskapi_sqlite|256|120.9734|123.3247|—|—|—|—|—|—|0.981× [0.848, 1.137] inconclusive|

## Best observed portable settings

Each compiler can choose its lowest median among O3 (portable), O2, full LTO and PGO. Times are in µs. For each workload, sign intervals cover all 16 medians jointly at ≥95% under independent sampling. Each tail uses 0.05/32. Minimize each endpoint across the eligible builds before dividing opposite endpoints. Ratios above one favor tep. Profiles ran in separate blocks, so drift across blocks remains possible. No adjustment across workloads.

|Workload|N|tep|GCC|Clang|Rust|Best rival / tep|
|---|---:|---:|---:|---:|---:|---:|
|vector_add|4096|6.593 pgo|6.973 lto|7.100 lto|7.061 lto|1.058× [1.021, 1.105]|
|dot_product|4096|5.911 portable|6.224 portable|6.330 portable|6.336 portable|1.053× [1.006, 1.087]|
|matrix_multiply|16|1.430 pgo|1.683 pgo|1.287 pgo|2.011 o2|0.900× [0.862, 0.941]|
|integer_reduction|32768|8.160 lto|12.689 pgo|12.039 lto|11.962 o2|1.466× [1.415, 1.506]|
|heapsort|1024|23.675 o2|26.129 pgo|19.728 pgo|19.679 pgo|0.831× [0.790, 0.860]|
|binary_search|4096|1.003 portable|1.035 pgo|0.922 o2|1.094 pgo|0.920× [0.883, 0.944]|
|matrix_transposed|16|1.489 pgo|1.342 portable|1.323 pgo|1.324 pgo|0.889× [0.860, 0.911]|
