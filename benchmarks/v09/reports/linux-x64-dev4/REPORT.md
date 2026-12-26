# Runtime and memory ledger · dev.4

[Interactive comparison](index.html) · [Regressions](REGRESSIONS.md) · [CSV](../../results/linux-x64-dev4/measurements.csv) · [Raw trials](../../results/linux-x64-dev4/raw.json.gz) · [Protocol](../../dev4/README.md)

Time and RSS use simultaneous within-row median bounds. Heap is peak live requested bytes and traffic is cumulative requested bytes across wrapped calls. The heap columns use three-run ranges. Joint wins require strictly lower time, RSS and live heap. A joint loss indicates at least one demonstrated disadvantage. Missing observations take precedence. Best uses the minimum endpoint across the three non-tep implementations for each metric.

## Both · 516 rows

|Metric|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev3|78|17|0|421|0|
|time|gcc|96|299|0|121|0|
|time|clang|62|283|0|171|0|
|time|rust|93|258|0|165|0|
|time|best|33|362|0|121|0|
|rss|dev3|2|0|0|514|0|
|rss|gcc|0|86|0|430|0|
|rss|clang|1|78|0|437|0|
|rss|rust|514|0|0|2|0|
|rss|best|0|114|0|402|0|
|heap|dev3|48|1|453|14|0|
|heap|gcc|18|192|288|0|18|
|heap|clang|18|192|288|0|18|
|heap|rust|42|178|296|0|0|
|heap|best|12|198|288|0|18|
|traffic|dev3|48|0|468|0|0|
|traffic|gcc|24|204|270|0|18|
|traffic|clang|24|204|270|0|18|
|traffic|rust|36|204|276|0|0|
|traffic|best|18|210|270|0|18|
|joint|dev3|2|18|0|496|0|
|joint|gcc|0|376|0|122|18|
|joint|clang|0|366|0|132|18|
|joint|rust|18|319|0|179|0|
|joint|best|0|418|0|80|18|

## Portable · 258 rows

|Metric|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev3|43|3|0|212|0|
|time|gcc|48|149|0|61|0|
|time|clang|34|139|0|85|0|
|time|rust|48|130|0|80|0|
|time|best|17|180|0|61|0|
|rss|dev3|1|0|0|257|0|
|rss|gcc|0|40|0|218|0|
|rss|clang|0|40|0|218|0|
|rss|rust|257|0|0|1|0|
|rss|best|0|55|0|203|0|
|heap|dev3|24|0|227|7|0|
|heap|gcc|9|96|144|0|9|
|heap|clang|9|96|144|0|9|
|heap|rust|21|89|148|0|0|
|heap|best|6|99|144|0|9|
|traffic|dev3|24|0|234|0|0|
|traffic|gcc|12|102|135|0|9|
|traffic|clang|12|102|135|0|9|
|traffic|rust|18|102|138|0|0|
|traffic|best|9|105|135|0|9|
|joint|dev3|1|3|0|254|0|
|joint|gcc|0|188|0|61|9|
|joint|clang|0|186|0|63|9|
|joint|rust|9|161|0|88|0|
|joint|best|0|210|0|39|9|

## Native · 258 rows

|Metric|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev3|35|14|0|209|0|
|time|gcc|48|150|0|60|0|
|time|clang|28|144|0|86|0|
|time|rust|45|128|0|85|0|
|time|best|16|182|0|60|0|
|rss|dev3|1|0|0|257|0|
|rss|gcc|0|46|0|212|0|
|rss|clang|1|38|0|219|0|
|rss|rust|257|0|0|1|0|
|rss|best|0|59|0|199|0|
|heap|dev3|24|1|226|7|0|
|heap|gcc|9|96|144|0|9|
|heap|clang|9|96|144|0|9|
|heap|rust|21|89|148|0|0|
|heap|best|6|99|144|0|9|
|traffic|dev3|24|0|234|0|0|
|traffic|gcc|12|102|135|0|9|
|traffic|clang|12|102|135|0|9|
|traffic|rust|18|102|138|0|0|
|traffic|best|9|105|135|0|9|
|joint|dev3|1|15|0|242|0|
|joint|gcc|0|188|0|61|9|
|joint|clang|0|180|0|69|9|
|joint|rust|9|158|0|91|0|
|joint|best|0|208|0|41|9|

## Per-row comparisons

Times in µs. Each decision group gives time, RSS, live heap and joint results in order.

|Profile|Kernel|N|dev.4|dev.3|GCC|Clang|Rust|vs dev.3|vs best|
|---|---|---:|---:|---:|---:|---:|---:|---|---|
|portable|integer_mix|8192|12.971|13.035|13.020|13.024|12.959|open / open / tie / open|open / open / tie / open|
|portable|integer_mix|16384|25.946|25.979|26.084|26.108|25.955|open / open / tie / open|open / open / tie / open|
|portable|integer_mix|32768|51.880|51.907|51.841|51.890|51.857|open / open / tie / open|open / open / tie / open|
|portable|float_recurrence|4096|9.754|9.782|9.685|9.812|9.810|open / open / tie / open|open / open / tie / open|
|portable|float_recurrence|8192|19.678|19.595|19.519|19.677|19.569|open / open / tie / open|open / open / tie / open|
|portable|float_recurrence|16384|39.450|39.447|39.105|39.420|39.436|open / open / tie / open|open / open / tie / open|
|portable|vector_add|4096|6.460|6.473|6.820|6.907|6.883|open / open / tie / open|win / open / tie / open|
|portable|vector_add|8192|13.275|13.262|13.841|14.144|14.074|open / open / tie / open|win / open / tie / open|
|portable|vector_add|16384|26.390|26.577|27.653|28.074|27.980|open / open / tie / open|win / open / tie / open|
|portable|dot_product|4096|5.797|5.794|6.093|6.213|6.199|open / open / tie / open|win / open / tie / open|
|portable|dot_product|8192|11.577|11.608|12.218|12.443|12.384|open / open / tie / open|win / loss / tie / loss|
|portable|dot_product|16384|23.144|23.305|24.391|24.894|24.750|open / open / tie / open|win / open / tie / open|
|portable|matrix_multiply|16|1.378|1.380|1.676|1.394|2.142|open / open / tie / open|open / open / tie / open|
|portable|matrix_multiply|32|9.565|9.506|11.963|9.664|19.041|open / open / tie / open|open / open / tie / open|
|portable|matrix_multiply|64|77.314|76.643|93.148|77.554|143.181|open / open / tie / open|open / open / tie / open|
|portable|integer_reduction|32768|8.339|8.313|12.595|12.158|12.053|open / open / tie / open|win / open / tie / open|
|portable|integer_reduction|65536|16.540|16.515|25.460|24.424|23.964|open / open / tie / open|win / open / tie / open|
|portable|integer_reduction|131072|32.941|32.875|52.191|48.775|48.697|open / open / tie / open|win / open / tie / open|
|portable|midpoint_integral|8192|10.531|10.550|8.728|10.392|10.425|open / open / tie / open|loss / open / tie / loss|
|portable|midpoint_integral|16384|20.727|20.612|17.454|20.582|20.542|open / open / tie / open|loss / open / tie / loss|
|portable|midpoint_integral|32768|40.810|41.006|34.900|40.423|40.907|open / open / tie / open|loss / open / tie / loss|
|portable|polynomial|8192|9.254|9.258|9.358|9.315|9.293|open / open / tie / open|open / open / tie / open|
|portable|polynomial|16384|18.536|18.546|18.807|18.720|18.569|open / open / tie / open|open / open / tie / open|
|portable|polynomial|32768|37.063|37.016|37.572|37.071|37.128|open / open / tie / open|open / open / tie / open|
|portable|mandelbrot|16|8.119|8.094|7.867|7.990|7.984|open / open / tie / open|loss / open / tie / loss|
|portable|mandelbrot|32|32.484|32.482|31.553|32.425|32.188|open / open / tie / open|loss / open / tie / loss|
|portable|mandelbrot|64|131.699|132.020|131.038|130.594|131.200|open / open / tie / open|open / open / tie / open|
|portable|harmonic_oscillator|4096|15.200|15.189|15.218|15.191|15.224|open / open / tie / open|open / open / tie / open|
|portable|harmonic_oscillator|8192|30.446|30.460|30.463|30.446|30.441|open / open / tie / open|open / open / tie / open|
|portable|harmonic_oscillator|16384|61.304|61.151|60.994|61.110|60.999|open / open / tie / open|open / open / tie / open|
|portable|simd_u32x4|4096|10.012|10.014|9.986|10.000|4.368|open / open / tie / open|loss / open / tie / loss|
|portable|simd_u32x4|8192|19.983|20.102|20.058|20.025|8.735|open / open / tie / open|loss / open / tie / loss|
|portable|simd_u32x4|16384|40.295|40.136|40.285|40.160|17.580|open / open / tie / open|loss / open / tie / loss|
|portable|heapsort|1024|30.949|31.294|30.904|20.049|20.422|open / open / tie / open|loss / open / tie / loss|
|portable|heapsort|2048|99.379|99.950|93.961|48.466|48.296|open / open / tie / open|loss / open / tie / loss|
|portable|heapsort|4096|234.913|234.287|220.739|110.472|105.990|open / open / tie / open|loss / open / tie / loss|
|portable|binary_search|4096|0.994|1.000|1.397|0.958|1.160|open / open / tie / open|loss / open / tie / loss|
|portable|binary_search|8192|1.929|1.924|2.644|1.866|2.058|open / open / tie / open|open / open / tie / open|
|portable|binary_search|16384|3.176|3.157|4.305|3.086|3.364|open / open / tie / open|loss / open / tie / loss|
|portable|linear_search|1024|14.244|14.361|14.017|14.044|14.064|open / open / tie / open|loss / open / tie / loss|
|portable|linear_search|2048|27.595|27.496|27.159|27.302|27.304|open / open / tie / open|open / open / tie / open|
|portable|linear_search|4096|56.295|56.278|55.963|55.948|56.019|open / open / tie / open|open / open / tie / open|
|portable|breadth_first|2048|8.262|8.347|11.885|7.909|8.018|open / open / tie / open|loss / open / tie / loss|
|portable|breadth_first|4096|20.370|20.278|24.240|17.515|16.314|open / open / tie / open|loss / open / tie / loss|
|portable|breadth_first|8192|56.149|56.487|51.734|54.796|42.710|open / open / tie / open|loss / open / tie / loss|
|portable|shortest_path_dag|4096|10.682|10.773|7.337|8.594|9.041|open / open / tie / open|loss / open / tie / loss|
|portable|shortest_path_dag|8192|21.475|21.385|14.670|17.221|19.108|open / open / tie / open|loss / open / tie / loss|
|portable|shortest_path_dag|16384|42.770|42.909|29.296|34.244|37.840|open / open / tie / open|loss / open / tie / loss|
|portable|tree_depth_first|4096|15.629|15.683|5.716|9.072|8.635|open / open / tie / open|loss / open / tie / loss|
|portable|tree_depth_first|8192|31.568|31.499|11.700|17.980|17.258|open / open / tie / open|loss / open / tie / loss|
|portable|tree_depth_first|16384|62.873|62.915|23.839|35.591|34.454|open / open / tie / open|loss / open / tie / loss|
|portable|substring_scan|8192|12.321|12.251|8.983|8.642|4.647|open / open / tie / open|loss / open / tie / loss|
|portable|substring_scan|16384|24.437|24.584|17.516|17.152|9.263|open / open / tie / open|loss / open / tie / loss|
|portable|substring_scan|32768|49.123|49.243|34.331|34.448|18.608|open / open / tie / open|loss / open / tie / loss|
|portable|levenshtein|64|5.137|5.127|6.257|3.358|3.483|open / open / tie / open|loss / open / tie / loss|
|portable|levenshtein|128|20.198|20.279|25.896|13.361|14.088|open / open / tie / open|loss / open / tie / loss|
|portable|levenshtein|256|79.360|79.819|105.309|54.269|59.849|open / open / tie / open|loss / open / tie / loss|
|portable|stable_filter|8192|9.595|9.560|7.979|7.828|8.184|open / open / tie / open|loss / open / tie / loss|
|portable|stable_filter|16384|18.851|18.904|15.734|15.504|16.174|open / open / tie / open|loss / open / tie / loss|
|portable|stable_filter|32768|37.865|37.951|31.738|30.923|32.073|open / open / tie / open|loss / open / tie / loss|
|portable|allocate_32b|1024|6.248|6.255|5.316|5.382|8.117|open / open / tie / open|loss / open / tie / loss|
|portable|allocate_32b|2048|12.484|12.483|10.595|10.577|15.988|open / open / tie / open|loss / open / tie / loss|
|portable|allocate_32b|4096|24.518|24.402|21.366|21.391|32.218|open / open / tie / open|loss / open / tie / loss|
|portable|allocate_256kib|512|9.502|9.584|7.773|7.850|9.243|open / open / tie / open|loss / open / tie / loss|
|portable|allocate_256kib|1024|19.557|19.554|15.769|15.575|18.629|open / open / tie / open|loss / open / tie / loss|
|portable|allocate_256kib|2048|38.865|38.894|31.705|31.756|37.478|open / open / tie / open|loss / open / tie / loss|
|portable|byte_reallocation|16384|15.501|15.504|8.882|8.982|11.031|open / open / tie / open|loss / open / tie / loss|
|portable|byte_reallocation|32768|30.858|30.804|17.606|17.738|21.996|open / open / tie / open|loss / open / tie / loss|
|portable|byte_reallocation|65536|61.353|61.344|35.050|35.517|48.347|open / open / tie / open|loss / open / tie / loss|
|portable|arena_slots|1024|17.169|17.003|2.520|2.618|2.772|open / open / tie / open|loss / open / loss / loss|
|portable|arena_slots|2048|34.067|34.049|5.029|5.219|5.525|open / open / tie / open|loss / open / loss / loss|
|portable|arena_slots|4096|67.837|67.781|10.028|10.671|12.773|open / open / tie / open|loss / open / loss / loss|
|portable|memory_copy|65536|11.160|11.147|11.349|11.358|11.365|open / open / tie / open|win / open / loss / loss|
|portable|memory_copy|131072|21.808|21.902|22.439|22.408|22.473|open / open / tie / open|win / open / loss / loss|
|portable|memory_copy|262144|132.824|133.363|132.905|131.986|132.686|open / open / tie / open|open / open / loss / loss|
|portable|memory_fill|65536|8.561|8.530|8.576|8.582|8.597|open / open / tie / open|open / open / loss / loss|
|portable|memory_fill|131072|17.035|17.007|17.023|17.031|16.989|open / open / tie / open|open / open / loss / loss|
|portable|memory_fill|262144|33.862|33.902|33.902|33.934|33.980|open / open / tie / open|open / open / loss / loss|
|portable|sequential_read|4096|47.647|47.741|16.442|43.612|43.706|open / open / tie / open|loss / open / tie / loss|
|portable|sequential_read|8192|94.194|94.452|32.838|86.637|86.692|open / open / tie / open|loss / open / tie / loss|
|portable|sequential_read|16384|187.770|187.906|65.423|172.608|172.460|open / open / tie / open|loss / open / tie / loss|
|portable|random_read|4096|57.516|58.126|29.395|29.294|34.188|open / open / tie / open|loss / open / tie / loss|
|portable|random_read|8192|115.328|116.631|62.473|59.697|84.813|open / open / tie / open|loss / open / tie / loss|
|portable|random_read|16384|224.054|223.062|138.093|130.120|165.664|open / open / tie / open|loss / open / tie / loss|
|portable|pointer_chase|2048|49.782|49.813|49.866|49.792|49.730|open / open / tie / open|open / open / tie / open|
|portable|pointer_chase|4096|98.977|98.896|99.141|99.251|98.846|open / open / tie / open|open / open / tie / open|
|portable|pointer_chase|8192|303.625|301.368|299.542|301.495|301.769|open / open / tie / open|open / open / tie / open|
|portable|stack_histogram|16384|8.812|8.807|6.827|5.643|5.768|open / open / tie / open|loss / open / tie / loss|
|portable|stack_histogram|32768|17.531|17.516|13.612|11.271|11.445|open / open / tie / open|loss / open / tie / loss|
|portable|stack_histogram|65536|34.989|34.948|27.137|22.720|22.801|open / open / tie / open|loss / open / tie / loss|
|portable|heap_churn|512|7.159|7.180|4.865|4.957|8.020|open / open / tie / open|loss / open / loss / loss|
|portable|heap_churn|1024|32.658|32.641|26.994|27.524|32.853|open / open / tie / open|loss / open / loss / loss|
|portable|heap_churn|2048|70.142|69.781|59.788|60.261|70.903|open / open / tie / open|loss / open / loss / loss|
|portable|linear_search_miss|1024|18.754|18.838|18.259|18.406|18.472|open / open / tie / open|loss / open / tie / loss|
|portable|linear_search_miss|2048|36.456|36.270|35.888|35.944|35.967|open / open / tie / open|loss / open / tie / loss|
|portable|linear_search_miss|4096|71.006|71.011|70.470|70.484|70.727|open / open / tie / open|open / open / tie / open|
|portable|matrix_transposed|16|1.564|1.575|1.308|1.317|1.340|open / open / tie / open|loss / open / tie / loss|
|portable|matrix_transposed|32|9.593|9.579|9.251|9.148|9.274|open / open / tie / open|loss / open / tie / loss|
|portable|matrix_transposed|64|78.061|77.893|77.194|77.543|78.116|open / open / tie / open|open / open / tie / open|
|portable|vec_growth|8192|9.758|9.844|7.768|8.390|7.708|open / open / tie / open|loss / open / tie / loss|
|portable|vec_growth|16384|19.127|19.683|15.438|16.476|15.071|open / open / tie / open|loss / open / tie / loss|
|portable|vec_growth|32768|38.439|39.183|30.655|32.701|29.878|open / open / tie / open|loss / loss / tie / loss|
|portable|vec_borrowed|8192|9.556|9.605|7.631|8.231|7.500|open / open / tie / open|loss / loss / tie / loss|
|portable|vec_borrowed|16384|19.261|19.426|15.432|16.472|14.994|open / open / tie / open|loss / loss / tie / loss|
|portable|vec_borrowed|32768|37.872|39.374|30.540|32.043|29.171|win / open / tie / open|loss / open / tie / loss|
|portable|vec_owned|8192|9.497|9.627|7.604|8.251|7.481|open / open / tie / open|loss / open / tie / loss|
|portable|vec_owned|16384|18.946|19.189|15.197|16.200|14.796|open / open / tie / open|loss / open / tie / loss|
|portable|vec_owned|32768|37.862|38.695|30.570|32.207|30.617|open / open / tie / open|loss / open / tie / loss|
|portable|hashmap_lookup|1024|11.682|11.943|5.088|5.448|19.000|open / open / tie / open|loss / open / loss / loss|
|portable|hashmap_lookup|2048|28.319|29.346|14.311|13.277|38.213|open / open / tie / open|loss / open / loss / loss|
|portable|hashmap_lookup|4096|73.917|72.612|51.823|42.384|77.342|open / open / tie / open|loss / loss / loss / loss|
|portable|hashmap_remove|1024|15.128|14.385|4.977|5.299|21.631|loss / open / tie / loss|loss / loss / loss / loss|
|portable|hashmap_remove|2048|39.433|38.259|12.134|13.192|43.271|open / open / tie / open|loss / open / loss / loss|
|portable|hashmap_remove|4096|102.332|98.829|35.821|43.339|86.725|open / open / tie / open|loss / loss / loss / loss|
|portable|hashset|1024|9.859|11.982|8.624|7.427|25.963|win / open / tie / open|loss / open / loss / loss|
|portable|hashset|2048|36.548|55.053|27.737|30.123|51.562|win / open / tie / open|loss / loss / loss / loss|
|portable|hashset|4096|111.772|130.396|98.493|100.110|103.533|win / open / tie / open|loss / loss / loss / loss|
|portable|treemap|512|34.581|51.292|60.537|61.698|18.062|win / open / tie / open|loss / loss / loss / loss|
|portable|treemap|1024|89.992|121.995|133.853|138.177|74.347|win / open / tie / open|loss / loss / loss / loss|
|portable|treemap|2048|201.757|272.522|288.868|297.334|164.482|win / open / tie / open|loss / open / loss / loss|
|portable|treeset|512|40.594|52.985|87.084|90.709|39.434|win / open / tie / open|open / loss / loss / loss|
|portable|treeset|1024|100.368|126.149|194.591|207.079|96.478|win / open / tie / open|open / open / loss / loss|
|portable|treeset|2048|226.184|278.236|456.110|508.495|211.438|win / open / tie / open|loss / open / loss / loss|
|portable|deque|2048|10.103|10.489|2.533|2.435|4.925|win / open / tie / open|loss / open / loss / loss|
|portable|deque|4096|21.122|22.030|4.989|4.855|9.781|open / open / tie / open|loss / loss / loss / loss|
|portable|deque|8192|44.132|45.907|10.224|9.615|19.500|open / open / tie / open|loss / loss / loss / loss|
|portable|binary_heap|1024|19.362|47.296|31.108|24.517|22.224|win / open / tie / open|win / open / tie / open|
|portable|binary_heap|2048|50.428|122.019|101.407|48.469|52.418|win / open / tie / open|open / open / tie / open|
|portable|binary_heap|4096|119.181|274.451|234.280|93.177|116.703|win / open / tie / open|loss / open / tie / loss|
|portable|sort_dedup|1024|17.655|26.497|33.005|34.654|9.007|win / open / tie / open|loss / open / tie / loss|
|portable|sort_dedup|2048|79.629|89.025|81.239|85.069|18.034|win / open / tie / open|loss / open / tie / loss|
|portable|sort_dedup|4096|195.904|195.374|180.893|190.202|38.371|open / open / tie / open|loss / open / tie / loss|
|portable|direct_call|32768|52.453|52.520|34.885|52.392|52.566|open / open / tie / open|loss / open / tie / loss|
|portable|direct_call|65536|104.806|105.496|69.778|104.976|104.809|open / open / tie / open|loss / open / tie / loss|
|portable|direct_call|131072|208.781|209.714|139.371|209.774|210.049|open / open / tie / open|loss / loss / tie / loss|
|portable|indirect_call|32768|52.448|52.597|34.885|52.546|52.525|open / open / tie / open|loss / open / tie / loss|
|portable|indirect_call|65536|104.922|105.069|69.822|104.955|105.139|open / open / tie / open|loss / open / tie / loss|
|portable|indirect_call|131072|210.407|210.035|139.786|210.292|210.530|open / open / tie / open|loss / open / tie / loss|
|portable|generic_trait|32768|35.015|34.994|43.698|34.944|35.019|open / open / tie / open|open / loss / tie / loss|
|portable|generic_trait|65536|70.073|69.924|87.189|69.986|70.045|open / open / tie / open|open / loss / tie / loss|
|portable|generic_trait|131072|139.918|139.796|174.375|140.000|140.408|open / open / tie / open|open / open / tie / open|
|portable|dynamic_trait|32768|43.589|43.596|43.583|43.642|43.624|open / open / tie / open|open / open / tie / open|
|portable|dynamic_trait|65536|87.225|87.194|87.178|87.200|87.574|open / open / tie / open|open / loss / tie / loss|
|portable|dynamic_trait|131072|174.466|174.368|175.088|174.363|174.989|open / open / tie / open|open / open / tie / open|
|portable|closure|32768|35.005|34.930|43.583|34.995|35.029|open / open / tie / open|open / loss / tie / loss|
|portable|closure|65536|70.055|70.002|87.436|69.999|70.094|open / open / tie / open|open / loss / tie / loss|
|portable|closure|131072|140.125|139.695|175.215|140.768|140.833|open / open / tie / open|open / open / tie / open|
|portable|iterator_fused|8192|8.801|8.790|8.413|7.680|8.058|open / open / tie / open|loss / open / tie / loss|
|portable|iterator_fused|16384|17.540|17.576|16.980|15.359|15.979|open / open / tie / open|loss / open / tie / loss|
|portable|iterator_fused|32768|35.049|35.130|34.285|30.838|32.086|open / open / tie / open|loss / loss / tie / loss|
|portable|iterator_stored|8192|13.749|13.744|8.463|7.680|11.516|open / open / tie / open|loss / open / tie / loss|
|portable|iterator_stored|16384|27.458|27.421|17.028|15.449|23.157|open / open / tie / open|loss / open / tie / loss|
|portable|iterator_stored|32768|54.912|54.936|34.122|30.690|46.047|open / open / tie / open|loss / open / tie / loss|
|portable|enum_match|8192|16.712|16.684|12.332|14.421|14.706|open / open / tie / open|loss / loss / tie / loss|
|portable|enum_match|16384|33.159|33.143|24.626|28.772|29.369|open / open / tie / open|loss / open / tie / loss|
|portable|enum_match|32768|66.648|66.248|49.258|57.583|58.974|open / open / tie / open|loss / open / tie / loss|
|portable|option_result|8192|11.260|10.991|8.951|16.806|16.813|open / open / tie / open|loss / open / tie / loss|
|portable|option_result|16384|22.393|21.935|17.922|33.416|33.387|open / open / tie / open|loss / loss / tie / loss|
|portable|option_result|32768|43.905|44.107|35.830|66.603|66.658|open / open / tie / open|loss / open / tie / loss|
|portable|box_drop|1024|18.245|18.682|13.258|13.260|18.005|open / open / tie / open|loss / open / tie / loss|
|portable|box_drop|2048|36.786|38.425|26.749|26.704|36.337|win / open / tie / open|loss / open / tie / loss|
|portable|box_drop|4096|77.244|79.236|56.567|57.446|76.627|open / open / tie / open|loss / open / tie / loss|
|portable|string_build|1024|4.741|4.753|2.329|2.398|4.283|open / open / tie / open|loss / open / win / loss|
|portable|string_build|2048|9.339|9.406|4.485|4.681|8.153|open / open / tie / open|loss / open / win / loss|
|portable|string_build|4096|18.312|18.471|8.804|9.270|16.140|open / open / tie / open|loss / open / win / loss|
|portable|string_find|1024|3.581|3.568|0.861|0.959|4.081|open / open / tie / open|loss / open / win / loss|
|portable|string_find|2048|6.938|6.866|1.543|1.780|7.889|open / open / tie / open|loss / open / win / loss|
|portable|string_find|4096|13.622|13.469|2.893|3.385|15.245|open / open / tie / open|loss / loss / win / loss|
|portable|string_split|1024|6.512|6.493|6.428|6.552|11.206|open / open / tie / open|open / loss / loss / loss|
|portable|string_split|2048|12.489|12.485|12.607|12.890|22.064|open / open / tie / open|open / loss / loss / loss|
|portable|string_split|4096|24.694|24.673|25.398|25.482|43.817|open / open / tie / open|win / loss / loss / loss|
|portable|string_replace|1024|11.787|11.332|8.451|8.432|12.908|loss / open / win / loss|loss / open / loss / loss|
|portable|string_replace|2048|23.091|22.203|16.564|16.553|25.641|loss / open / win / loss|loss / loss / loss / loss|
|portable|string_replace|4096|45.800|53.356|32.995|33.386|50.907|win / win / win / win|loss / loss / loss / loss|
|portable|utf8_validate|1024|10.250|10.203|4.458|5.904|8.377|open / open / tie / open|loss / open / tie / loss|
|portable|utf8_validate|2048|20.460|20.266|8.838|11.780|16.786|open / open / tie / open|loss / open / tie / loss|
|portable|utf8_validate|4096|40.651|40.902|17.578|23.585|33.914|open / open / tie / open|loss / open / tie / loss|
|portable|format_interpolate|256|10.775|11.841|13.507|13.216|12.402|win / open / tie / open|win / loss / loss / loss|
|portable|format_interpolate|512|20.763|23.660|26.588|26.025|24.318|win / open / tie / open|win / open / loss / loss|
|portable|format_interpolate|1024|41.827|45.738|52.993|51.873|48.712|win / open / tie / open|win / loss / loss / loss|
|portable|integer_parse|2048|10.882|10.990|22.860|23.765|8.710|open / open / tie / open|loss / loss / tie / loss|
|portable|integer_parse|4096|21.740|21.935|45.645|47.054|17.433|open / open / tie / open|loss / open / tie / loss|
|portable|integer_parse|8192|43.842|43.785|91.173|94.191|35.021|open / open / tie / open|loss / open / tie / loss|
|portable|float_parse|256|2.860|15.845|10.676|10.866|2.933|win / open / tie / open|win / loss / tie / loss|
|portable|float_parse|512|5.745|31.884|21.634|21.941|5.884|win / open / tie / open|open / loss / tie / loss|
|portable|float_parse|1024|11.563|63.510|43.195|43.701|11.657|win / open / tie / open|open / loss / tie / loss|
|portable|json_roundtrip|128|10.563|23.376|7.622|7.962|4.130|win / open / win / open|loss / loss / loss / loss|
|portable|json_roundtrip|256|20.085|46.076|15.267|15.649|7.850|win / open / win / open|loss / loss / loss / loss|
|portable|json_roundtrip|512|39.180|89.089|29.796|30.667|15.300|win / open / win / open|loss / loss / loss / loss|
|portable|csv_roundtrip|128|21.604|38.316|11.936|12.709|21.033|win / open / win / open|loss / open / loss / loss|
|portable|csv_roundtrip|256|44.476|80.067|23.314|24.774|41.207|win / open / win / open|loss / open / loss / loss|
|portable|csv_roundtrip|512|85.858|153.067|46.086|49.323|80.112|win / open / win / open|loss / loss / loss / loss|
|portable|thread_spawn_join|2|23.745|25.104|22.581|22.915|24.970|open / open / tie / open|loss / open / loss / loss|
|portable|thread_spawn_join|4|54.336|50.150|47.412|51.509|53.521|open / open / tie / open|open / open / loss / loss|
|portable|thread_spawn_join|8|96.425|95.104|89.498|89.979|97.472|open / open / tie / open|loss / open / loss / loss|
|portable|mutex|2048|66.415|67.203|13.029|13.039|44.883|open / open / tie / open|loss / open / loss / loss|
|portable|mutex|4096|111.975|113.478|22.974|23.684|83.690|open / open / tie / open|loss / open / loss / loss|
|portable|mutex|8192|278.224|278.017|54.877|56.297|185.918|open / open / tie / open|loss / open / loss / loss|
|portable|rwlock|1024|161.348|151.275|121.436|120.221|53.419|open / open / tie / open|loss / open / loss / loss|
|portable|rwlock|2048|199.082|201.680|146.051|148.288|63.602|open / open / tie / open|loss / open / loss / loss|
|portable|rwlock|4096|594.367|605.042|442.126|445.464|173.723|open / open / tie / open|loss / open / loss / loss|
|portable|atomic_two_threads|4096|187.744|183.459|143.070|143.014|101.337|open / open / tie / open|loss / open / loss / loss|
|portable|atomic_two_threads|8192|388.462|407.024|236.149|244.080|198.370|open / open / tie / open|loss / open / loss / loss|
|portable|atomic_two_threads|16384|765.356|822.067|528.640|551.322|350.587|open / open / tie / open|loss / open / loss / loss|
|portable|bounded_channel|512|156.598|151.074|116.327|111.078|47.185|open / open / tie / open|loss / open / loss / loss|
|portable|bounded_channel|1024|258.683|249.215|206.590|200.637|55.799|open / open / tie / open|loss / open / loss / loss|
|portable|bounded_channel|2048|483.979|463.856|387.459|390.576|98.061|open / open / tie / open|loss / open / loss / loss|
|portable|thread_pool|64|66.898|89.826|17.490|17.701|17.581|win / open / win / open|loss / open / loss / loss|
|portable|thread_pool|128|125.179|159.954|17.233|17.576|17.486|win / open / win / open|loss / open / loss / loss|
|portable|thread_pool|256|225.637|293.199|16.284|16.971|18.716|win / open / win / open|loss / open / loss / loss|
|portable|parallel_sum_1|65536|120.342|119.734|79.284|78.148|79.890|open / open / tie / open|loss / open / loss / loss|
|portable|parallel_sum_1|131072|310.030|306.403|194.164|207.868|164.272|open / open / tie / open|open / open / loss / loss|
|portable|parallel_sum_1|262144|478.589|485.716|323.261|304.750|327.186|open / open / tie / open|loss / open / loss / loss|
|portable|parallel_sum_2|65536|98.535|96.568|69.590|69.518|71.373|open / open / open / open|loss / open / loss / loss|
|portable|parallel_sum_2|131072|180.321|167.820|127.837|131.131|128.434|open / open / open / open|loss / open / loss / loss|
|portable|parallel_sum_2|262144|287.185|289.712|234.378|221.021|217.969|open / open / tie / open|loss / open / loss / loss|
|portable|parallel_sum_4|65536|110.740|115.580|73.117|73.952|73.596|open / open / open / open|loss / open / loss / loss|
|portable|parallel_sum_4|131072|168.707|167.384|116.922|115.617|118.411|open / open / open / open|loss / open / loss / loss|
|portable|parallel_sum_4|262144|275.073|276.862|208.920|201.863|205.318|open / open / open / open|loss / open / loss / loss|
|portable|parallel_sort_2|2048|86.088|85.921|42.711|43.710|31.914|open / open / tie / open|loss / loss / loss / loss|
|portable|parallel_sort_2|4096|148.150|148.172|72.090|73.445|46.969|open / open / open / open|loss / open / loss / loss|
|portable|parallel_sort_2|8192|277.524|278.297|134.744|137.977|81.860|open / open / open / open|loss / open / loss / loss|
|portable|async_spawn_yield|128|45.547|95.418|0.782|0.763|15.984|win / open / win / open|loss / open / loss / loss|
|portable|async_spawn_yield|256|126.419|260.253|2.262|2.410|56.546|win / open / win / open|loss / open / loss / loss|
|portable|async_spawn_yield|512|188.043|396.343|3.003|3.180|79.479|win / open / win / open|loss / loss / loss / loss|
|portable|cancel_child|512|84.880|121.344|15.079|13.273|16.023|win / open / win / open|loss / open / loss / loss|
|portable|cancel_child|1024|150.508|211.082|13.997|14.622|19.912|win / open / win / open|loss / loss / loss / loss|
|portable|cancel_child|2048|328.346|450.604|21.077|20.869|32.248|open / open / win / open|loss / loss / loss / loss|
|portable|buffered_lines|512|119.819|119.804|63.336|61.176|75.230|open / open / tie / open|loss / open / n/a / n/a|
|portable|buffered_lines|1024|212.537|207.305|87.103|89.045|112.052|open / open / tie / open|loss / open / n/a / n/a|
|portable|buffered_lines|2048|352.266|344.503|134.509|121.139|173.473|open / open / tie / open|loss / open / n/a / n/a|
|portable|file_roundtrip|32768|67.392|69.078|54.602|56.831|50.709|open / open / tie / open|loss / open / n/a / n/a|
|portable|file_roundtrip|65536|95.492|91.919|68.264|79.562|59.171|open / open / tie / open|open / loss / n/a / n/a|
|portable|file_roundtrip|131072|239.993|238.429|168.013|190.109|125.150|open / open / tie / open|loss / loss / n/a / n/a|
|portable|directory_roundtrip|4|136.862|131.968|130.509|128.547|131.666|open / open / tie / open|open / open / n/a / n/a|
|portable|directory_roundtrip|8|147.273|149.832|143.644|146.843|158.569|open / open / tie / open|open / open / n/a / n/a|
|portable|directory_roundtrip|16|330.748|309.981|327.379|311.399|298.285|open / open / tie / open|open / loss / n/a / n/a|
|portable|tcp_echo|8|75.866|69.832|70.876|71.004|72.190|open / open / tie / open|open / loss / loss / loss|
|portable|tcp_echo|16|76.058|81.570|74.398|76.562|78.320|open / open / tie / open|open / loss / loss / loss|
|portable|tcp_echo|32|146.472|147.361|149.192|139.678|144.044|open / open / tie / open|open / loss / loss / loss|
|portable|udp_echo|16|80.911|76.629|59.697|63.703|60.542|open / open / tie / open|open / loss / loss / loss|
|portable|udp_echo|32|148.113|149.670|117.554|115.585|114.353|open / open / tie / open|loss / loss / loss / loss|
|portable|udp_echo|64|284.913|247.201|193.022|218.851|195.445|open / open / tie / open|open / loss / loss / loss|
|portable|sqlite_insert_sum|64|106.329|111.177|114.878|117.045|109.728|open / open / tie / open|open / loss / tie / loss|
|portable|sqlite_insert_sum|128|210.673|208.655|200.929|199.612|202.857|open / open / tie / open|open / loss / tie / loss|
|portable|sqlite_insert_sum|256|208.911|223.046|206.632|209.888|220.542|open / open / tie / open|open / open / tie / open|
|portable|process_status|1|794.512|832.481|804.765|775.981|819.533|open / open / tie / open|open / open / loss / loss|
|portable|process_status|2|1378.963|1240.828|1365.952|1298.322|1180.939|open / open / tie / open|open / loss / loss / loss|
|portable|process_status|4|2242.923|2639.637|2255.072|2306.254|2413.314|open / open / tie / open|open / open / loss / loss|
|portable|http_parse|32|21.007|33.472|4.828|5.480|8.026|open / open / win / open|loss / open / loss / loss|
|portable|http_parse|64|52.901|84.755|12.369|13.648|19.567|win / open / win / open|loss / open / loss / loss|
|portable|http_parse|128|127.225|197.327|30.802|33.244|50.927|win / open / win / open|loss / open / loss / loss|
|portable|future_poll|512|13.556|195.029|1.094|1.676|30.246|win / open / win / open|loss / open / loss / loss|
|portable|future_poll|1024|17.901|295.275|1.719|2.640|48.387|win / open / win / open|loss / open / loss / loss|
|portable|future_poll|2048|31.056|621.628|2.976|5.207|104.025|win / open / win / open|loss / open / loss / loss|
|portable|mutex_two_threads|1024|138.838|150.373|107.194|114.477|80.230|open / open / tie / open|loss / open / loss / loss|
|portable|mutex_two_threads|2048|309.572|319.085|209.862|177.374|149.354|open / open / tie / open|loss / open / loss / loss|
|portable|mutex_two_threads|4096|654.293|676.125|380.912|411.222|257.378|open / open / tie / open|loss / open / loss / loss|
|native|integer_mix|8192|13.147|13.060|13.095|13.081|13.087|open / open / tie / open|open / open / tie / open|
|native|integer_mix|16384|26.154|26.188|26.150|26.171|26.188|open / open / tie / open|open / open / tie / open|
|native|integer_mix|32768|52.404|52.283|52.339|52.619|52.289|open / open / tie / open|open / open / tie / open|
|native|float_recurrence|4096|9.770|9.784|9.786|9.776|9.772|open / open / tie / open|open / open / tie / open|
|native|float_recurrence|8192|19.702|19.688|19.584|19.614|19.596|open / open / tie / open|open / open / tie / open|
|native|float_recurrence|16384|39.412|39.279|39.275|39.325|39.269|open / open / tie / open|open / open / tie / open|
|native|vector_add|4096|4.123|4.097|6.710|4.656|4.666|open / open / tie / open|win / open / tie / open|
|native|vector_add|8192|8.893|8.913|13.564|9.702|9.678|open / open / tie / open|win / open / tie / open|
|native|vector_add|16384|17.573|17.580|26.703|19.110|19.198|open / open / tie / open|win / open / tie / open|
|native|dot_product|4096|3.553|3.563|6.072|4.023|4.023|open / open / tie / open|win / open / tie / open|
|native|dot_product|8192|7.254|7.252|11.811|8.026|8.066|open / open / tie / open|win / open / tie / open|
|native|dot_product|16384|14.434|14.450|24.070|16.017|15.964|open / open / tie / open|win / open / tie / open|
|native|matrix_multiply|16|1.477|1.474|1.985|1.493|2.188|open / open / tie / open|open / open / tie / open|
|native|matrix_multiply|32|9.704|9.742|14.481|9.799|18.161|open / open / tie / open|open / open / tie / open|
|native|matrix_multiply|64|82.805|81.362|113.646|81.463|142.662|open / open / tie / open|open / open / tie / open|
|native|integer_reduction|32768|3.326|3.360|15.790|4.672|4.684|open / open / tie / open|win / open / tie / open|
|native|integer_reduction|65536|6.855|6.814|31.705|9.286|9.387|open / open / tie / open|win / open / tie / open|
|native|integer_reduction|131072|13.471|13.458|63.340|18.607|18.807|open / open / tie / open|win / open / tie / open|
|native|midpoint_integral|8192|9.860|9.882|8.738|9.923|9.918|open / open / tie / open|loss / open / tie / loss|
|native|midpoint_integral|16384|19.858|19.934|17.451|20.059|19.938|open / open / tie / open|loss / open / tie / loss|
|native|midpoint_integral|32768|39.667|39.473|34.918|39.708|39.565|open / open / tie / open|loss / open / tie / loss|
|native|polynomial|8192|9.088|9.102|9.159|9.096|9.095|open / open / tie / open|open / open / tie / open|
|native|polynomial|16384|18.230|18.144|18.193|18.171|18.191|open / open / tie / open|open / open / tie / open|
|native|polynomial|32768|36.400|36.318|36.406|36.375|36.400|open / open / tie / open|open / open / tie / open|
|native|mandelbrot|16|7.929|7.913|7.816|7.962|7.970|open / open / tie / open|loss / open / tie / loss|
|native|mandelbrot|32|31.931|31.919|32.391|31.993|33.141|open / open / tie / open|open / open / tie / open|
|native|mandelbrot|64|129.260|128.687|127.887|128.293|127.768|open / open / tie / open|open / open / tie / open|
|native|harmonic_oscillator|4096|15.198|15.217|15.287|15.235|15.193|open / open / tie / open|open / open / tie / open|
|native|harmonic_oscillator|8192|30.499|30.503|30.424|30.469|30.443|open / open / tie / open|open / loss / tie / loss|
|native|harmonic_oscillator|16384|61.048|61.051|60.997|60.990|60.807|open / open / tie / open|open / open / tie / open|
|native|simd_u32x4|4096|12.450|12.472|12.395|12.480|12.454|open / open / tie / open|open / open / tie / open|
|native|simd_u32x4|8192|24.985|25.137|24.798|25.010|24.984|open / open / tie / open|open / open / tie / open|
|native|simd_u32x4|16384|50.015|49.988|49.583|49.968|50.004|open / open / tie / open|open / open / tie / open|
|native|heapsort|1024|30.268|30.821|31.800|19.533|19.388|open / open / tie / open|loss / open / tie / loss|
|native|heapsort|2048|96.961|97.164|94.636|45.523|46.329|open / open / tie / open|loss / open / tie / loss|
|native|heapsort|4096|229.513|228.510|228.650|106.498|106.680|open / open / tie / open|loss / open / tie / loss|
|native|binary_search|4096|1.189|1.186|1.245|1.069|1.210|open / open / tie / open|loss / open / tie / loss|
|native|binary_search|8192|2.351|2.347|2.416|2.207|2.360|open / open / tie / open|loss / open / tie / loss|
|native|binary_search|16384|3.964|3.964|4.076|3.804|3.988|open / open / tie / open|loss / open / tie / loss|
|native|linear_search|1024|14.113|14.111|6.412|14.075|14.073|open / open / tie / open|loss / open / tie / loss|
|native|linear_search|2048|27.266|27.267|11.778|27.245|27.182|open / open / tie / open|loss / open / tie / loss|
|native|linear_search|4096|56.200|56.253|23.046|56.037|56.252|open / open / tie / open|loss / open / tie / loss|
|native|breadth_first|2048|8.270|8.328|11.924|7.381|7.407|open / open / tie / open|loss / open / tie / loss|
|native|breadth_first|4096|18.751|18.422|24.498|17.018|15.369|open / open / tie / open|loss / open / tie / loss|
|native|breadth_first|8192|53.571|52.890|53.228|54.648|42.877|open / open / tie / open|loss / open / tie / loss|
|native|shortest_path_dag|4096|10.635|10.578|7.400|8.065|9.135|open / open / tie / open|loss / open / tie / loss|
|native|shortest_path_dag|8192|21.201|21.204|14.711|16.091|19.023|open / open / tie / open|loss / open / tie / loss|
|native|shortest_path_dag|16384|42.719|42.547|29.401|32.232|37.868|open / open / tie / open|loss / open / tie / loss|
|native|tree_depth_first|4096|13.841|13.855|5.523|9.488|7.885|open / open / tie / open|loss / open / tie / loss|
|native|tree_depth_first|8192|28.091|28.125|11.310|19.329|16.194|open / open / tie / open|loss / open / tie / loss|
|native|tree_depth_first|16384|56.778|56.612|22.941|38.669|32.772|open / open / tie / open|loss / open / tie / loss|
|native|substring_scan|8192|11.875|11.881|5.622|5.556|3.443|open / open / tie / open|loss / open / tie / loss|
|native|substring_scan|16384|23.838|23.580|10.997|10.919|6.898|open / open / tie / open|loss / open / tie / loss|
|native|substring_scan|32768|47.269|47.138|21.915|21.990|13.634|open / open / tie / open|loss / open / tie / loss|
|native|levenshtein|64|5.130|5.186|6.177|2.756|3.458|open / open / tie / open|loss / open / tie / loss|
|native|levenshtein|128|20.182|20.271|25.884|11.265|13.633|open / open / tie / open|loss / open / tie / loss|
|native|levenshtein|256|79.188|78.980|104.976|72.376|58.984|open / open / tie / open|loss / open / tie / loss|
|native|stable_filter|8192|8.864|8.901|8.769|5.385|5.386|open / open / tie / open|loss / open / tie / loss|
|native|stable_filter|16384|18.402|18.469|17.444|11.414|11.364|open / open / tie / open|loss / open / tie / loss|
|native|stable_filter|32768|36.757|36.804|34.702|22.701|22.685|open / open / tie / open|loss / open / tie / loss|
|native|allocate_32b|1024|6.272|6.276|5.290|5.295|7.516|open / open / tie / open|loss / open / tie / loss|
|native|allocate_32b|2048|12.495|12.482|10.557|10.590|14.992|open / open / tie / open|loss / open / tie / loss|
|native|allocate_32b|4096|24.768|24.855|21.137|21.141|29.874|open / open / tie / open|loss / open / tie / loss|
|native|allocate_256kib|512|9.644|9.453|8.089|8.011|9.088|open / open / tie / open|loss / open / tie / loss|
|native|allocate_256kib|1024|18.992|19.077|16.252|16.473|18.343|open / open / tie / open|loss / open / tie / loss|
|native|allocate_256kib|2048|37.886|38.392|32.571|33.134|36.996|open / open / tie / open|loss / open / tie / loss|
|native|byte_reallocation|16384|15.452|15.522|9.586|7.788|9.966|open / open / tie / open|loss / open / tie / loss|
|native|byte_reallocation|32768|30.816|30.804|18.989|15.427|19.864|open / open / tie / open|loss / open / tie / loss|
|native|byte_reallocation|65536|60.874|61.391|37.942|30.731|43.940|open / open / tie / open|loss / open / tie / loss|
|native|arena_slots|1024|16.015|16.013|3.215|1.523|1.682|open / open / tie / open|loss / open / loss / loss|
|native|arena_slots|2048|32.046|31.763|6.426|3.032|3.319|open / open / tie / open|loss / open / loss / loss|
|native|arena_slots|4096|63.506|63.773|12.906|6.360|8.357|open / open / tie / open|loss / open / loss / loss|
|native|memory_copy|65536|11.119|11.127|11.327|11.316|11.315|open / open / tie / open|open / open / loss / loss|
|native|memory_copy|131072|21.966|21.901|22.400|22.442|22.456|open / open / tie / open|open / open / loss / loss|
|native|memory_copy|262144|132.212|131.820|133.677|132.897|132.861|open / open / tie / open|open / open / loss / loss|
|native|memory_fill|65536|8.551|8.563|8.586|8.569|8.585|open / open / tie / open|open / loss / loss / loss|
|native|memory_fill|131072|16.992|16.975|16.967|17.038|17.024|open / open / tie / open|open / open / loss / loss|
|native|memory_fill|262144|33.870|33.867|33.944|33.946|33.973|open / open / tie / open|open / open / loss / loss|
|native|sequential_read|4096|47.769|47.553|16.271|26.976|27.048|open / open / tie / open|loss / open / tie / loss|
|native|sequential_read|8192|95.775|95.413|33.121|54.862|55.018|open / open / tie / open|loss / open / tie / loss|
|native|sequential_read|16384|189.254|195.508|66.066|108.879|108.889|open / open / tie / open|loss / open / tie / loss|
|native|random_read|4096|57.492|58.745|29.400|37.901|34.534|open / open / tie / open|loss / open / tie / loss|
|native|random_read|8192|116.684|118.291|62.920|75.850|85.100|open / open / tie / open|loss / open / tie / loss|
|native|random_read|16384|223.911|222.298|138.119|155.125|165.930|open / open / tie / open|loss / open / tie / loss|
|native|pointer_chase|2048|49.506|49.492|49.476|49.517|49.495|open / open / tie / open|open / open / tie / open|
|native|pointer_chase|4096|98.953|98.977|98.922|99.731|99.629|open / open / tie / open|open / open / tie / open|
|native|pointer_chase|8192|302.810|305.294|303.012|302.415|302.731|open / open / tie / open|open / open / tie / open|
|native|stack_histogram|16384|8.801|8.868|6.871|5.081|5.036|open / open / tie / open|loss / open / tie / loss|
|native|stack_histogram|32768|17.514|17.528|13.706|10.093|10.036|open / open / tie / open|loss / open / tie / loss|
|native|stack_histogram|65536|34.969|34.986|27.231|20.079|20.124|open / open / tie / open|loss / open / tie / loss|
|native|heap_churn|512|7.170|7.134|5.073|5.118|7.917|open / open / tie / open|loss / open / loss / loss|
|native|heap_churn|1024|32.672|32.731|27.446|28.024|32.661|open / open / tie / open|loss / open / loss / loss|
|native|heap_churn|2048|70.689|70.545|60.414|61.271|70.506|open / open / tie / open|loss / open / loss / loss|
|native|linear_search_miss|1024|18.495|18.433|8.248|18.437|18.337|open / open / tie / open|loss / open / tie / loss|
|native|linear_search_miss|2048|36.082|36.142|15.049|36.145|36.098|open / open / tie / open|loss / open / tie / loss|
|native|linear_search_miss|4096|71.200|71.207|28.885|71.099|71.048|open / open / tie / open|loss / open / tie / loss|
|native|matrix_transposed|16|1.553|1.553|1.449|1.267|1.261|open / open / tie / open|loss / open / tie / loss|
|native|matrix_transposed|32|9.517|9.539|10.326|9.339|9.377|open / open / tie / open|open / open / tie / open|
|native|matrix_transposed|64|85.426|84.903|79.690|83.617|83.749|open / open / tie / open|loss / open / tie / loss|
|native|vec_growth|8192|9.548|9.524|7.736|7.734|7.719|open / open / tie / open|loss / open / tie / loss|
|native|vec_growth|16384|18.917|18.854|15.199|15.195|15.285|open / open / tie / open|loss / loss / tie / loss|
|native|vec_growth|32768|38.144|37.977|30.309|30.209|30.009|open / open / tie / open|loss / loss / tie / loss|
|native|vec_borrowed|8192|9.327|9.324|7.587|7.604|7.623|open / open / tie / open|loss / open / tie / loss|
|native|vec_borrowed|16384|18.726|18.732|15.297|15.152|15.132|open / open / tie / open|loss / open / tie / loss|
|native|vec_borrowed|32768|37.556|37.814|29.849|29.883|30.027|open / open / tie / open|loss / open / tie / loss|
|native|vec_owned|8192|9.289|9.252|7.587|7.622|7.587|open / open / tie / open|loss / open / tie / loss|
|native|vec_owned|16384|18.836|18.672|15.079|15.143|15.155|open / open / tie / open|loss / open / tie / loss|
|native|vec_owned|32768|37.392|37.593|30.016|29.759|30.132|open / open / tie / open|loss / loss / tie / loss|
|native|hashmap_lookup|1024|12.088|11.671|5.146|5.276|18.870|loss / open / tie / loss|loss / open / loss / loss|
|native|hashmap_lookup|2048|32.687|28.290|12.440|13.888|38.209|loss / open / tie / loss|loss / loss / loss / loss|
|native|hashmap_lookup|4096|80.610|72.668|37.134|52.190|77.372|loss / open / tie / loss|loss / loss / loss / loss|
|native|hashmap_remove|1024|16.201|14.628|5.086|5.327|21.472|loss / open / tie / loss|loss / open / loss / loss|
|native|hashmap_remove|2048|47.326|36.995|14.603|12.510|43.048|loss / open / tie / loss|loss / loss / loss / loss|
|native|hashmap_remove|4096|115.865|100.711|52.575|34.369|86.533|loss / open / tie / loss|loss / loss / loss / loss|
|native|hashset|1024|10.426|9.687|8.110|7.368|25.543|loss / open / tie / loss|loss / loss / loss / loss|
|native|hashset|2048|45.859|27.173|37.305|22.574|51.268|loss / open / tie / loss|loss / loss / loss / loss|
|native|hashset|4096|123.624|104.345|103.909|94.178|103.211|loss / open / tie / loss|loss / open / loss / loss|
|native|treemap|512|39.781|47.469|60.715|61.504|23.824|win / open / tie / open|loss / open / loss / loss|
|native|treemap|1024|96.990|116.358|135.805|138.346|71.974|win / open / tie / open|loss / open / loss / loss|
|native|treemap|2048|211.756|261.197|289.262|297.199|159.409|win / open / tie / open|loss / open / loss / loss|
|native|treeset|512|38.661|49.173|87.074|90.010|28.795|win / open / tie / open|loss / loss / loss / loss|
|native|treeset|1024|94.903|118.423|196.142|203.064|88.455|win / open / tie / open|loss / open / loss / loss|
|native|treeset|2048|209.060|268.569|460.539|504.211|211.157|win / open / tie / open|open / open / loss / loss|
|native|deque|2048|10.123|10.241|2.501|2.261|5.098|open / open / tie / open|loss / open / loss / loss|
|native|deque|4096|21.759|21.297|4.968|4.487|10.174|open / open / tie / open|loss / loss / loss / loss|
|native|deque|8192|44.459|44.774|9.911|8.967|20.392|open / open / tie / open|loss / open / loss / loss|
|native|binary_heap|1024|18.278|46.545|28.927|23.965|21.133|win / open / tie / open|win / loss / tie / loss|
|native|binary_heap|2048|46.563|120.636|94.498|50.678|49.210|win / open / tie / open|open / open / tie / open|
|native|binary_heap|4096|117.231|270.020|224.124|95.760|112.526|win / open / tie / open|loss / open / tie / loss|
|native|sort_dedup|1024|25.636|17.673|32.832|33.804|8.724|loss / open / tie / loss|loss / open / tie / loss|
|native|sort_dedup|2048|87.262|79.250|80.499|84.356|17.351|loss / open / tie / loss|loss / open / tie / loss|
|native|sort_dedup|4096|194.415|191.450|179.776|187.700|37.234|open / open / tie / open|loss / open / tie / loss|
|native|direct_call|32768|52.447|52.605|34.914|52.620|52.476|open / open / tie / open|loss / open / tie / loss|
|native|direct_call|65536|104.774|104.719|69.790|105.018|104.691|open / open / tie / open|loss / open / tie / loss|
|native|direct_call|131072|208.582|209.946|139.374|209.946|209.901|open / open / tie / open|loss / open / tie / loss|
|native|indirect_call|32768|52.508|52.495|43.611|52.451|52.479|open / open / tie / open|loss / loss / tie / loss|
|native|indirect_call|65536|104.998|105.218|87.413|104.921|105.373|open / open / tie / open|loss / open / tie / loss|
|native|indirect_call|131072|210.369|209.765|174.381|209.703|210.309|open / open / tie / open|loss / loss / tie / loss|
|native|generic_trait|32768|34.916|34.944|43.565|34.946|34.996|open / open / tie / open|open / loss / tie / loss|
|native|generic_trait|65536|70.195|70.074|87.174|70.052|70.046|open / open / tie / open|open / open / tie / open|
|native|generic_trait|131072|139.619|139.976|174.881|139.891|140.432|open / open / tie / open|open / loss / tie / loss|
|native|dynamic_trait|32768|43.381|43.607|43.587|43.236|43.592|open / open / tie / open|open / open / tie / open|
|native|dynamic_trait|65536|87.201|87.202|87.307|87.179|87.296|open / open / tie / open|open / open / tie / open|
|native|dynamic_trait|131072|174.389|175.165|174.359|174.739|174.391|open / open / tie / open|open / loss / tie / loss|
|native|closure|32768|34.943|34.945|43.635|34.994|35.074|open / open / tie / open|open / open / tie / open|
|native|closure|65536|70.089|70.051|87.168|69.993|70.139|open / open / tie / open|open / open / tie / open|
|native|closure|131072|139.914|139.742|174.689|139.906|140.136|open / open / tie / open|open / loss / tie / loss|
|native|iterator_fused|8192|8.787|8.807|8.528|8.743|8.008|open / open / tie / open|loss / open / tie / loss|
|native|iterator_fused|16384|17.723|17.620|16.987|16.991|16.009|open / open / tie / open|loss / open / tie / loss|
|native|iterator_fused|32768|35.264|35.108|34.177|32.763|32.078|open / open / tie / open|loss / open / tie / loss|
|native|iterator_stored|8192|13.593|13.616|8.450|8.274|182.767|open / open / tie / open|loss / open / tie / loss|
|native|iterator_stored|16384|27.230|27.315|16.960|16.292|366.466|open / open / tie / open|loss / open / tie / loss|
|native|iterator_stored|32768|54.434|54.579|34.140|32.657|730.516|open / open / tie / open|loss / loss / tie / loss|
|native|enum_match|8192|16.103|16.079|12.254|13.893|16.514|open / open / tie / open|loss / loss / tie / loss|
|native|enum_match|16384|31.928|32.176|24.880|27.869|33.330|open / open / tie / open|loss / loss / tie / loss|
|native|enum_match|32768|63.904|63.866|49.222|55.448|66.284|open / open / tie / open|loss / loss / tie / loss|
|native|option_result|8192|11.307|11.108|8.966|9.141|8.921|open / open / tie / open|loss / open / tie / loss|
|native|option_result|16384|22.683|22.562|17.920|18.106|17.899|open / open / tie / open|loss / loss / tie / loss|
|native|option_result|32768|45.428|44.922|36.068|36.544|35.649|open / open / tie / open|loss / open / tie / loss|
|native|box_drop|1024|19.111|18.771|13.148|13.247|18.163|open / open / tie / open|loss / open / tie / loss|
|native|box_drop|2048|37.792|36.953|26.293|26.423|36.490|open / open / tie / open|loss / open / tie / loss|
|native|box_drop|4096|81.041|78.622|55.363|56.307|77.838|open / open / tie / open|loss / open / tie / loss|
|native|string_build|1024|5.087|4.847|2.554|1.927|3.817|loss / open / tie / loss|loss / loss / win / loss|
|native|string_build|2048|9.847|9.493|4.916|3.730|7.450|loss / open / tie / loss|loss / open / win / loss|
|native|string_build|4096|19.109|18.490|9.574|7.317|14.757|loss / open / tie / loss|loss / open / win / loss|
|native|string_find|1024|3.557|3.566|0.948|0.956|4.102|open / open / tie / open|loss / loss / win / loss|
|native|string_find|2048|6.846|6.863|1.662|1.784|8.005|open / open / tie / open|loss / open / win / loss|
|native|string_find|4096|13.453|13.539|3.170|3.382|15.754|open / open / tie / open|loss / open / win / loss|
|native|string_split|1024|6.475|6.513|6.447|6.586|11.426|open / open / tie / open|open / open / loss / loss|
|native|string_split|2048|12.505|12.575|12.595|12.964|22.705|open / open / tie / open|open / open / loss / loss|
|native|string_split|4096|24.524|24.783|25.166|25.833|45.146|open / open / tie / open|win / loss / loss / loss|
|native|string_replace|1024|11.371|11.309|8.685|7.827|12.404|open / open / win / open|loss / open / loss / loss|
|native|string_replace|2048|22.514|22.161|16.842|15.398|24.254|open / open / win / open|loss / open / loss / loss|
|native|string_replace|4096|44.414|52.818|33.606|30.454|47.940|win / win / win / win|loss / loss / loss / loss|
|native|utf8_validate|1024|10.235|10.147|4.627|5.429|7.926|open / open / tie / open|loss / loss / tie / loss|
|native|utf8_validate|2048|20.295|20.332|9.181|10.794|15.845|open / open / tie / open|loss / open / tie / loss|
|native|utf8_validate|4096|40.753|40.688|18.261|21.505|31.838|open / open / tie / open|loss / loss / tie / loss|
|native|format_interpolate|256|9.788|12.008|13.362|12.943|12.466|win / open / tie / open|win / open / loss / loss|
|native|format_interpolate|512|19.177|24.088|26.734|26.451|24.997|win / open / tie / open|win / loss / loss / loss|
|native|format_interpolate|1024|37.743|46.974|52.978|52.131|48.460|win / open / tie / open|win / open / loss / loss|
|native|integer_parse|2048|11.166|11.123|22.444|22.889|9.205|open / open / tie / open|loss / open / tie / loss|
|native|integer_parse|4096|22.290|22.312|44.821|46.131|18.488|open / open / tie / open|loss / open / tie / loss|
|native|integer_parse|8192|44.654|44.529|90.038|91.617|36.860|open / open / tie / open|loss / loss / tie / loss|
|native|float_parse|256|2.810|15.807|10.673|10.661|2.935|win / open / tie / open|win / loss / tie / loss|
|native|float_parse|512|5.656|31.295|21.369|21.568|5.861|win / open / tie / open|win / loss / tie / loss|
|native|float_parse|1024|11.347|62.629|42.725|42.644|11.632|win / open / tie / open|open / open / tie / open|
|native|json_roundtrip|128|10.802|23.415|7.588|7.697|4.255|win / open / win / open|loss / loss / loss / loss|
|native|json_roundtrip|256|20.801|45.856|15.221|15.409|8.111|win / open / win / open|loss / loss / loss / loss|
|native|json_roundtrip|512|40.488|89.137|29.613|30.291|15.757|win / open / win / open|loss / loss / loss / loss|
|native|csv_roundtrip|128|21.726|36.846|11.897|12.494|20.452|win / open / win / open|loss / loss / loss / loss|
|native|csv_roundtrip|256|44.480|76.683|23.297|24.228|39.236|win / open / win / open|loss / open / loss / loss|
|native|csv_roundtrip|512|86.535|147.570|46.405|48.136|75.751|win / open / win / open|loss / loss / loss / loss|
|native|thread_spawn_join|2|25.784|25.666|23.866|23.629|25.423|open / open / tie / open|open / open / loss / loss|
|native|thread_spawn_join|4|49.623|50.161|46.257|47.152|51.512|open / open / tie / open|open / open / loss / loss|
|native|thread_spawn_join|8|95.055|94.680|88.339|88.755|97.212|open / open / tie / open|loss / loss / loss / loss|
|native|mutex|2048|60.723|64.273|11.868|11.918|45.106|open / open / tie / open|loss / open / loss / loss|
|native|mutex|4096|136.351|137.567|27.574|28.163|101.019|open / open / tie / open|loss / open / loss / loss|
|native|mutex|8192|268.103|274.526|53.589|49.636|189.964|open / open / tie / open|loss / open / loss / loss|
|native|rwlock|1024|148.804|160.869|124.546|119.486|54.459|open / open / tie / open|loss / open / loss / loss|
|native|rwlock|2048|295.084|311.805|234.293|225.843|101.903|open / open / tie / open|loss / loss / loss / loss|
|native|rwlock|4096|431.656|391.408|305.069|313.325|143.420|open / open / tie / open|loss / open / loss / loss|
|native|atomic_two_threads|4096|174.581|182.035|138.814|132.933|97.777|open / open / tie / open|loss / open / loss / loss|
|native|atomic_two_threads|8192|346.474|342.913|258.984|235.606|168.802|open / open / tie / open|loss / open / loss / loss|
|native|atomic_two_threads|16384|781.794|750.059|537.841|492.315|366.118|open / open / tie / open|loss / open / loss / loss|
|native|bounded_channel|512|126.004|115.402|101.835|99.356|38.412|open / open / tie / open|loss / open / loss / loss|
|native|bounded_channel|1024|232.349|259.788|211.812|204.354|55.760|open / open / tie / open|loss / loss / loss / loss|
|native|bounded_channel|2048|522.068|505.935|389.844|381.055|91.066|open / open / tie / open|loss / loss / loss / loss|
|native|thread_pool|64|70.125|88.114|17.738|17.210|17.331|win / open / win / open|loss / open / loss / loss|
|native|thread_pool|128|123.238|158.325|17.912|17.153|17.589|win / open / win / open|loss / open / loss / loss|
|native|thread_pool|256|236.055|297.053|17.499|17.569|18.958|win / open / win / open|loss / open / loss / loss|
|native|parallel_sum_1|65536|139.457|134.542|78.749|89.423|89.155|open / open / tie / open|loss / open / loss / loss|
|native|parallel_sum_1|131072|251.963|251.353|136.405|168.121|189.893|open / open / tie / open|loss / open / loss / loss|
|native|parallel_sum_1|262144|627.385|629.990|301.056|326.199|337.614|open / open / tie / open|loss / open / loss / loss|
|native|parallel_sum_2|65536|104.291|105.697|66.850|76.451|78.941|open / open / loss / loss|loss / open / loss / loss|
|native|parallel_sum_2|131072|175.832|179.481|121.894|146.378|147.798|open / open / open / open|loss / loss / loss / loss|
|native|parallel_sum_2|262144|329.050|327.691|220.141|260.092|264.577|open / open / open / open|loss / open / loss / loss|
|native|parallel_sum_4|65536|118.613|118.951|70.408|79.623|82.525|open / open / open / open|loss / open / loss / loss|
|native|parallel_sum_4|131072|185.388|187.873|117.369|134.046|138.827|open / open / open / open|loss / open / loss / loss|
|native|parallel_sum_4|262144|355.373|341.784|212.989|251.844|250.853|open / open / open / open|loss / open / loss / loss|
|native|parallel_sort_2|2048|84.345|88.735|45.486|42.488|31.473|win / open / open / open|loss / open / loss / loss|
|native|parallel_sort_2|4096|146.340|150.062|79.654|72.581|47.965|open / open / tie / open|loss / open / loss / loss|
|native|parallel_sort_2|8192|274.144|283.109|158.210|135.325|80.320|open / open / open / open|loss / open / loss / loss|
|native|async_spawn_yield|128|49.257|100.817|0.816|0.939|20.176|win / open / win / open|loss / open / loss / loss|
|native|async_spawn_yield|256|96.309|192.867|1.582|1.698|40.082|win / open / win / open|loss / open / loss / loss|
|native|async_spawn_yield|512|176.045|347.130|3.122|3.460|76.449|win / open / win / open|loss / loss / loss / loss|
|native|cancel_child|512|83.892|109.197|13.402|14.713|16.333|open / open / win / open|loss / open / loss / loss|
|native|cancel_child|1024|178.638|232.273|15.671|17.173|22.441|open / open / win / open|loss / loss / loss / loss|
|native|cancel_child|2048|280.344|403.401|16.462|18.348|26.117|win / open / win / open|loss / loss / loss / loss|
|native|buffered_lines|512|116.629|121.258|59.719|65.024|76.570|open / open / tie / open|loss / open / n/a / n/a|
|native|buffered_lines|1024|197.190|201.071|93.998|93.062|129.740|open / open / tie / open|loss / open / n/a / n/a|
|native|buffered_lines|2048|331.342|332.207|138.205|143.196|193.212|open / open / tie / open|loss / open / n/a / n/a|
|native|file_roundtrip|32768|74.231|76.413|68.113|58.852|51.967|open / open / tie / open|loss / loss / n/a / n/a|
|native|file_roundtrip|65536|91.844|93.026|81.459|62.569|51.163|open / open / tie / open|loss / loss / n/a / n/a|
|native|file_roundtrip|131072|190.829|217.148|164.429|125.119|88.821|open / open / tie / open|loss / loss / n/a / n/a|
|native|directory_roundtrip|4|118.094|117.923|108.298|107.668|109.452|open / open / tie / open|open / open / n/a / n/a|
|native|directory_roundtrip|8|188.816|186.723|171.004|174.432|170.795|open / open / tie / open|open / open / n/a / n/a|
|native|directory_roundtrip|16|277.363|274.724|282.942|286.950|268.472|open / open / tie / open|open / open / n/a / n/a|
|native|tcp_echo|8|53.734|54.813|56.234|53.458|52.800|open / open / tie / open|open / loss / loss / loss|
|native|tcp_echo|16|115.264|110.574|113.306|110.703|114.779|open / open / tie / open|open / loss / loss / loss|
|native|tcp_echo|32|177.828|173.678|171.429|160.925|175.761|open / open / tie / open|open / loss / loss / loss|
|native|udp_echo|16|87.338|79.290|62.938|63.008|63.879|open / open / tie / open|open / loss / loss / loss|
|native|udp_echo|32|145.101|138.792|103.376|109.397|113.069|open / open / tie / open|open / loss / loss / loss|
|native|udp_echo|64|276.072|286.557|214.619|214.118|220.146|open / open / tie / open|loss / loss / loss / loss|
|native|sqlite_insert_sum|64|132.968|123.220|125.191|128.697|124.038|open / open / tie / open|open / loss / tie / loss|
|native|sqlite_insert_sum|128|170.876|180.180|176.141|178.888|195.284|open / open / tie / open|open / open / tie / open|
|native|sqlite_insert_sum|256|319.892|312.425|328.267|331.218|303.755|open / open / tie / open|open / open / tie / open|
|native|process_status|1|533.726|582.866|561.702|539.500|532.474|open / open / tie / open|open / open / loss / loss|
|native|process_status|2|1050.044|1038.108|1065.571|1007.005|1023.605|open / open / tie / open|open / loss / loss / loss|
|native|process_status|4|2469.695|2793.838|2931.135|2518.331|2514.945|open / open / tie / open|open / open / loss / loss|
|native|http_parse|32|18.708|28.611|4.794|4.706|6.991|open / open / win / open|loss / open / loss / loss|
|native|http_parse|64|35.099|54.982|7.955|8.308|13.435|win / open / win / open|loss / open / loss / loss|
|native|http_parse|128|69.344|110.907|16.392|16.455|26.092|win / open / win / open|loss / open / loss / loss|
|native|future_poll|512|6.581|90.861|0.536|0.918|15.033|win / open / win / open|loss / open / loss / loss|
|native|future_poll|1024|11.217|181.611|1.080|1.971|29.871|win / open / win / open|loss / open / loss / loss|
|native|future_poll|2048|20.450|355.324|2.181|3.941|60.974|win / open / win / open|loss / open / loss / loss|
|native|mutex_two_threads|1024|177.728|174.470|111.434|118.495|86.385|open / open / tie / open|loss / open / loss / loss|
|native|mutex_two_threads|2048|307.109|321.667|194.301|218.056|152.042|open / open / tie / open|loss / open / loss / loss|
|native|mutex_two_threads|4096|650.096|657.892|384.678|386.805|300.116|open / open / tie / open|loss / open / loss / loss|
