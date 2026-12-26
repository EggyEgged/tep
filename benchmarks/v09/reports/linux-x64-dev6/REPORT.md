# Concurrency and systems results · tep dev.6

[Dashboard](index.html) · [Additional studies](SUPPLEMENT.md) · [Adverse results](REGRESSIONS.md) · [All observations](../../results/linux-x64-dev6/measurements.csv) · [Pairwise differences](../../results/linux-x64-dev6/gaps.csv) · [Raw rounds](../../results/linux-x64-dev6/raw.json.gz) · [Method](../../dev6/README.md)

Ratios divide the rival median by dev.6. Positive time changes mean slower execution. Geometric means include unresolved rows. Only interval-separated losses appear in the worst columns. Best control takes the minimum across GCC, Clang and Rust separately for each metric.

Time and RSS use 99% median sign intervals. Heap and cumulative traffic use observed ranges. Efficient requires faster execution and lower or tied live heap. Bounded adds a demonstrated RSS increase of at most 64 KiB. Joint requires strictly lower time, live heap and RSS. Resident requires lower time and strictly lower RSS, irrespective of heap. A demonstrated disadvantage fails a combined criterion. Missing data take precedence. Only identical constant allocation ranges count as ties.

## Both · 516 rows

|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|
|---|---:|---:|---|---|
|dev.5|1.0669×|-0.007|—|—|
|dev.4|1.1905×|-0.071|native treeset 512 (0.904×, +4.167)|native treeset 2048 (0.944×, +12.282)|
|dev.3|1.3207×|-0.072|native hashset 2048 (0.563×, +21.337)|native hashset 2048 (0.563×, +21.337)|
|dev.2|1.4807×|-3.096|native hashset 2048 (0.696×, +14.862)|native hashset 4096 (0.871×, +15.792)|
|dev.1|1.4808×|-3.249|native hashset 2048 (0.691×, +15.086)|native hashset 2048 (0.691×, +15.086)|
|0.8|2.0619×|-17.197|portable option_result 8192 (0.936×, +0.726)|native option_result 32768 (0.946×, +2.453)|
|GCC|0.8424×|+2.021|portable async_spawn_yield 128 (0.023×, +36.909)|portable cancel_child 2048 (0.082×, +304.429)|
|Clang|0.8376×|+1.607|portable async_spawn_yield 128 (0.022×, +36.944)|native tcp_echo 32 (0.425×, +401.493)|
|Rust|0.9403×|+0.280|native arena_slots 2048 (0.104×, +28.469)|native bounded_channel 2048 (0.201×, +424.568)|
|Best control|0.6950×|+4.013|portable async_spawn_yield 128 (0.022×, +36.944)|native tcp_echo 32 (0.359×, +447.368)|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|47|0|0|469|0|
|time|dev.4|137|5|0|374|0|
|time|dev.3|169|3|0|344|0|
|time|dev.2|292|7|0|217|0|
|time|dev.1|293|9|0|214|0|
|time|0.8|339|4|0|173|0|
|time|GCC|124|253|0|139|0|
|time|Clang|89|236|0|191|0|
|time|Rust|127|197|0|192|0|
|time|Best control|62|311|0|143|0|
|heap|dev.5|78|0|438|0|0|
|heap|dev.4|96|0|420|0|0|
|heap|dev.3|108|0|408|0|0|
|heap|dev.2|108|0|408|0|0|
|heap|dev.1|108|0|408|0|0|
|heap|0.8|114|0|402|0|0|
|heap|GCC|30|192|294|0|0|
|heap|Clang|30|192|294|0|0|
|heap|Rust|72|150|294|0|0|
|heap|Best control|24|198|294|0|0|
|rss|dev.5|12|0|0|504|0|
|rss|dev.4|16|0|0|500|0|
|rss|dev.3|19|0|0|497|0|
|rss|dev.2|17|0|0|499|0|
|rss|dev.1|21|0|0|495|0|
|rss|0.8|22|0|0|494|0|
|rss|GCC|0|79|0|437|0|
|rss|Clang|0|72|0|444|0|
|rss|Rust|516|0|0|0|0|
|rss|Best control|0|108|0|408|0|
|traffic|dev.5|78|0|438|0|0|
|traffic|dev.4|96|0|420|0|0|
|traffic|dev.3|108|0|408|0|0|
|traffic|dev.2|108|0|408|0|0|
|traffic|dev.1|108|0|408|0|0|
|traffic|0.8|114|0|402|0|0|
|traffic|GCC|36|204|276|0|0|
|traffic|Clang|36|204|276|0|0|
|traffic|Rust|60|180|276|0|0|
|traffic|Best control|30|210|276|0|0|
|efficient|dev.5|47|0|0|469|0|
|efficient|dev.4|137|5|0|374|0|
|efficient|dev.3|169|3|0|344|0|
|efficient|dev.2|292|7|0|217|0|
|efficient|dev.1|293|9|0|214|0|
|efficient|0.8|339|4|0|173|0|
|efficient|GCC|95|351|0|70|0|
|efficient|Clang|65|332|0|119|0|
|efficient|Rust|101|274|0|141|0|
|efficient|Best control|51|387|0|78|0|
|bounded|dev.5|3|0|0|513|0|
|bounded|dev.4|13|5|0|498|0|
|bounded|dev.3|18|3|0|495|0|
|bounded|dev.2|28|7|0|481|0|
|bounded|dev.1|27|9|0|480|0|
|bounded|0.8|24|4|0|488|0|
|bounded|GCC|4|352|0|160|0|
|bounded|Clang|3|333|0|180|0|
|bounded|Rust|101|274|0|141|0|
|bounded|Best control|2|388|0|126|0|
|joint|dev.5|2|0|0|514|0|
|joint|dev.4|5|5|0|506|0|
|joint|dev.3|9|3|0|504|0|
|joint|dev.2|9|7|0|500|0|
|joint|dev.1|12|9|0|495|0|
|joint|0.8|12|4|0|500|0|
|joint|GCC|0|367|0|149|0|
|joint|Clang|0|352|0|164|0|
|joint|Rust|36|274|0|206|0|
|joint|Best control|0|410|0|106|0|
|resident|dev.5|2|0|0|514|0|
|resident|dev.4|5|5|0|506|0|
|resident|dev.3|9|3|0|504|0|
|resident|dev.2|9|7|0|500|0|
|resident|dev.1|12|9|0|495|0|
|resident|0.8|12|4|0|500|0|
|resident|GCC|0|298|0|218|0|
|resident|Clang|0|279|0|237|0|
|resident|Rust|127|197|0|192|0|
|resident|Best control|0|354|0|162|0|

## Portable · 258 rows

|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|
|---|---:|---:|---|---|
|dev.5|1.0684×|-0.012|—|—|
|dev.4|1.1896×|-0.068|portable box_drop 2048 (0.939×, +2.339)|portable box_drop 2048 (0.939×, +2.339)|
|dev.3|1.3281×|-0.075|—|—|
|dev.2|1.4693×|-2.908|portable option_result 8192 (0.941×, +0.675)|portable option_result 32768 (0.966×, +1.506)|
|dev.1|1.4720×|-3.021|portable option_result 8192 (0.944×, +0.636)|portable option_result 32768 (0.965×, +1.550)|
|0.8|2.0445×|-17.663|portable option_result 8192 (0.936×, +0.726)|portable option_result 32768 (0.957×, +1.922)|
|GCC|0.8383×|+1.734|portable async_spawn_yield 128 (0.023×, +36.909)|portable cancel_child 2048 (0.082×, +304.429)|
|Clang|0.8500×|+1.453|portable async_spawn_yield 128 (0.022×, +36.944)|portable cancel_child 2048 (0.086×, +303.219)|
|Rust|0.9320×|+0.267|portable thread_pool 256 (0.106×, +156.130)|portable mutex_two_threads 4096 (0.411×, +388.850)|
|Best control|0.7031×|+3.787|portable async_spawn_yield 128 (0.022×, +36.944)|portable mutex_two_threads 4096 (0.411×, +388.850)|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|23|0|0|235|0|
|time|dev.4|66|2|0|190|0|
|time|dev.3|85|0|0|173|0|
|time|dev.2|138|3|0|117|0|
|time|dev.1|141|4|0|113|0|
|time|0.8|169|2|0|87|0|
|time|GCC|62|122|0|74|0|
|time|Clang|46|116|0|96|0|
|time|Rust|62|97|0|99|0|
|time|Best control|30|151|0|77|0|
|heap|dev.5|39|0|219|0|0|
|heap|dev.4|48|0|210|0|0|
|heap|dev.3|54|0|204|0|0|
|heap|dev.2|54|0|204|0|0|
|heap|dev.1|54|0|204|0|0|
|heap|0.8|57|0|201|0|0|
|heap|GCC|15|96|147|0|0|
|heap|Clang|15|96|147|0|0|
|heap|Rust|36|75|147|0|0|
|heap|Best control|12|99|147|0|0|
|rss|dev.5|8|0|0|250|0|
|rss|dev.4|9|0|0|249|0|
|rss|dev.3|9|0|0|249|0|
|rss|dev.2|10|0|0|248|0|
|rss|dev.1|11|0|0|247|0|
|rss|0.8|12|0|0|246|0|
|rss|GCC|0|41|0|217|0|
|rss|Clang|0|37|0|221|0|
|rss|Rust|258|0|0|0|0|
|rss|Best control|0|58|0|200|0|
|traffic|dev.5|39|0|219|0|0|
|traffic|dev.4|48|0|210|0|0|
|traffic|dev.3|54|0|204|0|0|
|traffic|dev.2|54|0|204|0|0|
|traffic|dev.1|54|0|204|0|0|
|traffic|0.8|57|0|201|0|0|
|traffic|GCC|18|102|138|0|0|
|traffic|Clang|18|102|138|0|0|
|traffic|Rust|30|90|138|0|0|
|traffic|Best control|15|105|138|0|0|
|efficient|dev.5|23|0|0|235|0|
|efficient|dev.4|66|2|0|190|0|
|efficient|dev.3|85|0|0|173|0|
|efficient|dev.2|138|3|0|117|0|
|efficient|dev.1|141|4|0|113|0|
|efficient|0.8|169|2|0|87|0|
|efficient|GCC|47|173|0|38|0|
|efficient|Clang|32|165|0|61|0|
|efficient|Rust|47|139|0|72|0|
|efficient|Best control|22|193|0|43|0|
|bounded|dev.5|2|0|0|256|0|
|bounded|dev.4|8|2|0|248|0|
|bounded|dev.3|13|0|0|245|0|
|bounded|dev.2|17|3|0|238|0|
|bounded|dev.1|18|4|0|236|0|
|bounded|0.8|16|2|0|240|0|
|bounded|GCC|3|174|0|81|0|
|bounded|Clang|1|166|0|91|0|
|bounded|Rust|47|139|0|72|0|
|bounded|Best control|1|194|0|63|0|
|joint|dev.5|1|0|0|257|0|
|joint|dev.4|3|2|0|253|0|
|joint|dev.3|5|0|0|253|0|
|joint|dev.2|4|3|0|251|0|
|joint|dev.1|7|4|0|247|0|
|joint|0.8|7|2|0|249|0|
|joint|GCC|0|183|0|75|0|
|joint|Clang|0|174|0|84|0|
|joint|Rust|18|139|0|101|0|
|joint|Best control|0|205|0|53|0|
|resident|dev.5|1|0|0|257|0|
|resident|dev.4|3|2|0|253|0|
|resident|dev.3|5|0|0|253|0|
|resident|dev.2|4|3|0|251|0|
|resident|dev.1|7|4|0|247|0|
|resident|0.8|7|2|0|249|0|
|resident|GCC|0|146|0|112|0|
|resident|Clang|0|138|0|120|0|
|resident|Rust|62|97|0|99|0|
|resident|Best control|0|175|0|83|0|

## Native · 258 rows

|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|
|---|---:|---:|---|---|
|dev.5|1.0654×|-0.000|—|—|
|dev.4|1.1913×|-0.081|native treeset 512 (0.904×, +4.167)|native treeset 2048 (0.944×, +12.282)|
|dev.3|1.3134×|-0.066|native hashset 2048 (0.563×, +21.337)|native hashset 2048 (0.563×, +21.337)|
|dev.2|1.4922×|-3.813|native hashset 2048 (0.696×, +14.862)|native hashset 4096 (0.871×, +15.792)|
|dev.1|1.4897×|-3.776|native hashset 2048 (0.691×, +15.086)|native hashset 2048 (0.691×, +15.086)|
|0.8|2.0795×|-16.796|native option_result 32768 (0.946×, +2.453)|native option_result 32768 (0.946×, +2.453)|
|GCC|0.8465×|+2.627|native async_spawn_yield 256 (0.025×, +75.014)|native mutex_two_threads 4096 (0.567×, +292.394)|
|Clang|0.8253×|+1.633|native async_spawn_yield 128 (0.025×, +35.434)|native tcp_echo 32 (0.425×, +401.493)|
|Rust|0.9487×|+0.280|native arena_slots 2048 (0.104×, +28.469)|native bounded_channel 2048 (0.201×, +424.568)|
|Best control|0.6870×|+4.414|native async_spawn_yield 256 (0.025×, +75.014)|native tcp_echo 32 (0.359×, +447.368)|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|24|0|0|234|0|
|time|dev.4|71|3|0|184|0|
|time|dev.3|84|3|0|171|0|
|time|dev.2|154|4|0|100|0|
|time|dev.1|152|5|0|101|0|
|time|0.8|170|2|0|86|0|
|time|GCC|62|131|0|65|0|
|time|Clang|43|120|0|95|0|
|time|Rust|65|100|0|93|0|
|time|Best control|32|160|0|66|0|
|heap|dev.5|39|0|219|0|0|
|heap|dev.4|48|0|210|0|0|
|heap|dev.3|54|0|204|0|0|
|heap|dev.2|54|0|204|0|0|
|heap|dev.1|54|0|204|0|0|
|heap|0.8|57|0|201|0|0|
|heap|GCC|15|96|147|0|0|
|heap|Clang|15|96|147|0|0|
|heap|Rust|36|75|147|0|0|
|heap|Best control|12|99|147|0|0|
|rss|dev.5|4|0|0|254|0|
|rss|dev.4|7|0|0|251|0|
|rss|dev.3|10|0|0|248|0|
|rss|dev.2|7|0|0|251|0|
|rss|dev.1|10|0|0|248|0|
|rss|0.8|10|0|0|248|0|
|rss|GCC|0|38|0|220|0|
|rss|Clang|0|35|0|223|0|
|rss|Rust|258|0|0|0|0|
|rss|Best control|0|50|0|208|0|
|traffic|dev.5|39|0|219|0|0|
|traffic|dev.4|48|0|210|0|0|
|traffic|dev.3|54|0|204|0|0|
|traffic|dev.2|54|0|204|0|0|
|traffic|dev.1|54|0|204|0|0|
|traffic|0.8|57|0|201|0|0|
|traffic|GCC|18|102|138|0|0|
|traffic|Clang|18|102|138|0|0|
|traffic|Rust|30|90|138|0|0|
|traffic|Best control|15|105|138|0|0|
|efficient|dev.5|24|0|0|234|0|
|efficient|dev.4|71|3|0|184|0|
|efficient|dev.3|84|3|0|171|0|
|efficient|dev.2|154|4|0|100|0|
|efficient|dev.1|152|5|0|101|0|
|efficient|0.8|170|2|0|86|0|
|efficient|GCC|48|178|0|32|0|
|efficient|Clang|33|167|0|58|0|
|efficient|Rust|54|135|0|69|0|
|efficient|Best control|29|194|0|35|0|
|bounded|dev.5|1|0|0|257|0|
|bounded|dev.4|5|3|0|250|0|
|bounded|dev.3|5|3|0|250|0|
|bounded|dev.2|11|4|0|243|0|
|bounded|dev.1|9|5|0|244|0|
|bounded|0.8|8|2|0|248|0|
|bounded|GCC|1|178|0|79|0|
|bounded|Clang|2|167|0|89|0|
|bounded|Rust|54|135|0|69|0|
|bounded|Best control|1|194|0|63|0|
|joint|dev.5|1|0|0|257|0|
|joint|dev.4|2|3|0|253|0|
|joint|dev.3|4|3|0|251|0|
|joint|dev.2|5|4|0|249|0|
|joint|dev.1|5|5|0|248|0|
|joint|0.8|5|2|0|251|0|
|joint|GCC|0|184|0|74|0|
|joint|Clang|0|178|0|80|0|
|joint|Rust|18|135|0|105|0|
|joint|Best control|0|205|0|53|0|
|resident|dev.5|1|0|0|257|0|
|resident|dev.4|2|3|0|253|0|
|resident|dev.3|4|3|0|251|0|
|resident|dev.2|5|4|0|249|0|
|resident|dev.1|5|5|0|248|0|
|resident|0.8|5|2|0|251|0|
|resident|GCC|0|152|0|106|0|
|resident|Clang|0|141|0|117|0|
|resident|Rust|65|100|0|93|0|
|resident|Best control|0|179|0|79|0|

## Per-row decisions

Medians in µs. Decisions show time, live heap, RSS and strict joint outcome, in order.

|Profile|Kernel|N|dev.6|dev.5|dev.4|dev.3|dev.2|dev.1|0.8|GCC|Clang|Rust|vs dev.5|vs best|
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|portable|integer_mix|8192|13.001|13.070|13.054|13.075|13.007|13.054|13.063|13.088|13.036|13.035|open / tie / open / open|open / tie / open / open|
|portable|integer_mix|16384|26.101|26.140|25.975|26.173|26.060|26.129|26.137|26.196|26.158|26.134|open / tie / open / open|open / tie / open / open|
|portable|integer_mix|32768|52.238|52.230|52.073|51.880|51.918|52.275|51.911|52.223|52.129|51.895|open / tie / open / open|open / tie / open / open|
|portable|float_recurrence|4096|9.800|9.809|9.795|9.799|9.801|9.772|9.792|9.741|9.755|9.800|open / tie / open / open|open / tie / open / open|
|portable|float_recurrence|8192|19.592|19.678|19.668|19.675|19.662|19.570|19.598|19.545|19.623|19.669|open / tie / open / open|open / tie / open / open|
|portable|float_recurrence|16384|39.431|39.441|39.535|39.416|39.425|39.494|39.505|39.200|39.414|39.177|open / tie / open / open|open / tie / open / open|
|portable|vector_add|4096|6.502|6.499|6.533|6.506|9.507|9.503|31.755|7.038|6.968|6.903|open / tie / open / open|win / tie / open / open|
|portable|vector_add|8192|13.295|13.280|13.342|13.332|19.259|19.172|62.729|13.907|14.182|14.195|open / tie / open / open|open / tie / open / open|
|portable|vector_add|16384|26.805|26.578|26.511|26.410|38.250|38.257|125.040|27.841|28.184|28.154|open / tie / open / open|open / tie / open / open|
|portable|dot_product|4096|5.816|5.840|5.835|5.821|8.765|8.770|30.605|6.106|6.237|6.203|open / tie / open / open|open / tie / open / open|
|portable|dot_product|8192|11.673|11.607|11.630|11.674|17.475|17.502|61.219|12.230|12.413|12.424|open / tie / open / open|win / tie / open / open|
|portable|dot_product|16384|23.133|23.277|23.202|23.294|35.124|34.892|122.256|24.468|24.913|24.829|open / tie / open / open|win / tie / open / open|
|portable|matrix_multiply|16|1.368|1.377|1.376|1.370|3.714|3.833|5.274|1.667|1.386|2.101|open / tie / open / open|open / tie / open / open|
|portable|matrix_multiply|32|9.222|9.611|9.275|9.298|35.502|34.779|33.395|11.871|9.276|18.880|open / tie / open / open|open / tie / open / open|
|portable|matrix_multiply|64|76.647|76.884|77.061|76.853|234.724|232.042|237.899|93.444|77.436|144.286|open / tie / open / open|open / tie / open / open|
|portable|integer_reduction|32768|8.422|8.360|8.376|8.387|17.503|17.455|17.712|12.722|12.197|11.992|open / tie / open / open|win / tie / open / open|
|portable|integer_reduction|65536|16.641|16.478|16.511|16.599|34.884|35.020|35.674|25.457|24.285|24.094|open / tie / open / open|win / tie / open / open|
|portable|integer_reduction|131072|32.884|32.898|32.915|32.934|69.809|69.742|74.932|53.562|48.851|48.338|open / tie / open / open|win / tie / open / open|
|portable|midpoint_integral|8192|10.569|10.458|10.487|10.488|10.402|10.577|10.680|8.727|10.403|10.419|open / tie / open / open|loss / tie / open / loss|
|portable|midpoint_integral|16384|20.613|20.596|20.634|20.606|20.613|20.582|20.801|17.330|20.351|20.503|open / tie / open / open|loss / tie / open / loss|
|portable|midpoint_integral|32768|40.837|40.765|40.814|40.931|40.801|40.780|40.867|34.628|40.420|40.740|open / tie / open / open|loss / tie / open / loss|
|portable|polynomial|8192|9.233|9.231|9.233|9.228|9.614|9.652|9.588|9.331|9.278|9.227|open / tie / open / open|open / tie / open / open|
|portable|polynomial|16384|18.472|18.478|18.470|18.507|19.173|19.242|19.249|18.752|18.455|18.551|open / tie / open / open|open / tie / open / open|
|portable|polynomial|32768|36.973|37.021|36.908|36.911|38.789|38.388|38.425|38.007|37.095|37.142|open / tie / open / open|open / tie / open / open|
|portable|mandelbrot|16|8.089|8.088|8.056|8.120|8.091|8.056|8.092|7.845|7.991|7.945|open / tie / open / open|loss / tie / open / loss|
|portable|mandelbrot|32|32.424|32.465|32.575|32.469|32.443|32.533|32.574|31.354|32.358|32.066|open / tie / open / open|loss / tie / open / loss|
|portable|mandelbrot|64|131.617|131.364|131.814|131.299|131.027|131.463|131.405|130.456|130.912|130.642|open / tie / open / open|open / tie / open / open|
|portable|harmonic_oscillator|4096|15.151|15.166|15.182|15.165|15.168|15.097|15.186|15.171|15.120|15.161|open / tie / open / open|open / tie / open / open|
|portable|harmonic_oscillator|8192|30.447|30.395|30.327|30.389|30.246|30.396|30.415|30.367|30.460|30.391|open / tie / open / open|open / tie / open / open|
|portable|harmonic_oscillator|16384|60.592|60.646|60.805|61.032|60.484|60.900|60.614|60.644|60.723|60.884|open / tie / open / open|open / tie / loss / loss|
|portable|simd_u32x4|4096|9.981|9.923|9.986|9.947|10.099|10.061|10.082|9.970|9.925|4.348|open / tie / open / open|loss / tie / open / loss|
|portable|simd_u32x4|8192|19.942|19.992|19.981|19.983|20.241|20.279|20.215|19.964|19.968|8.717|open / tie / open / open|loss / tie / open / loss|
|portable|simd_u32x4|16384|39.842|39.666|39.746|39.672|40.368|40.220|40.490|39.711|39.681|17.335|open / tie / open / open|loss / tie / open / loss|
|portable|heapsort|1024|31.580|31.671|31.405|31.190|37.767|36.749|33.575|29.828|20.059|20.321|open / tie / open / open|loss / tie / open / loss|
|portable|heapsort|2048|98.126|98.614|98.170|98.342|103.225|104.088|103.488|94.156|48.173|47.637|open / tie / open / open|loss / tie / open / loss|
|portable|heapsort|4096|235.502|235.101|234.612|233.919|235.741|233.794|245.671|220.114|110.806|109.568|open / tie / open / open|loss / tie / open / loss|
|portable|binary_search|4096|1.015|0.989|0.987|1.016|2.903|2.909|13.895|1.398|0.952|1.166|open / tie / open / open|loss / tie / open / loss|
|portable|binary_search|8192|1.895|1.930|1.917|1.920|6.549|6.530|27.147|2.637|1.869|2.069|open / tie / open / open|open / tie / open / open|
|portable|binary_search|16384|3.136|3.129|3.141|3.164|12.880|12.916|53.276|4.301|3.079|3.335|open / tie / open / open|loss / tie / open / loss|
|portable|linear_search|1024|14.363|14.255|14.285|14.435|20.948|20.869|23.918|13.973|14.351|14.039|open / tie / open / open|loss / tie / open / loss|
|portable|linear_search|2048|27.574|27.445|27.385|27.518|41.032|41.050|46.719|27.146|27.215|27.263|open / tie / open / open|open / tie / open / open|
|portable|linear_search|4096|56.295|56.261|56.051|56.163|84.669|84.977|96.440|55.961|56.021|55.958|open / tie / open / open|open / tie / open / open|
|portable|breadth_first|2048|8.238|8.269|8.182|8.159|9.744|9.690|22.738|11.875|7.895|7.858|open / tie / open / open|loss / tie / open / loss|
|portable|breadth_first|4096|20.136|19.934|19.937|20.000|28.463|28.180|54.494|24.008|17.274|16.157|open / tie / open / open|loss / tie / open / loss|
|portable|breadth_first|8192|55.914|55.931|56.039|56.265|75.777|76.114|117.291|50.912|53.429|41.290|open / tie / open / open|loss / tie / open / loss|
|portable|shortest_path_dag|4096|10.685|10.756|10.731|10.686|12.144|12.136|21.141|7.342|8.577|9.017|open / tie / open / open|loss / tie / open / loss|
|portable|shortest_path_dag|8192|21.329|21.357|21.338|21.433|24.298|24.295|42.214|14.631|17.098|18.936|open / tie / open / open|loss / tie / open / loss|
|portable|shortest_path_dag|16384|42.585|42.666|42.574|42.308|48.216|48.637|84.662|29.042|34.434|37.751|open / tie / open / open|loss / tie / open / loss|
|portable|tree_depth_first|4096|15.670|15.623|15.716|15.653|16.047|16.011|27.961|5.754|8.974|8.637|open / tie / open / open|loss / tie / open / loss|
|portable|tree_depth_first|8192|31.334|31.239|31.199|31.599|32.046|32.141|55.918|11.687|17.837|17.284|open / tie / open / open|loss / tie / open / loss|
|portable|tree_depth_first|16384|62.921|63.051|62.548|62.677|64.303|64.214|111.687|23.937|35.510|34.373|open / tie / open / open|loss / tie / open / loss|
|portable|substring_scan|8192|12.222|12.228|12.285|12.282|12.989|13.056|34.685|8.798|8.600|4.605|open / tie / open / open|loss / tie / open / loss|
|portable|substring_scan|16384|24.430|24.307|24.458|24.419|25.784|25.964|68.936|17.503|17.044|9.176|open / tie / open / open|loss / tie / open / loss|
|portable|substring_scan|32768|48.940|48.831|48.783|48.858|51.654|51.700|139.050|34.119|34.373|18.345|open / tie / open / open|loss / tie / loss / loss|
|portable|levenshtein|64|5.113|5.131|5.120|5.125|9.197|9.205|9.709|6.249|3.365|3.510|open / tie / open / open|loss / tie / open / loss|
|portable|levenshtein|128|20.242|20.162|20.189|20.127|36.864|36.910|37.911|25.828|13.406|14.102|open / tie / open / open|loss / tie / open / loss|
|portable|levenshtein|256|78.969|79.639|78.839|80.160|147.056|147.015|148.933|104.639|53.782|59.227|open / tie / open / open|loss / tie / open / loss|
|portable|stable_filter|8192|9.524|9.527|9.500|9.446|31.145|30.968|51.908|7.927|7.830|8.141|open / tie / open / open|loss / tie / open / loss|
|portable|stable_filter|16384|18.839|18.774|18.935|18.829|62.366|62.304|103.467|15.788|15.522|16.155|open / tie / open / open|loss / tie / open / loss|
|portable|stable_filter|32768|37.626|37.602|37.692|37.520|124.745|124.412|207.230|31.556|30.663|32.155|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_32b|1024|6.238|6.236|6.260|6.256|6.294|6.290|13.886|5.277|5.288|8.061|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_32b|2048|12.529|12.419|12.462|12.429|12.627|12.609|28.551|10.507|10.585|15.936|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_32b|4096|24.448|24.348|24.368|24.281|25.311|25.208|55.630|21.348|21.373|32.023|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_256kib|512|9.885|9.585|9.757|9.841|9.482|9.630|11.555|8.169|7.980|9.227|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_256kib|1024|20.244|19.313|20.103|19.669|19.073|19.064|23.714|15.684|15.851|18.668|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_256kib|2048|39.807|39.585|39.171|39.655|38.766|39.092|46.519|31.705|31.872|37.461|open / tie / open / open|loss / tie / open / loss|
|portable|byte_reallocation|16384|15.495|15.507|15.586|15.525|15.505|15.513|62.211|8.884|8.993|11.056|open / tie / open / open|loss / tie / open / loss|
|portable|byte_reallocation|32768|30.745|30.793|30.800|30.841|30.779|30.742|123.723|17.609|17.914|21.965|open / tie / open / open|loss / tie / open / loss|
|portable|byte_reallocation|65536|60.819|61.322|61.360|61.273|61.381|61.782|254.705|35.123|39.277|48.484|open / tie / open / open|loss / tie / open / loss|
|portable|arena_slots|1024|17.021|17.087|16.991|17.014|17.097|16.958|17.010|2.528|2.623|2.765|open / tie / open / open|loss / loss / open / loss|
|portable|arena_slots|2048|33.744|33.887|33.856|33.883|33.676|33.919|33.929|5.012|5.220|5.496|open / tie / open / open|loss / loss / open / loss|
|portable|arena_slots|4096|67.929|68.069|67.778|67.885|67.780|67.783|67.983|10.024|10.678|12.747|open / tie / open / open|loss / loss / open / loss|
|portable|memory_copy|65536|11.135|11.103|11.176|11.100|11.158|11.191|11.161|11.383|11.760|11.736|open / tie / open / open|win / loss / open / loss|
|portable|memory_copy|131072|21.836|21.787|21.832|21.816|21.871|21.854|21.816|22.447|22.396|22.366|open / tie / open / open|win / loss / open / loss|
|portable|memory_copy|262144|132.081|131.884|131.798|132.350|132.596|132.424|132.289|131.694|132.075|132.712|open / tie / open / open|open / loss / open / loss|
|portable|memory_fill|65536|8.555|8.565|8.572|8.554|8.569|8.538|8.569|8.578|8.589|8.587|open / tie / open / open|open / loss / open / loss|
|portable|memory_fill|131072|16.890|16.962|16.996|16.963|16.983|16.958|17.020|17.045|17.068|17.086|open / tie / open / open|open / loss / open / loss|
|portable|memory_fill|262144|33.824|33.919|33.864|33.877|33.852|33.832|33.722|33.850|33.896|33.866|open / tie / open / open|open / loss / open / loss|
|portable|sequential_read|4096|47.331|46.736|47.288|47.306|48.505|48.502|58.178|16.246|43.224|43.338|open / tie / open / open|loss / tie / open / loss|
|portable|sequential_read|8192|94.493|93.415|93.353|93.263|97.859|98.282|115.945|32.651|86.391|86.393|open / tie / open / open|loss / tie / open / loss|
|portable|sequential_read|16384|186.005|186.408|192.186|187.667|195.668|195.734|230.357|64.820|171.246|172.288|open / tie / open / open|loss / tie / open / loss|
|portable|random_read|4096|57.761|57.356|58.165|56.965|57.304|57.499|70.389|29.381|29.309|34.519|open / tie / open / open|loss / tie / open / loss|
|portable|random_read|8192|119.135|121.036|119.766|116.481|117.708|120.086|142.213|62.786|59.470|85.052|open / tie / open / open|loss / tie / open / loss|
|portable|random_read|16384|223.353|224.967|226.510|227.430|231.822|238.284|276.718|138.535|130.424|167.221|open / tie / open / open|loss / tie / open / loss|
|portable|pointer_chase|2048|49.453|49.353|49.474|49.518|50.335|50.288|55.345|49.468|49.242|49.515|open / tie / open / open|open / tie / open / open|
|portable|pointer_chase|4096|98.926|98.069|98.741|98.835|100.812|100.649|110.383|99.450|98.607|98.779|open / tie / open / open|open / tie / open / open|
|portable|pointer_chase|8192|303.705|303.241|303.168|302.372|307.161|306.746|324.442|301.081|301.155|301.563|open / tie / open / open|open / tie / open / open|
|portable|stack_histogram|16384|8.811|8.811|8.877|8.830|8.811|8.816|8.810|6.842|5.669|5.769|open / tie / open / open|loss / tie / open / loss|
|portable|stack_histogram|32768|17.598|17.540|17.540|17.535|17.570|17.566|17.620|13.592|11.248|11.487|open / tie / open / open|loss / tie / open / loss|
|portable|stack_histogram|65536|35.028|35.231|35.273|34.988|35.045|35.341|35.198|27.226|22.865|22.887|open / tie / open / open|loss / tie / open / loss|
|portable|heap_churn|512|7.498|7.299|7.503|7.300|8.989|8.766|17.097|4.965|5.105|8.039|open / tie / open / open|loss / loss / open / loss|
|portable|heap_churn|1024|32.824|33.132|32.736|33.325|35.295|35.568|49.451|27.277|27.631|32.969|open / tie / open / open|loss / loss / open / loss|
|portable|heap_churn|2048|69.887|69.920|69.798|70.156|73.140|73.466|101.146|59.856|60.641|70.779|open / tie / open / open|loss / loss / open / loss|
|portable|linear_search_miss|1024|18.755|18.727|18.751|18.826|27.389|27.584|30.446|18.249|18.455|18.529|open / tie / open / open|loss / tie / open / loss|
|portable|linear_search_miss|2048|36.281|36.294|36.209|36.328|54.101|54.096|59.839|35.883|36.038|36.129|open / tie / open / open|open / tie / open / open|
|portable|linear_search_miss|4096|71.748|71.798|71.511|71.716|107.587|107.858|119.778|71.347|71.612|71.544|open / tie / open / open|open / tie / open / open|
|portable|matrix_transposed|16|1.579|1.579|1.586|1.585|1.613|1.599|2.958|1.319|1.319|1.339|open / tie / open / open|loss / tie / open / loss|
|portable|matrix_transposed|32|9.703|9.766|9.697|9.680|10.299|10.299|15.868|9.359|9.209|9.318|open / tie / open / open|loss / tie / open / loss|
|portable|matrix_transposed|64|78.824|78.215|78.763|78.737|82.568|82.922|104.862|78.029|78.178|78.761|open / tie / open / open|open / tie / open / open|
|portable|vec_growth|8192|9.991|9.805|9.831|9.910|10.778|10.745|33.167|7.774|8.366|7.752|open / tie / open / open|loss / tie / open / loss|
|portable|vec_growth|16384|19.184|19.987|19.364|19.562|21.028|20.968|66.544|15.411|16.406|15.070|open / tie / open / open|loss / tie / open / loss|
|portable|vec_growth|32768|41.693|38.864|38.447|39.270|42.026|41.142|133.647|30.744|32.671|30.137|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_borrowed|8192|9.628|9.535|9.546|9.619|10.284|10.296|32.969|7.658|8.283|7.573|open / tie / open / open|loss / tie / open / loss|
|portable|vec_borrowed|16384|19.047|18.978|19.108|19.247|20.449|20.449|66.115|15.303|16.296|14.869|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_borrowed|32768|38.032|37.949|38.025|38.767|40.892|40.921|133.604|30.585|32.317|29.777|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_owned|8192|9.579|9.801|9.603|9.670|10.284|10.355|32.858|7.679|8.285|7.553|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_owned|16384|19.120|19.138|19.144|19.390|20.645|20.455|66.151|15.366|16.293|15.072|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_owned|32768|37.957|38.185|37.960|38.953|41.141|41.178|131.555|30.818|33.143|30.725|open / tie / open / open|loss / tie / open / loss|
|portable|hashmap_lookup|1024|8.668|8.856|11.740|11.854|11.455|11.492|25.336|4.999|5.383|18.904|open / tie / open / open|loss / loss / open / loss|
|portable|hashmap_lookup|2048|25.541|25.950|28.233|29.119|27.428|27.697|55.558|14.395|13.261|38.633|open / tie / open / open|loss / loss / open / loss|
|portable|hashmap_lookup|4096|69.427|69.192|74.224|72.446|68.155|69.167|123.594|52.910|43.272|77.734|open / tie / open / open|loss / loss / loss / loss|
|portable|hashmap_remove|1024|11.582|11.382|15.038|14.566|15.958|16.040|30.049|5.015|5.347|21.632|open / tie / open / open|loss / loss / open / loss|
|portable|hashmap_remove|2048|31.023|29.453|39.096|37.496|40.918|40.857|70.664|12.184|13.272|43.235|open / tie / open / open|loss / loss / open / loss|
|portable|hashmap_remove|4096|88.626|85.029|103.961|101.644|105.608|104.295|161.512|35.703|42.752|86.603|open / tie / open / open|loss / loss / loss / loss|
|portable|hashset|1024|8.192|8.226|10.031|12.161|10.592|10.273|25.342|8.788|7.649|25.966|open / tie / open / open|loss / loss / open / loss|
|portable|hashset|2048|22.874|23.831|36.507|56.709|34.905|35.513|75.961|27.148|30.336|51.709|open / tie / open / open|win / loss / open / loss|
|portable|hashset|4096|99.037|99.944|115.431|132.302|112.225|113.260|175.089|102.129|99.095|104.770|open / tie / open / open|open / loss / open / loss|
|portable|treemap|512|35.741|34.986|34.999|51.664|50.531|50.160|48.813|60.494|61.907|18.500|open / tie / open / open|loss / loss / loss / loss|
|portable|treemap|1024|85.976|87.050|90.963|122.735|121.500|121.314|119.779|136.056|138.461|74.593|open / tie / open / open|loss / loss / loss / loss|
|portable|treemap|2048|201.309|202.106|203.080|272.690|269.252|268.332|266.365|292.039|296.620|166.066|open / tie / open / open|loss / loss / open / loss|
|portable|treeset|512|37.566|37.183|40.824|53.235|52.539|52.102|54.140|86.673|90.940|39.905|open / tie / open / open|win / loss / open / loss|
|portable|treeset|1024|92.655|93.299|100.098|126.573|124.332|123.726|129.076|195.675|205.334|95.680|open / tie / open / open|open / loss / open / loss|
|portable|treeset|2048|210.255|208.521|224.696|279.386|274.096|274.612|284.352|455.882|509.128|213.891|open / tie / open / open|open / loss / loss / loss|
|portable|deque|2048|7.108|7.064|10.024|10.478|11.206|11.443|20.557|2.514|2.417|4.885|open / tie / open / open|loss / loss / loss / loss|
|portable|deque|4096|14.575|14.583|22.191|22.007|23.559|23.358|41.243|5.026|4.798|9.751|open / tie / open / open|loss / loss / open / loss|
|portable|deque|8192|29.813|29.968|44.110|45.624|48.899|48.781|82.944|10.514|9.618|19.524|open / tie / open / open|loss / loss / open / loss|
|portable|binary_heap|1024|18.883|18.882|19.129|47.591|53.254|52.837|54.726|32.214|24.589|22.461|open / tie / open / open|win / tie / loss / loss|
|portable|binary_heap|2048|48.325|47.734|51.984|122.380|130.658|131.515|136.653|96.126|49.904|52.357|open / tie / open / open|open / tie / loss / loss|
|portable|binary_heap|4096|116.123|117.404|120.898|274.099|294.435|292.627|297.756|228.889|96.101|116.518|open / tie / open / open|loss / tie / open / loss|
|portable|sort_dedup|1024|4.441|4.433|17.619|27.324|28.913|28.369|21.010|33.036|34.700|9.016|open / tie / open / open|win / tie / open / open|
|portable|sort_dedup|2048|7.961|7.836|78.745|88.481|92.902|92.631|86.263|81.345|85.196|18.050|open / tie / open / open|win / tie / open / open|
|portable|sort_dedup|4096|15.439|15.218|192.248|194.532|203.758|206.494|216.512|180.998|189.779|38.467|open / tie / open / open|win / tie / loss / loss|
|portable|direct_call|32768|52.829|52.501|52.478|52.774|52.470|52.681|52.394|34.903|52.496|52.894|open / tie / open / open|loss / tie / loss / loss|
|portable|direct_call|65536|105.567|104.840|105.300|105.374|104.707|105.162|104.751|69.803|105.103|105.539|open / tie / open / open|loss / tie / loss / loss|
|portable|direct_call|131072|211.181|210.156|209.673|210.048|209.910|209.950|209.824|139.507|210.070|210.073|open / tie / open / open|loss / tie / loss / loss|
|portable|indirect_call|32768|52.430|52.604|52.449|52.502|52.560|52.486|52.537|34.978|52.503|52.582|open / tie / open / open|loss / tie / open / loss|
|portable|indirect_call|65536|104.986|105.191|104.875|105.245|105.177|104.970|105.526|70.315|104.917|105.686|open / tie / open / open|loss / tie / open / loss|
|portable|indirect_call|131072|210.543|210.675|210.450|210.373|210.026|211.268|210.533|139.882|209.989|210.310|open / tie / open / open|loss / tie / open / loss|
|portable|generic_trait|32768|35.243|35.023|35.024|35.019|34.947|35.229|35.020|43.590|35.043|35.030|open / tie / open / open|open / tie / open / open|
|portable|generic_trait|65536|70.095|70.224|70.083|70.083|70.468|70.591|70.642|87.700|70.105|70.643|open / tie / open / open|open / tie / loss / loss|
|portable|generic_trait|131072|141.203|140.404|140.874|140.738|140.050|140.575|141.130|174.965|140.517|140.692|open / tie / open / open|open / tie / loss / loss|
|portable|dynamic_trait|32768|43.616|44.076|43.683|43.676|43.917|43.904|43.656|43.667|43.705|43.671|open / tie / open / open|open / tie / open / open|
|portable|dynamic_trait|65536|88.192|87.663|87.553|87.474|87.436|87.374|87.337|87.592|87.307|87.355|open / tie / open / open|open / tie / loss / loss|
|portable|dynamic_trait|131072|174.657|174.383|175.444|174.368|174.719|174.396|174.378|174.577|174.973|174.376|open / tie / open / open|open / tie / open / open|
|portable|closure|32768|35.146|35.060|35.014|35.066|35.035|35.293|35.287|43.583|35.067|35.075|open / tie / open / open|open / tie / open / open|
|portable|closure|65536|70.031|70.097|70.036|69.986|69.935|70.207|70.061|87.168|70.033|70.036|open / tie / open / open|open / tie / open / open|
|portable|closure|131072|139.702|139.810|139.848|139.937|139.746|139.783|139.913|174.357|140.025|139.862|open / tie / open / open|open / tie / open / open|
|portable|iterator_fused|8192|8.785|8.766|8.780|8.765|8.763|8.774|8.752|8.462|7.687|7.964|open / tie / open / open|loss / tie / loss / loss|
|portable|iterator_fused|16384|17.540|17.479|17.481|17.528|17.401|17.477|17.554|17.011|15.319|15.945|open / tie / open / open|loss / tie / loss / loss|
|portable|iterator_fused|32768|35.059|35.087|34.978|35.121|34.998|35.057|35.050|34.250|30.686|31.916|open / tie / open / open|loss / tie / loss / loss|
|portable|iterator_stored|8192|13.719|13.689|13.722|13.703|13.701|13.665|13.671|8.452|7.672|11.496|open / tie / open / open|loss / tie / open / loss|
|portable|iterator_stored|16384|27.388|27.462|27.428|27.366|27.413|27.444|27.442|16.949|15.362|23.003|open / tie / open / open|loss / tie / open / loss|
|portable|iterator_stored|32768|54.820|54.810|54.887|54.649|55.111|54.755|54.945|34.072|30.785|46.001|open / tie / open / open|loss / tie / loss / loss|
|portable|enum_match|8192|16.571|16.542|16.560|16.577|16.536|16.549|16.498|12.256|14.352|14.697|open / tie / open / open|loss / tie / open / loss|
|portable|enum_match|16384|33.174|33.147|33.143|33.099|33.098|33.205|33.101|24.602|28.787|29.377|open / tie / open / open|loss / tie / loss / loss|
|portable|enum_match|32768|66.632|66.717|66.361|66.324|66.228|66.200|66.381|49.521|58.078|58.777|open / tie / open / open|loss / tie / loss / loss|
|portable|option_result|8192|11.371|11.378|11.439|11.100|10.695|10.734|10.645|8.880|16.732|16.793|open / tie / open / open|loss / tie / loss / loss|
|portable|option_result|16384|22.597|22.646|22.443|21.858|21.562|21.566|22.309|17.890|33.474|33.452|open / tie / open / open|loss / tie / open / loss|
|portable|option_result|32768|44.763|45.199|44.255|44.445|43.257|43.213|42.840|35.973|66.655|66.822|open / tie / open / open|loss / tie / open / loss|
|portable|box_drop|1024|18.855|19.098|17.929|18.901|18.540|18.565|22.544|13.300|13.206|17.874|open / tie / open / open|loss / tie / open / loss|
|portable|box_drop|2048|38.355|38.175|36.016|37.464|37.435|37.156|45.677|26.301|26.463|35.943|open / tie / open / open|loss / tie / loss / loss|
|portable|box_drop|4096|80.968|80.585|77.274|80.041|79.869|80.675|96.036|57.485|56.593|77.137|open / tie / open / open|loss / tie / open / loss|
|portable|string_build|1024|4.229|4.261|4.816|4.823|4.753|4.802|6.493|2.328|2.410|4.272|open / tie / open / open|loss / win / loss / loss|
|portable|string_build|2048|8.257|8.199|9.434|9.386|9.359|9.266|12.831|4.503|4.697|8.301|open / tie / open / open|loss / win / open / loss|
|portable|string_build|4096|16.017|16.083|18.487|18.674|18.330|18.360|25.221|8.790|9.272|16.357|open / tie / open / open|loss / win / open / loss|
|portable|string_find|1024|1.154|1.166|3.593|3.570|3.569|3.564|14.796|0.859|0.947|4.098|open / tie / open / open|loss / win / loss / loss|
|portable|string_find|2048|2.195|2.269|6.944|6.868|6.867|6.857|28.780|1.545|1.782|7.807|open / tie / open / open|loss / win / open / loss|
|portable|string_find|4096|4.125|4.230|13.849|13.596|13.443|13.437|56.962|2.938|3.379|15.401|open / tie / open / open|loss / win / open / loss|
|portable|string_split|1024|4.402|4.407|6.509|6.458|6.550|6.535|22.758|6.431|6.557|11.217|open / tie / open / open|win / loss / open / loss|
|portable|string_split|2048|8.529|8.483|12.663|12.493|12.577|12.572|44.122|12.630|12.951|22.124|open / tie / open / open|win / loss / loss / loss|
|portable|string_split|4096|16.788|16.848|24.750|24.634|24.830|24.764|88.698|25.472|25.617|44.257|open / tie / open / open|win / loss / loss / loss|
|portable|string_replace|1024|8.201|8.198|11.823|11.332|11.303|11.478|32.026|8.584|8.475|13.028|open / tie / open / open|win / loss / loss / loss|
|portable|string_replace|2048|16.162|16.162|23.271|22.113|22.155|22.253|62.824|16.515|16.659|25.802|open / tie / open / open|open / loss / open / loss|
|portable|string_replace|4096|31.778|31.823|45.813|54.649|55.435|54.711|136.382|33.486|33.216|51.518|open / tie / open / open|open / loss / loss / loss|
|portable|utf8_validate|1024|5.546|5.523|10.236|10.194|11.714|11.539|34.458|4.442|5.936|8.447|open / tie / open / open|loss / tie / open / loss|
|portable|utf8_validate|2048|10.835|10.773|20.382|20.255|22.879|23.014|68.959|8.815|11.762|16.885|open / tie / open / open|loss / tie / open / loss|
|portable|utf8_validate|4096|21.413|21.308|40.911|40.675|45.641|46.049|137.334|17.593|23.622|33.868|open / tie / open / open|loss / tie / loss / loss|
|portable|format_interpolate|256|2.061|2.057|10.685|11.933|11.338|11.608|11.982|13.477|13.058|12.371|open / tie / open / open|win / tie / loss / loss|
|portable|format_interpolate|512|4.090|4.120|21.242|23.585|23.062|23.198|24.169|26.940|26.295|24.605|open / tie / open / open|win / tie / open / open|
|portable|format_interpolate|1024|8.313|8.476|41.961|45.831|45.944|45.738|46.034|53.866|52.535|49.296|open / tie / open / open|win / tie / loss / loss|
|portable|integer_parse|2048|9.065|8.996|11.021|11.005|10.944|10.934|10.995|23.156|23.702|8.780|open / tie / open / open|loss / tie / loss / loss|
|portable|integer_parse|4096|17.765|17.825|21.919|21.997|21.977|22.072|21.860|45.889|47.967|17.555|open / tie / open / open|open / tie / open / open|
|portable|integer_parse|8192|35.048|35.031|43.691|43.766|43.905|43.921|43.883|91.197|94.758|34.902|open / tie / open / open|open / tie / loss / loss|
|portable|float_parse|256|2.583|2.600|2.849|15.868|16.176|16.318|17.769|10.699|11.082|2.937|open / tie / open / open|win / tie / open / open|
|portable|float_parse|512|5.156|5.199|5.755|31.823|32.532|32.471|35.555|21.619|21.918|5.869|open / tie / open / open|win / tie / open / open|
|portable|float_parse|1024|10.410|10.496|11.493|63.921|64.753|65.107|71.587|43.530|43.855|11.622|open / tie / open / open|win / tie / open / open|
|portable|json_roundtrip|128|3.177|3.156|10.445|23.196|24.739|24.667|28.681|7.616|8.025|4.112|open / tie / open / open|win / win / open / open|
|portable|json_roundtrip|256|6.385|6.417|20.093|45.780|48.883|48.836|57.054|15.192|15.671|7.811|open / tie / open / open|win / win / open / open|
|portable|json_roundtrip|512|12.077|12.136|39.095|89.639|94.465|94.688|111.579|29.577|30.511|15.285|open / tie / open / open|win / win / open / open|
|portable|csv_roundtrip|128|21.613|21.598|21.797|38.294|35.788|35.583|38.857|11.948|12.893|21.238|open / tie / open / open|loss / loss / open / loss|
|portable|csv_roundtrip|256|41.781|41.737|44.174|79.900|74.201|74.041|80.435|23.118|24.572|40.692|open / tie / open / open|loss / loss / open / loss|
|portable|csv_roundtrip|512|82.361|81.618|86.135|154.511|142.624|142.667|154.865|46.035|49.599|80.940|open / tie / open / open|loss / loss / open / loss|
|portable|thread_spawn_join|2|25.241|25.597|24.786|24.377|24.903|24.396|24.594|23.057|22.861|24.921|open / win / open / open|loss / loss / open / loss|
|portable|thread_spawn_join|4|54.640|50.734|51.920|53.897|49.151|52.310|52.689|46.398|46.911|55.766|open / win / open / open|open / loss / open / loss|
|portable|thread_spawn_join|8|97.073|100.184|99.423|98.081|96.473|95.817|99.168|89.031|88.614|100.733|open / win / open / open|open / loss / open / loss|
|portable|mutex|2048|56.880|59.291|60.170|57.842|58.895|58.924|60.498|11.773|11.212|40.512|open / tie / open / open|loss / loss / open / loss|
|portable|mutex|4096|137.424|144.199|143.951|134.214|143.512|139.998|142.893|26.990|27.168|102.262|open / tie / open / open|loss / loss / open / loss|
|portable|mutex|8192|297.958|287.957|302.617|262.283|290.767|292.201|295.127|52.390|58.294|199.640|open / tie / open / open|loss / loss / open / loss|
|portable|rwlock|1024|164.496|160.371|162.855|171.180|167.363|166.559|164.532|122.388|122.520|56.584|open / tie / open / open|loss / loss / open / loss|
|portable|rwlock|2048|199.081|175.457|176.321|180.433|226.114|226.283|189.101|129.073|135.665|69.340|open / tie / open / open|loss / loss / open / loss|
|portable|rwlock|4096|352.793|345.260|343.713|345.832|372.633|353.529|370.452|282.426|257.246|116.466|open / tie / open / open|loss / loss / open / loss|
|portable|atomic_two_threads|4096|100.203|187.213|137.709|157.977|153.171|134.013|156.619|110.719|130.665|98.155|win / tie / open / open|open / loss / open / loss|
|portable|atomic_two_threads|8192|177.357|317.411|342.488|403.651|393.079|337.852|361.218|238.930|264.519|176.831|win / tie / open / open|open / loss / open / loss|
|portable|atomic_two_threads|16384|354.265|822.297|808.727|820.788|709.207|754.702|799.291|539.647|501.162|360.442|win / tie / open / open|open / loss / open / loss|
|portable|bounded_channel|512|104.126|122.245|121.541|139.491|128.776|134.120|124.673|103.210|100.241|40.418|open / win / open / open|loss / loss / open / loss|
|portable|bounded_channel|1024|257.564|254.768|256.286|241.986|244.591|249.747|240.494|205.318|191.011|55.640|open / win / open / open|loss / loss / open / loss|
|portable|bounded_channel|2048|435.661|510.824|481.553|457.879|490.436|503.075|498.818|415.874|387.013|97.219|open / win / open / open|loss / loss / open / loss|
|portable|thread_pool|64|54.140|67.559|66.280|86.274|86.357|88.954|86.743|17.199|17.167|17.389|win / win / open / open|loss / loss / open / loss|
|portable|thread_pool|128|94.558|122.930|122.157|163.036|157.549|157.702|158.075|17.651|17.515|17.700|win / win / open / open|loss / loss / loss / loss|
|portable|thread_pool|256|174.649|221.385|228.273|292.246|294.272|295.614|302.047|17.051|16.774|18.519|win / win / open / open|loss / loss / loss / loss|
|portable|parallel_sum_1|65536|81.788|127.465|127.865|128.937|155.032|146.549|363.849|88.838|80.435|83.282|win / win / open / open|open / loss / open / loss|
|portable|parallel_sum_1|131072|143.928|236.701|241.875|236.510|284.926|288.188|648.149|151.906|144.054|154.271|win / win / open / open|open / loss / open / loss|
|portable|parallel_sum_1|262144|271.021|444.471|445.813|440.695|535.491|536.028|1218.534|298.154|290.558|300.449|win / win / open / open|open / loss / open / loss|
|portable|parallel_sum_2|65536|74.570|93.696|94.192|93.546|117.395|118.785|291.807|67.030|66.450|67.904|win / win / open / open|loss / loss / loss / loss|
|portable|parallel_sum_2|131072|125.714|159.029|157.629|160.818|205.608|205.551|577.241|123.999|121.721|120.909|win / win / open / open|open / loss / open / loss|
|portable|parallel_sum_2|262144|225.109|283.769|283.264|283.761|381.159|377.695|1096.816|224.555|206.271|210.779|win / win / open / open|loss / loss / open / loss|
|portable|parallel_sum_4|65536|92.390|114.856|110.954|108.059|136.762|135.604|315.322|72.962|71.667|73.123|win / win / open / open|loss / loss / open / loss|
|portable|parallel_sum_4|131072|142.677|169.419|173.709|170.507|218.508|222.245|590.253|116.762|116.815|119.358|win / win / open / open|loss / loss / open / loss|
|portable|parallel_sum_4|262144|228.536|273.681|283.910|278.729|383.743|380.729|1087.180|203.754|206.618|204.554|win / win / open / open|loss / loss / open / loss|
|portable|parallel_sort_2|2048|23.755|84.666|86.088|84.705|86.721|87.817|90.768|42.381|43.130|31.993|win / win / open / open|win / win / open / open|
|portable|parallel_sort_2|4096|29.139|144.657|146.025|144.360|148.273|147.966|157.370|71.792|72.945|47.146|win / win / open / open|win / win / open / open|
|portable|parallel_sort_2|8192|39.081|273.650|275.384|275.147|280.991|279.982|302.918|135.018|139.105|79.645|win / win / open / open|win / win / open / open|
|portable|async_spawn_yield|128|37.788|53.234|51.427|108.782|105.015|103.987|108.062|0.879|0.844|21.425|open / win / open / open|loss / loss / open / loss|
|portable|async_spawn_yield|256|69.512|98.627|101.463|208.543|215.392|214.123|206.447|1.711|1.774|42.444|open / win / open / open|loss / loss / open / loss|
|portable|async_spawn_yield|512|160.042|228.767|219.791|452.899|431.077|431.375|450.570|3.832|3.737|90.953|win / win / win / win|loss / loss / open / loss|
|portable|cancel_child|512|86.558|106.779|114.978|146.368|158.189|162.674|147.610|19.694|18.671|21.665|open / win / open / open|loss / loss / open / loss|
|portable|cancel_child|1024|116.426|154.269|150.550|220.815|223.927|226.494|233.950|14.549|17.417|22.804|open / win / win / open|loss / loss / open / loss|
|portable|cancel_child|2048|331.637|473.400|463.375|673.873|609.984|652.449|612.807|27.209|28.418|48.382|open / win / open / open|loss / loss / loss / loss|
|portable|buffered_lines|512|64.879|137.441|129.826|124.292|123.997|127.523|222.026|67.512|63.501|82.142|win / win / open / open|open / loss / open / loss|
|portable|buffered_lines|1024|79.814|195.305|190.471|194.754|184.868|188.763|365.967|82.961|78.285|98.113|win / win / open / open|open / loss / open / loss|
|portable|buffered_lines|2048|134.259|378.070|355.825|362.713|377.518|362.469|736.788|136.189|124.528|184.037|win / win / open / open|open / loss / open / loss|
|portable|file_roundtrip|32768|81.718|75.599|77.121|77.850|106.132|112.402|286.620|67.647|65.180|54.001|open / tie / open / open|loss / loss / open / loss|
|portable|file_roundtrip|65536|110.899|93.241|104.276|88.600|167.825|139.810|464.673|75.969|76.819|55.093|open / tie / open / open|open / loss / loss / loss|
|portable|file_roundtrip|131072|166.499|161.494|182.654|160.964|266.047|247.466|812.923|120.994|129.625|85.657|open / tie / open / open|loss / loss / loss / loss|
|portable|directory_roundtrip|4|124.659|124.641|124.823|121.935|115.559|128.419|117.750|120.114|115.643|124.505|open / tie / open / open|open / loss / open / loss|
|portable|directory_roundtrip|8|111.069|126.543|134.217|105.663|107.471|105.244|112.717|117.398|105.633|103.200|open / tie / open / open|open / loss / open / loss|
|portable|directory_roundtrip|16|211.666|208.253|205.096|214.672|204.784|212.920|207.739|204.582|203.566|212.278|open / tie / open / open|open / loss / open / loss|
|portable|tcp_echo|8|36.007|40.005|38.017|37.186|38.066|39.150|37.210|37.845|36.406|37.128|open / win / win / open|open / loss / loss / loss|
|portable|tcp_echo|16|107.445|100.517|102.899|106.879|105.042|108.408|109.356|100.524|102.171|104.414|open / win / win / open|open / loss / loss / loss|
|portable|tcp_echo|32|192.030|191.418|201.653|205.592|186.339|194.796|206.011|203.827|181.196|199.095|open / win / win / open|open / loss / loss / loss|
|portable|udp_echo|16|83.091|90.698|94.202|93.296|92.755|91.369|89.483|72.452|72.279|76.449|open / win / win / open|open / loss / loss / loss|
|portable|udp_echo|32|129.846|158.589|167.271|167.589|164.554|155.461|153.557|123.763|118.688|115.608|open / win / win / open|open / loss / loss / loss|
|portable|udp_echo|64|203.317|251.210|256.276|246.910|258.594|284.289|271.964|200.077|195.689|197.738|open / win / win / open|open / loss / loss / loss|
|portable|sqlite_insert_sum|64|105.219|106.132|109.172|114.643|108.296|119.018|108.216|115.600|110.162|109.821|open / tie / open / open|open / tie / open / open|
|portable|sqlite_insert_sum|128|109.566|108.817|108.046|109.010|108.924|110.478|109.373|109.371|111.941|109.767|open / tie / open / open|open / tie / loss / loss|
|portable|sqlite_insert_sum|256|186.066|184.816|188.709|182.027|182.985|183.662|188.118|183.207|185.614|181.953|open / tie / open / open|open / tie / loss / loss|
|portable|process_status|1|241.135|258.292|254.030|242.988|244.411|276.516|235.861|251.181|240.290|256.879|open / tie / open / open|open / loss / open / loss|
|portable|process_status|2|1051.207|1110.754|1147.784|1021.676|1010.453|1060.904|1152.927|1056.754|983.622|982.224|open / tie / open / open|open / loss / open / loss|
|portable|process_status|4|2321.697|2155.878|2110.640|2087.798|2136.732|2147.005|2175.105|1958.366|2309.370|2359.662|open / tie / open / open|open / loss / open / loss|
|portable|http_parse|32|31.326|29.110|35.187|56.652|53.955|54.956|140.632|7.998|8.891|13.668|open / tie / open / open|loss / loss / open / loss|
|portable|http_parse|64|55.765|51.394|62.556|95.291|97.796|96.102|263.311|14.413|15.672|24.783|open / tie / open / open|loss / loss / open / loss|
|portable|http_parse|128|107.492|111.595|125.996|195.025|222.119|200.024|525.923|33.058|32.775|49.380|open / tie / open / open|loss / loss / open / loss|
|portable|future_poll|512|8.121|12.706|13.234|191.375|185.449|188.833|193.582|1.056|1.580|32.662|open / win / open / open|loss / loss / open / loss|
|portable|future_poll|1024|10.796|19.643|19.009|293.979|303.041|320.568|335.443|1.662|2.790|52.650|open / win / open / open|loss / loss / loss / loss|
|portable|future_poll|2048|16.490|34.554|35.905|620.275|607.765|671.223|597.203|3.367|5.424|102.680|win / win / open / open|loss / loss / loss / loss|
|portable|mutex_two_threads|1024|149.654|158.564|150.252|147.596|158.087|155.064|146.798|105.044|102.512|84.505|open / tie / open / open|loss / loss / open / loss|
|portable|mutex_two_threads|2048|317.933|327.839|334.691|320.453|320.144|324.142|309.941|177.858|192.960|155.398|open / tie / open / open|loss / loss / open / loss|
|portable|mutex_two_threads|4096|659.867|662.878|675.115|698.515|637.718|678.489|647.649|356.143|387.788|271.017|open / tie / open / open|loss / loss / loss / loss|
|native|integer_mix|8192|13.103|13.163|12.940|13.098|12.969|13.177|13.158|13.156|13.044|13.134|open / tie / open / open|open / tie / open / open|
|native|integer_mix|16384|26.188|26.183|26.152|26.258|26.204|26.189|26.235|26.183|26.177|26.203|open / tie / open / open|open / tie / open / open|
|native|integer_mix|32768|52.716|52.709|52.710|52.484|52.737|52.685|52.628|52.742|52.809|52.652|open / tie / open / open|open / tie / open / open|
|native|float_recurrence|4096|9.758|9.771|9.765|9.797|9.769|9.798|9.764|9.777|9.779|9.789|open / tie / open / open|open / tie / open / open|
|native|float_recurrence|8192|19.662|19.664|19.700|19.732|19.719|19.706|19.608|19.616|19.663|19.644|open / tie / open / open|open / tie / open / open|
|native|float_recurrence|16384|39.326|39.311|39.340|39.305|39.325|39.319|39.324|39.411|39.340|39.308|open / tie / open / open|open / tie / open / open|
|native|vector_add|4096|4.108|4.103|4.122|4.099|8.926|8.869|31.342|6.609|4.679|4.686|open / tie / open / open|win / tie / open / open|
|native|vector_add|8192|8.913|8.912|8.868|8.938|18.239|18.105|63.015|13.236|9.700|9.693|open / tie / open / open|win / tie / open / open|
|native|vector_add|16384|17.562|17.589|17.606|17.547|35.992|35.982|125.659|26.297|19.167|19.103|open / tie / open / open|win / tie / open / open|
|native|dot_product|4096|3.552|3.556|3.556|3.565|8.233|8.219|30.735|6.043|4.029|4.040|open / tie / open / open|win / tie / open / open|
|native|dot_product|8192|7.258|7.249|7.248|7.248|16.411|16.399|61.266|11.607|8.032|8.032|open / tie / open / open|win / tie / open / open|
|native|dot_product|16384|14.498|14.527|14.475|14.542|32.728|32.831|122.117|23.887|16.035|16.126|open / tie / open / open|win / tie / open / open|
|native|matrix_multiply|16|1.463|1.432|1.481|1.465|3.471|3.499|5.093|1.984|1.498|2.205|open / tie / open / open|win / tie / open / open|
|native|matrix_multiply|32|9.680|9.671|9.676|9.664|28.012|27.929|37.803|14.489|9.807|18.310|open / tie / open / open|open / tie / open / open|
|native|matrix_multiply|64|81.631|82.059|81.745|81.612|216.575|215.540|262.132|113.626|81.463|139.582|open / tie / open / open|open / tie / open / open|
|native|integer_reduction|32768|3.329|3.352|3.335|3.338|17.665|17.706|17.454|15.813|4.831|5.003|open / tie / open / open|win / tie / open / open|
|native|integer_reduction|65536|6.937|6.889|6.799|6.710|36.139|35.446|34.984|31.701|9.469|9.832|open / tie / open / open|win / tie / open / open|
|native|integer_reduction|131072|13.483|13.414|13.434|13.524|74.094|72.051|69.809|63.318|19.044|19.555|open / tie / open / open|win / tie / open / open|
|native|midpoint_integral|8192|9.846|9.926|9.875|9.856|9.874|9.917|9.912|8.747|9.965|9.988|open / tie / open / open|loss / tie / open / loss|
|native|midpoint_integral|16384|19.863|19.839|19.743|19.910|19.831|19.933|20.000|17.481|19.964|19.939|open / tie / open / open|loss / tie / open / loss|
|native|midpoint_integral|32768|39.527|39.464|39.503|39.535|39.474|39.555|39.673|34.900|39.753|39.781|open / tie / open / open|loss / tie / open / loss|
|native|polynomial|8192|9.093|9.064|9.106|9.071|9.837|9.848|9.827|9.138|9.079|9.108|open / tie / open / open|open / tie / open / open|
|native|polynomial|16384|18.148|18.153|18.098|18.154|19.659|19.561|19.605|18.203|18.163|18.288|open / tie / open / open|open / tie / open / open|
|native|polynomial|32768|36.357|36.364|36.410|36.302|39.223|39.259|39.064|36.408|36.430|36.411|open / tie / open / open|open / tie / open / open|
|native|mandelbrot|16|7.944|7.988|7.967|7.972|7.954|7.972|7.938|7.819|7.974|7.924|open / tie / open / open|loss / tie / open / loss|
|native|mandelbrot|32|31.569|31.526|31.507|31.509|31.502|31.654|31.571|31.287|31.657|31.588|open / tie / open / open|open / tie / open / open|
|native|mandelbrot|64|128.478|128.309|128.899|128.799|128.207|127.962|127.811|128.460|127.959|127.591|open / tie / open / open|loss / tie / open / loss|
|native|harmonic_oscillator|4096|15.302|15.206|15.200|15.207|15.268|15.255|15.213|15.260|15.238|15.254|open / tie / open / open|open / tie / open / open|
|native|harmonic_oscillator|8192|30.534|30.541|30.586|30.537|30.566|30.488|30.484|30.483|30.546|30.589|open / tie / open / open|open / tie / open / open|
|native|harmonic_oscillator|16384|61.531|61.514|61.512|61.495|61.437|61.651|61.555|61.487|61.499|61.132|open / tie / open / open|open / tie / open / open|
|native|simd_u32x4|4096|12.455|12.450|12.459|12.503|12.505|12.461|12.510|12.413|12.491|12.494|open / tie / open / open|open / tie / open / open|
|native|simd_u32x4|8192|24.957|24.957|25.021|25.025|24.967|24.954|24.973|24.831|24.990|24.998|open / tie / open / open|open / tie / open / open|
|native|simd_u32x4|16384|50.401|50.356|50.384|50.335|50.259|50.426|50.463|49.942|50.123|50.205|open / tie / open / open|loss / tie / open / loss|
|native|heapsort|1024|30.294|30.824|30.086|30.248|37.662|38.376|34.063|32.431|19.815|19.790|open / tie / open / open|loss / tie / open / loss|
|native|heapsort|2048|97.112|96.657|96.641|96.198|104.821|105.311|104.124|93.835|46.034|46.694|open / tie / open / open|loss / tie / open / loss|
|native|heapsort|4096|228.316|227.820|228.143|228.958|235.575|234.476|245.026|225.311|106.388|106.686|open / tie / open / open|loss / tie / open / loss|
|native|binary_search|4096|1.189|1.184|1.188|1.184|2.927|2.918|13.958|1.242|1.078|1.211|open / tie / open / open|loss / tie / open / loss|
|native|binary_search|8192|2.336|2.348|2.350|2.349|6.587|6.565|27.149|2.406|2.201|2.382|open / tie / open / open|loss / tie / open / loss|
|native|binary_search|16384|3.978|4.002|3.990|3.988|12.948|12.954|53.996|4.128|3.840|4.007|open / tie / open / open|loss / tie / open / loss|
|native|linear_search|1024|14.111|14.052|14.068|14.080|20.946|20.935|23.849|6.654|14.097|14.029|open / tie / open / open|loss / tie / open / loss|
|native|linear_search|2048|27.258|27.271|27.278|27.264|41.130|41.116|46.618|11.838|27.269|27.234|open / tie / open / open|loss / tie / open / loss|
|native|linear_search|4096|56.148|56.031|56.049|55.967|85.108|85.115|96.182|23.382|55.996|56.078|open / tie / open / open|loss / tie / open / loss|
|native|breadth_first|2048|8.323|8.320|8.336|8.307|9.854|9.968|23.309|12.067|7.541|7.645|open / tie / open / open|loss / tie / open / loss|
|native|breadth_first|4096|18.402|18.526|18.893|18.262|24.617|24.858|55.108|24.657|17.236|15.982|open / tie / open / open|loss / tie / open / loss|
|native|breadth_first|8192|52.383|52.096|52.014|51.937|68.316|68.573|119.427|53.111|54.281|44.533|open / tie / open / open|loss / tie / open / loss|
|native|shortest_path_dag|4096|10.576|10.532|10.559|10.563|12.328|12.323|21.190|7.350|8.056|9.186|open / tie / open / open|loss / tie / open / loss|
|native|shortest_path_dag|8192|21.223|21.132|21.224|21.115|24.658|24.590|42.462|14.655|16.148|18.964|open / tie / open / open|loss / tie / open / loss|
|native|shortest_path_dag|16384|42.269|42.239|42.458|42.397|49.242|49.224|84.894|29.273|32.171|37.963|open / tie / open / open|loss / tie / open / loss|
|native|tree_depth_first|4096|13.854|13.849|13.892|13.815|16.135|16.175|28.221|5.532|9.814|8.105|open / tie / open / open|loss / tie / open / loss|
|native|tree_depth_first|8192|28.525|28.181|28.294|28.247|32.720|32.949|56.952|11.719|20.663|17.480|open / tie / open / open|loss / tie / loss / loss|
|native|tree_depth_first|16384|55.968|56.171|56.138|56.781|64.257|65.267|111.925|22.791|38.605|32.485|open / tie / open / open|loss / tie / open / loss|
|native|substring_scan|8192|11.903|11.781|11.794|11.804|13.210|13.221|33.804|5.667|5.598|3.499|open / tie / open / open|loss / tie / open / loss|
|native|substring_scan|16384|23.612|23.551|23.417|23.590|26.220|26.145|67.568|10.950|10.858|7.091|open / tie / open / open|loss / tie / open / loss|
|native|substring_scan|32768|47.093|47.094|46.929|47.256|52.510|52.646|134.808|21.785|22.004|14.267|open / tie / open / open|loss / tie / open / loss|
|native|levenshtein|64|5.143|5.135|5.134|5.116|9.218|9.222|9.730|6.265|2.821|3.485|open / tie / open / open|loss / tie / open / loss|
|native|levenshtein|128|20.192|20.205|20.209|20.199|37.078|37.059|38.079|25.834|11.242|13.793|open / tie / open / open|loss / tie / open / loss|
|native|levenshtein|256|78.929|79.171|78.889|79.052|147.910|148.310|150.449|105.210|73.873|59.406|open / tie / open / open|loss / tie / open / loss|
|native|stable_filter|8192|8.892|8.957|8.907|8.842|31.081|31.118|51.855|8.958|5.443|5.441|open / tie / open / open|loss / tie / open / loss|
|native|stable_filter|16384|18.421|18.411|18.552|18.422|62.929|62.534|103.246|17.554|11.477|11.485|open / tie / open / open|loss / tie / open / loss|
|native|stable_filter|32768|36.861|36.740|36.845|36.930|125.463|126.279|205.320|35.106|22.844|22.694|open / tie / open / open|loss / tie / open / loss|
|native|allocate_32b|1024|6.245|6.253|6.256|6.253|6.334|6.306|14.075|5.345|5.306|7.504|open / tie / open / open|loss / tie / open / loss|
|native|allocate_32b|2048|12.353|12.275|12.319|12.266|12.654|12.712|28.572|10.698|10.704|15.013|open / tie / open / open|loss / tie / open / loss|
|native|allocate_32b|4096|24.524|24.515|24.386|24.529|25.425|25.310|56.154|21.455|21.356|30.036|open / tie / open / open|loss / tie / open / loss|
|native|allocate_256kib|512|9.565|9.617|9.462|9.560|8.836|8.893|11.879|8.165|8.119|9.088|open / tie / open / open|loss / tie / open / loss|
|native|allocate_256kib|1024|18.883|19.134|18.993|19.413|17.963|17.690|24.050|16.058|16.317|18.480|open / tie / open / open|loss / tie / open / loss|
|native|allocate_256kib|2048|37.812|37.881|37.825|37.872|35.655|35.760|47.924|32.860|33.287|37.179|open / tie / open / open|loss / tie / open / loss|
|native|byte_reallocation|16384|15.504|15.502|15.496|15.523|15.624|15.510|62.091|9.592|7.780|9.953|open / tie / open / open|loss / tie / open / loss|
|native|byte_reallocation|32768|30.821|30.797|30.831|30.826|30.782|30.805|124.552|18.961|15.437|19.887|open / tie / open / open|loss / tie / open / loss|
|native|byte_reallocation|65536|61.436|61.416|61.385|61.457|61.571|61.400|251.247|37.841|30.735|44.214|open / tie / open / open|loss / tie / open / loss|
|native|arena_slots|1024|15.943|15.957|15.884|16.008|15.901|15.938|16.099|3.216|1.526|1.671|open / tie / open / open|loss / loss / open / loss|
|native|arena_slots|2048|31.789|31.879|31.886|31.965|31.795|31.729|31.938|6.432|3.035|3.320|open / tie / open / open|loss / loss / open / loss|
|native|arena_slots|4096|63.519|63.658|63.587|63.682|63.396|63.716|63.521|12.908|6.327|8.349|open / tie / open / open|loss / loss / open / loss|
|native|memory_copy|65536|11.186|11.139|11.180|11.143|11.143|11.169|11.187|11.369|11.521|11.417|open / tie / open / open|open / loss / open / loss|
|native|memory_copy|131072|21.935|21.873|21.814|21.787|21.888|21.877|21.948|22.410|22.446|22.580|open / tie / open / open|open / loss / open / loss|
|native|memory_copy|262144|132.605|131.315|134.155|131.743|132.812|132.123|133.023|132.398|131.776|132.832|open / tie / open / open|open / loss / open / loss|
|native|memory_fill|65536|8.578|8.578|8.593|8.535|8.584|8.579|8.590|8.613|8.555|8.587|open / tie / open / open|open / loss / open / loss|
|native|memory_fill|131072|17.038|16.990|17.019|16.996|17.005|17.005|17.012|17.007|17.036|17.041|open / tie / open / open|open / loss / open / loss|
|native|memory_fill|262144|33.893|33.907|33.885|33.838|33.842|33.906|33.908|33.972|33.900|34.053|open / tie / open / open|open / loss / open / loss|
|native|sequential_read|4096|48.279|48.158|48.058|47.789|48.890|48.817|58.075|16.314|28.269|27.549|open / tie / open / open|loss / tie / open / loss|
|native|sequential_read|8192|96.664|95.862|95.167|97.135|98.429|98.530|116.582|33.183|54.856|55.235|open / tie / open / open|loss / tie / open / loss|
|native|sequential_read|16384|187.734|188.425|188.691|187.604|195.480|195.769|232.089|66.213|108.930|108.923|open / tie / open / open|loss / tie / open / loss|
|native|random_read|4096|58.569|58.675|58.196|59.118|57.842|58.080|69.235|29.488|39.295|34.299|open / tie / open / open|loss / tie / open / loss|
|native|random_read|8192|115.709|116.721|120.356|119.512|116.509|115.648|135.023|62.628|75.880|85.258|open / tie / open / open|loss / tie / open / loss|
|native|random_read|16384|226.678|223.244|223.306|222.254|231.065|230.603|267.863|138.378|154.747|165.475|open / tie / open / open|loss / tie / open / loss|
|native|pointer_chase|2048|49.508|49.563|49.513|49.658|50.595|50.480|55.496|49.508|49.634|49.677|open / tie / open / open|open / tie / open / open|
|native|pointer_chase|4096|98.969|98.968|99.126|99.018|100.746|100.823|111.035|99.518|99.551|98.974|open / tie / open / open|open / tie / open / open|
|native|pointer_chase|8192|303.528|303.512|303.235|303.501|307.141|306.493|321.610|301.544|300.706|301.393|open / tie / open / open|open / tie / open / open|
|native|stack_histogram|16384|8.809|8.792|8.859|8.806|8.798|8.805|8.819|6.998|5.341|5.074|open / tie / open / open|loss / tie / open / loss|
|native|stack_histogram|32768|17.524|17.532|17.490|17.531|17.541|17.525|17.412|13.871|10.112|10.059|open / tie / open / open|loss / tie / open / loss|
|native|stack_histogram|65536|35.001|35.027|35.016|35.049|35.015|34.802|34.928|27.567|20.502|20.558|open / tie / open / open|loss / tie / open / loss|
|native|heap_churn|512|7.287|7.262|7.273|7.268|8.793|8.756|17.146|5.107|5.160|7.931|open / tie / open / open|loss / loss / open / loss|
|native|heap_churn|1024|32.933|33.035|32.927|32.790|35.445|35.514|50.077|27.467|28.078|32.653|open / tie / open / open|loss / loss / open / loss|
|native|heap_churn|2048|70.956|70.739|71.143|70.939|74.802|74.668|101.335|60.600|61.616|70.732|open / tie / open / open|loss / loss / open / loss|
|native|linear_search_miss|1024|18.436|18.426|18.393|18.397|27.463|27.496|30.406|8.435|18.403|18.342|open / tie / open / open|loss / tie / open / loss|
|native|linear_search_miss|2048|35.971|35.966|35.940|35.973|54.528|54.419|59.885|15.217|36.061|35.987|open / tie / open / open|loss / tie / open / loss|
|native|linear_search_miss|4096|71.201|71.150|71.230|71.144|108.084|107.880|118.809|29.197|71.785|71.253|open / tie / open / open|loss / tie / open / loss|
|native|matrix_transposed|16|1.546|1.533|1.538|1.542|1.728|1.728|3.136|1.443|1.273|1.267|open / tie / open / open|loss / tie / open / loss|
|native|matrix_transposed|32|9.533|9.606|9.574|9.534|10.726|10.701|16.282|10.268|9.362|9.385|open / tie / open / open|open / tie / open / open|
|native|matrix_transposed|64|84.933|84.879|85.412|84.874|90.153|89.937|112.241|79.202|83.985|83.616|open / tie / open / open|loss / tie / open / loss|
|native|vec_growth|8192|9.481|9.463|9.536|9.509|10.370|10.355|31.003|7.755|7.913|7.838|open / tie / open / open|loss / tie / loss / loss|
|native|vec_growth|16384|18.803|18.774|18.891|18.867|20.593|20.579|61.718|15.437|15.237|15.608|open / tie / open / open|loss / tie / open / loss|
|native|vec_growth|32768|37.448|37.334|37.576|38.166|41.228|41.288|123.315|30.225|30.189|30.221|open / tie / open / open|loss / tie / open / loss|
|native|vec_borrowed|8192|9.278|9.279|9.281|9.338|10.319|10.226|30.665|7.767|7.682|7.595|open / tie / open / open|loss / tie / loss / loss|
|native|vec_borrowed|16384|18.451|18.549|18.673|18.692|20.519|20.581|61.487|15.495|15.225|15.174|open / tie / open / open|loss / tie / open / loss|
|native|vec_borrowed|32768|36.756|36.759|37.843|37.566|40.808|40.880|123.493|29.803|30.134|29.880|open / tie / open / open|loss / tie / open / loss|
|native|vec_owned|8192|9.212|9.231|9.285|9.312|10.260|10.222|30.752|7.626|7.595|7.951|open / tie / open / open|loss / tie / loss / loss|
|native|vec_owned|16384|18.493|18.463|18.615|18.642|20.455|20.434|61.229|15.085|15.071|15.247|open / tie / open / open|loss / tie / open / loss|
|native|vec_owned|32768|36.732|36.856|37.625|37.779|40.839|41.129|122.429|29.827|30.263|30.042|open / tie / open / open|loss / tie / open / loss|
|native|hashmap_lookup|1024|8.641|8.613|12.027|11.561|11.732|11.647|25.236|5.138|5.295|18.804|open / tie / open / open|loss / loss / open / loss|
|native|hashmap_lookup|2048|21.206|21.502|33.048|28.670|28.063|28.266|58.494|12.617|13.970|38.224|open / tie / open / open|loss / loss / open / loss|
|native|hashmap_lookup|4096|56.957|58.402|80.397|73.524|71.668|72.726|126.917|37.024|49.872|77.284|open / tie / open / open|loss / loss / loss / loss|
|native|hashmap_remove|1024|11.948|11.947|16.052|14.548|16.128|16.053|28.829|5.086|5.345|21.280|open / tie / open / open|loss / loss / loss / loss|
|native|hashmap_remove|2048|32.494|31.665|47.339|38.273|46.705|46.640|65.708|14.380|12.547|42.963|open / tie / open / open|loss / loss / open / loss|
|native|hashmap_remove|4096|89.588|89.415|114.108|100.452|116.540|116.177|152.943|52.267|36.540|86.149|open / tie / open / open|loss / loss / loss / loss|
|native|hashset|1024|9.271|9.146|10.425|9.630|9.787|9.858|24.976|8.203|8.220|25.435|open / tie / open / open|loss / loss / open / loss|
|native|hashset|2048|48.862|47.741|46.833|27.525|34.000|33.776|61.861|36.840|22.604|51.216|open / tie / open / open|loss / loss / open / loss|
|native|hashset|4096|122.354|121.515|121.684|105.762|106.562|109.027|161.213|104.586|93.055|103.116|open / tie / open / open|loss / loss / open / loss|
|native|treemap|512|37.068|37.064|39.940|47.567|47.754|47.347|53.008|60.570|61.944|24.194|open / tie / open / open|loss / loss / loss / loss|
|native|treemap|1024|92.516|91.099|95.020|114.170|115.460|115.704|125.799|134.906|138.275|72.044|open / tie / open / open|loss / loss / loss / loss|
|native|treemap|2048|203.898|204.037|211.121|260.474|267.718|265.974|277.416|289.493|298.351|159.427|open / tie / open / open|loss / loss / open / loss|
|native|treeset|512|43.418|43.303|39.251|49.047|52.419|52.545|54.254|88.447|89.349|29.918|open / tie / open / open|loss / loss / loss / loss|
|native|treeset|1024|102.211|103.284|94.766|119.357|124.816|125.062|129.138|194.967|201.225|87.778|open / tie / open / open|loss / loss / loss / loss|
|native|treeset|2048|220.602|224.697|208.320|266.437|276.327|276.424|289.082|457.992|506.149|210.940|open / tie / open / open|loss / loss / loss / loss|
|native|deque|2048|7.049|7.050|10.192|10.139|10.744|10.685|20.505|2.508|2.261|5.094|open / tie / open / open|loss / loss / open / loss|
|native|deque|4096|14.693|14.527|22.616|21.713|22.294|22.451|41.426|4.970|4.496|10.234|open / tie / open / open|loss / loss / loss / loss|
|native|deque|8192|29.829|29.730|44.460|44.737|46.259|46.400|81.667|9.960|9.010|20.434|open / tie / open / open|loss / loss / loss / loss|
|native|binary_heap|1024|18.293|18.651|18.165|47.315|54.946|55.618|54.146|28.704|24.041|21.223|open / tie / open / open|win / tie / loss / loss|
|native|binary_heap|2048|47.329|48.482|46.197|121.061|134.179|133.597|132.894|96.263|50.005|49.584|open / tie / open / open|open / tie / open / open|
|native|binary_heap|4096|115.401|117.441|118.119|269.802|295.048|296.439|297.693|223.770|96.366|112.816|open / tie / open / open|loss / tie / open / loss|
|native|sort_dedup|1024|3.992|4.000|24.550|17.353|18.990|18.581|21.714|33.179|34.357|8.891|open / tie / open / open|win / tie / open / open|
|native|sort_dedup|2048|7.055|7.169|85.737|80.467|83.314|86.341|92.934|80.637|84.399|17.443|open / tie / open / open|win / tie / open / open|
|native|sort_dedup|4096|13.444|13.250|194.405|194.354|207.238|204.537|209.243|179.062|188.323|37.542|open / tie / open / open|win / tie / open / open|
|native|direct_call|32768|52.551|52.487|52.475|52.479|52.472|52.559|52.558|35.096|52.556|52.528|open / tie / open / open|loss / tie / open / loss|
|native|direct_call|65536|105.388|104.740|104.773|104.824|105.152|104.744|104.833|69.790|104.752|104.895|open / tie / open / open|loss / tie / loss / loss|
|native|direct_call|131072|209.926|209.960|209.761|209.491|209.709|209.935|210.069|139.265|209.938|209.391|open / tie / open / open|loss / tie / open / loss|
|native|indirect_call|32768|52.482|52.528|52.572|52.518|52.499|52.522|52.477|43.644|52.496|52.577|open / tie / open / open|loss / tie / loss / loss|
|native|indirect_call|65536|105.237|105.099|104.931|105.278|105.393|105.127|105.215|87.197|104.933|105.003|open / tie / open / open|loss / tie / loss / loss|
|native|indirect_call|131072|210.359|210.072|210.388|210.384|209.704|209.792|209.617|175.180|210.306|210.045|open / tie / open / open|loss / tie / open / loss|
|native|generic_trait|32768|35.030|34.976|34.947|35.005|35.016|34.998|35.011|43.582|34.998|35.160|open / tie / open / open|open / tie / loss / loss|
|native|generic_trait|65536|70.133|69.994|69.946|69.992|69.987|69.891|69.970|87.452|69.956|70.275|open / tie / open / open|open / tie / loss / loss|
|native|generic_trait|131072|140.410|140.156|140.572|140.026|139.817|139.944|140.035|174.360|139.623|140.536|open / tie / open / open|open / tie / open / open|
|native|dynamic_trait|32768|43.628|43.722|43.611|43.626|43.696|43.589|43.648|43.631|43.579|43.776|open / tie / open / open|open / tie / loss / loss|
|native|dynamic_trait|65536|87.183|87.188|87.340|87.199|87.220|87.182|87.206|87.174|87.395|87.523|open / tie / open / open|open / tie / open / open|
|native|dynamic_trait|131072|174.486|174.365|175.495|174.957|174.361|174.375|174.586|174.360|174.368|174.832|open / tie / open / open|open / tie / open / open|
|native|closure|32768|34.959|35.055|35.142|34.998|35.013|34.960|34.997|43.678|35.024|35.239|open / tie / open / open|open / tie / open / open|
|native|closure|65536|70.051|69.992|69.981|70.026|69.887|70.079|70.041|87.168|69.920|70.284|open / tie / open / open|open / tie / open / open|
|native|closure|131072|139.879|139.734|140.250|139.862|140.331|140.045|140.415|174.354|139.640|140.235|open / tie / open / open|open / tie / open / open|
|native|iterator_fused|8192|8.779|8.843|8.779|8.779|8.830|8.784|8.772|8.496|8.993|8.023|open / tie / open / open|loss / tie / loss / loss|
|native|iterator_fused|16384|17.600|17.530|17.555|17.533|17.579|17.561|17.536|16.997|17.035|16.061|open / tie / open / open|loss / tie / open / loss|
|native|iterator_fused|32768|35.133|35.107|35.245|35.153|35.094|35.044|35.064|34.173|33.422|32.058|open / tie / open / open|loss / tie / loss / loss|
|native|iterator_stored|8192|13.599|13.617|13.586|13.613|13.621|13.612|13.635|8.473|8.445|183.557|open / tie / open / open|loss / tie / open / loss|
|native|iterator_stored|16384|27.388|27.159|27.178|27.188|27.269|27.213|27.167|17.045|17.452|366.171|open / tie / open / open|loss / tie / open / loss|
|native|iterator_stored|32768|54.401|54.359|54.337|54.490|54.340|54.426|54.402|34.343|33.160|731.168|open / tie / open / open|loss / tie / open / loss|
|native|enum_match|8192|15.987|16.015|16.034|16.009|15.926|16.059|15.967|12.217|13.765|16.615|open / tie / open / open|loss / tie / open / loss|
|native|enum_match|16384|31.921|32.004|31.996|31.939|31.919|31.983|31.941|24.834|27.789|33.182|open / tie / open / open|loss / tie / open / loss|
|native|enum_match|32768|64.027|64.164|64.143|64.288|64.205|64.087|64.429|49.326|56.030|66.144|open / tie / open / open|loss / tie / open / loss|
|native|option_result|8192|11.120|11.029|11.422|11.193|12.029|11.937|10.581|8.937|9.531|9.422|open / tie / open / open|loss / tie / loss / loss|
|native|option_result|16384|22.299|22.502|22.737|22.482|23.703|23.708|22.087|18.244|19.240|18.831|open / tie / open / open|loss / tie / open / loss|
|native|option_result|32768|45.071|45.382|45.559|46.076|47.432|47.792|42.619|36.410|37.001|36.211|open / tie / open / open|loss / tie / open / loss|
|native|box_drop|1024|19.299|19.026|19.051|18.733|18.876|18.786|23.782|13.162|13.048|18.307|open / tie / open / open|loss / tie / open / loss|
|native|box_drop|2048|38.549|37.952|38.224|37.236|37.863|37.771|47.759|26.441|26.335|37.223|open / tie / open / open|loss / tie / open / loss|
|native|box_drop|4096|81.479|80.242|79.660|78.663|80.041|80.558|99.782|56.316|55.548|78.243|open / tie / open / open|loss / tie / loss / loss|
|native|string_build|1024|4.093|4.114|5.106|4.819|4.875|4.849|6.502|2.615|1.986|3.959|open / tie / open / open|loss / win / open / loss|
|native|string_build|2048|8.155|8.221|9.840|9.374|9.487|9.499|12.808|5.109|3.856|7.556|open / tie / open / open|loss / win / open / loss|
|native|string_build|4096|16.002|15.962|19.007|18.564|18.637|18.645|25.591|9.694|7.553|15.041|open / tie / open / open|loss / win / loss / loss|
|native|string_find|1024|1.126|1.118|3.556|3.563|3.597|3.600|16.338|0.933|0.950|4.099|open / tie / open / open|loss / win / open / loss|
|native|string_find|2048|2.193|2.109|6.857|6.876|6.901|6.891|32.289|1.633|1.773|8.027|open / tie / open / open|loss / win / open / loss|
|native|string_find|4096|4.110|4.085|13.430|13.460|13.442|13.458|64.007|3.120|3.375|15.800|open / tie / open / open|loss / win / open / loss|
|native|string_split|1024|4.397|4.397|6.484|6.501|6.569|6.525|21.901|6.455|6.732|11.942|open / tie / open / open|win / loss / open / loss|
|native|string_split|2048|8.475|8.489|12.488|12.612|12.655|12.592|43.457|12.652|13.339|23.106|open / tie / open / open|win / loss / loss / loss|
|native|string_split|4096|16.639|16.755|24.542|24.610|24.748|24.630|85.997|26.067|26.106|45.354|open / tie / open / open|win / loss / loss / loss|
|native|string_replace|1024|8.283|8.282|11.442|11.230|11.372|11.422|31.530|8.884|7.989|12.437|open / tie / open / open|open / loss / loss / loss|
|native|string_replace|2048|16.144|15.950|22.542|22.113|22.315|22.306|62.300|17.275|15.492|26.487|open / tie / open / open|open / loss / open / loss|
|native|string_replace|4096|31.848|31.563|44.372|53.113|54.092|54.740|133.681|33.828|30.739|49.169|open / tie / open / open|open / loss / open / loss|
|native|utf8_validate|1024|5.293|5.300|10.284|10.212|11.242|11.399|39.966|4.968|5.532|8.187|open / tie / open / open|open / tie / open / open|
|native|utf8_validate|2048|10.570|10.458|20.358|20.402|22.698|22.713|79.278|9.233|11.181|16.032|open / tie / open / open|loss / tie / open / loss|
|native|utf8_validate|4096|21.035|20.946|40.536|40.712|44.844|44.803|156.446|18.270|21.657|33.164|open / tie / open / open|loss / tie / open / loss|
|native|format_interpolate|256|2.015|2.027|9.849|12.107|11.438|11.586|11.557|13.433|13.427|12.855|open / tie / open / open|win / tie / loss / loss|
|native|format_interpolate|512|4.056|4.039|19.218|24.361|23.220|23.094|23.054|26.841|27.661|25.230|open / tie / open / open|win / tie / open / open|
|native|format_interpolate|1024|8.184|8.378|38.660|47.250|45.270|45.285|45.211|54.920|52.586|49.725|open / tie / open / open|win / tie / open / open|
|native|integer_parse|2048|7.127|7.125|11.175|11.134|11.122|11.126|11.135|22.511|23.106|9.236|open / tie / open / open|win / tie / open / open|
|native|integer_parse|4096|14.250|14.275|22.446|22.302|22.314|22.241|22.346|44.964|45.843|18.406|open / tie / open / open|win / tie / loss / loss|
|native|integer_parse|8192|28.395|28.497|44.617|44.536|44.583|44.478|44.604|90.410|91.578|36.998|open / tie / open / open|win / tie / open / open|
|native|float_parse|256|2.566|2.566|2.806|15.665|15.954|15.908|17.452|10.695|10.757|2.941|open / tie / open / open|win / tie / loss / loss|
|native|float_parse|512|5.093|5.102|5.646|31.240|31.631|31.795|34.734|21.285|21.315|5.836|open / tie / open / open|win / tie / open / open|
|native|float_parse|1024|10.251|10.250|11.306|62.431|63.316|62.994|69.584|43.068|43.058|11.623|open / tie / open / open|win / tie / loss / loss|
|native|json_roundtrip|128|3.148|3.095|10.741|23.328|24.619|24.742|28.943|7.737|8.028|4.277|open / tie / open / open|win / win / open / open|
|native|json_roundtrip|256|6.127|6.166|20.768|46.117|48.663|48.744|57.170|15.289|15.586|8.578|open / tie / open / open|win / win / open / open|
|native|json_roundtrip|512|11.795|11.818|40.235|89.137|95.311|95.647|112.918|30.503|30.773|16.581|open / tie / open / open|win / win / open / open|
|native|csv_roundtrip|128|21.668|21.685|21.809|36.866|38.062|37.890|38.111|12.305|13.087|21.326|open / tie / open / open|loss / loss / open / loss|
|native|csv_roundtrip|256|42.029|42.432|44.764|77.004|79.388|79.176|79.490|23.627|24.854|40.105|open / tie / open / open|loss / loss / open / loss|
|native|csv_roundtrip|512|81.648|81.729|87.099|147.779|151.584|152.059|152.451|47.360|48.940|76.569|open / tie / open / open|loss / loss / open / loss|
|native|thread_spawn_join|2|25.095|24.059|24.144|23.756|24.405|24.933|24.801|22.719|23.344|25.080|open / win / open / open|open / loss / open / loss|
|native|thread_spawn_join|4|46.803|48.715|47.084|48.630|47.900|46.614|47.822|44.345|44.515|50.176|open / win / open / open|open / loss / open / loss|
|native|thread_spawn_join|8|102.242|95.228|101.597|104.259|100.712|95.091|99.896|92.158|89.667|110.213|open / win / open / open|open / loss / open / loss|
|native|mutex|2048|37.315|34.451|34.386|34.331|37.047|34.412|34.426|6.627|6.818|24.330|open / tie / open / open|loss / loss / open / loss|
|native|mutex|4096|67.616|67.531|67.507|67.525|67.516|67.544|67.516|13.087|13.133|47.397|open / tie / open / open|loss / loss / loss / loss|
|native|mutex|8192|182.623|180.529|181.746|174.981|201.199|181.429|198.376|36.576|37.790|124.540|open / tie / open / open|loss / loss / open / loss|
|native|rwlock|1024|168.787|172.854|168.745|162.130|164.329|145.187|159.142|119.195|125.069|53.992|open / tie / open / open|loss / loss / open / loss|
|native|rwlock|2048|318.005|328.378|320.237|324.494|337.798|333.478|337.629|239.722|249.323|113.903|open / tie / open / open|loss / loss / open / loss|
|native|rwlock|4096|341.206|338.027|347.281|340.902|337.642|367.515|355.414|254.780|260.022|113.867|open / tie / open / open|loss / loss / open / loss|
|native|atomic_two_threads|4096|106.772|211.601|177.138|214.158|201.780|206.224|187.038|150.552|147.329|102.816|win / tie / open / open|open / loss / open / loss|
|native|atomic_two_threads|8192|200.986|385.166|410.317|411.925|395.473|376.105|398.658|287.420|277.983|198.462|win / tie / open / open|open / loss / open / loss|
|native|atomic_two_threads|16384|394.868|812.178|813.916|770.645|758.864|703.976|783.025|568.770|528.545|396.725|win / tie / open / open|open / loss / open / loss|
|native|bounded_channel|512|110.967|118.039|127.436|125.235|119.011|126.651|117.326|102.712|95.586|40.269|open / win / open / open|loss / loss / loss / loss|
|native|bounded_channel|1024|213.997|261.987|243.299|248.236|257.543|244.233|248.033|207.779|193.512|58.722|open / win / open / open|loss / loss / open / loss|
|native|bounded_channel|2048|531.477|538.723|533.212|462.973|567.391|528.447|542.170|388.971|387.347|106.909|open / win / open / open|loss / loss / open / loss|
|native|thread_pool|64|53.643|66.183|68.639|87.540|89.354|86.349|87.466|17.442|17.168|17.141|win / win / open / open|loss / loss / open / loss|
|native|thread_pool|128|95.712|123.622|123.250|153.186|157.907|155.045|156.459|17.187|17.011|17.483|win / win / open / open|loss / loss / open / loss|
|native|thread_pool|256|170.053|236.303|237.673|298.665|299.756|294.918|291.008|17.169|17.208|19.172|win / win / open / open|loss / loss / open / loss|
|native|parallel_sum_1|65536|99.410|146.374|140.980|145.296|159.070|150.238|354.104|78.714|90.086|91.789|win / win / open / open|open / loss / open / loss|
|native|parallel_sum_1|131072|175.333|267.776|262.962|274.251|287.793|295.732|692.951|165.915|171.868|188.506|win / win / open / open|open / loss / open / loss|
|native|parallel_sum_1|262144|314.621|519.416|502.365|498.312|529.980|529.068|1233.202|289.362|312.396|310.067|win / win / open / open|open / loss / loss / loss|
|native|parallel_sum_2|65536|84.513|105.697|103.589|104.636|114.874|114.984|290.973|66.565|76.704|77.063|win / win / open / open|loss / loss / open / loss|
|native|parallel_sum_2|131072|145.911|177.851|177.463|178.798|196.415|194.715|566.116|119.686|133.537|141.745|win / win / open / open|loss / loss / open / loss|
|native|parallel_sum_2|262144|272.878|325.276|331.144|330.146|370.060|371.228|1106.639|216.665|249.412|260.416|win / win / open / open|loss / loss / open / loss|
|native|parallel_sum_4|65536|102.889|124.284|120.871|119.454|125.851|127.518|318.936|70.391|79.587|82.287|win / win / open / open|loss / loss / open / loss|
|native|parallel_sum_4|131072|156.384|190.554|187.189|186.188|212.610|204.841|597.788|118.875|137.331|144.681|win / win / open / open|loss / loss / open / loss|
|native|parallel_sum_4|262144|265.230|320.257|318.625|328.634|366.012|356.584|1090.492|193.134|235.952|244.191|win / win / open / open|loss / loss / open / loss|
|native|parallel_sort_2|2048|23.305|87.220|85.045|87.511|87.314|86.417|93.346|45.712|42.949|31.722|win / win / open / open|win / win / open / open|
|native|parallel_sort_2|4096|26.902|148.536|143.695|149.809|150.205|149.242|160.264|77.215|71.663|46.780|win / win / open / open|win / win / open / open|
|native|parallel_sort_2|8192|35.373|281.804|271.315|283.502|283.427|281.744|305.911|147.926|136.672|80.281|win / win / open / open|win / win / open / open|
|native|async_spawn_yield|128|36.354|48.490|50.987|104.025|102.011|108.660|107.673|0.950|0.920|20.977|open / win / open / open|loss / loss / open / loss|
|native|async_spawn_yield|256|76.901|109.406|116.256|226.288|226.365|228.941|228.757|1.888|1.969|44.867|win / win / open / open|loss / loss / open / loss|
|native|async_spawn_yield|512|139.308|208.938|208.697|417.827|426.327|431.625|434.870|3.616|3.840|88.072|win / win / win / win|loss / loss / loss / loss|
|native|cancel_child|512|60.117|79.897|79.304|104.166|111.062|110.203|113.826|12.985|14.370|16.106|open / win / open / open|loss / loss / open / loss|
|native|cancel_child|1024|127.231|172.348|177.795|234.973|242.651|234.484|250.987|17.465|17.385|21.935|open / win / open / open|loss / loss / open / loss|
|native|cancel_child|2048|302.695|405.983|405.582|502.087|496.170|555.119|525.259|21.355|25.193|42.517|open / win / open / open|loss / loss / loss / loss|
|native|buffered_lines|512|62.063|118.708|109.052|109.992|118.149|125.278|207.622|58.402|61.441|73.911|win / win / open / open|open / loss / open / loss|
|native|buffered_lines|1024|87.505|209.593|177.587|193.484|215.459|203.623|393.374|84.630|91.844|119.211|win / win / open / open|open / loss / open / loss|
|native|buffered_lines|2048|94.043|251.171|175.023|200.495|222.171|222.230|388.731|99.406|81.412|101.572|win / win / open / open|open / loss / open / loss|
|native|file_roundtrip|32768|37.813|40.241|37.832|39.619|62.122|63.588|146.443|35.292|30.400|27.023|open / tie / open / open|loss / loss / open / loss|
|native|file_roundtrip|65536|53.873|54.548|57.078|54.794|98.575|97.784|275.051|48.122|39.492|32.033|open / tie / open / open|loss / loss / loss / loss|
|native|file_roundtrip|131072|93.645|94.004|94.165|95.146|179.553|183.363|521.969|79.990|61.370|43.131|open / tie / open / open|loss / loss / loss / loss|
|native|directory_roundtrip|4|65.340|63.705|65.702|64.682|65.000|64.023|67.540|62.482|62.077|65.915|open / tie / open / open|open / loss / open / loss|
|native|directory_roundtrip|8|191.656|204.305|161.017|198.529|185.946|195.676|174.417|192.493|193.012|194.815|open / tie / open / open|open / loss / open / loss|
|native|directory_roundtrip|16|337.744|328.360|315.817|307.955|336.276|306.768|307.585|301.267|306.804|297.930|open / tie / open / open|open / loss / open / loss|
|native|tcp_echo|8|36.400|36.527|35.057|36.894|35.332|36.468|34.942|34.343|33.225|36.103|open / win / win / open|open / loss / loss / loss|
|native|tcp_echo|16|60.540|62.333|60.919|65.080|61.421|60.022|63.774|57.807|59.209|62.538|open / win / open / open|open / loss / loss / loss|
|native|tcp_echo|32|697.878|608.289|679.462|620.129|616.740|636.212|623.417|250.510|296.384|518.584|open / win / win / open|loss / loss / loss / loss|
|native|udp_echo|16|80.598|87.870|91.400|89.714|92.055|90.768|94.069|69.440|67.152|75.453|open / win / open / open|open / loss / loss / loss|
|native|udp_echo|32|110.763|120.514|137.319|129.745|127.764|119.634|117.753|99.462|88.202|104.200|open / win / open / open|open / loss / loss / loss|
|native|udp_echo|64|148.736|166.890|163.671|170.524|168.161|167.025|165.016|128.395|126.999|135.166|open / win / win / open|loss / loss / loss / loss|
|native|sqlite_insert_sum|64|70.666|70.399|69.646|69.904|69.617|70.153|70.603|70.286|74.909|71.375|open / tie / open / open|open / tie / loss / loss|
|native|sqlite_insert_sum|128|108.773|108.495|107.016|106.888|106.692|107.028|105.803|107.040|107.855|106.864|open / tie / open / open|open / tie / loss / loss|
|native|sqlite_insert_sum|256|184.278|183.364|187.039|184.143|182.986|183.732|184.109|185.073|186.784|184.222|open / tie / open / open|open / tie / loss / loss|
|native|process_status|1|269.295|261.689|265.486|244.028|257.749|252.872|234.283|257.865|236.364|260.385|open / tie / open / open|open / loss / open / loss|
|native|process_status|2|481.489|442.800|520.381|464.700|466.791|454.384|464.215|462.532|488.349|477.381|open / tie / open / open|open / loss / open / loss|
|native|process_status|4|1035.658|1048.794|1039.140|1016.924|1106.164|1019.418|1072.270|963.976|993.833|1023.511|open / tie / open / open|open / loss / open / loss|
|native|http_parse|32|23.332|23.438|29.148|49.348|42.588|45.250|117.894|6.735|6.871|11.199|open / tie / open / open|loss / loss / open / loss|
|native|http_parse|64|56.797|52.726|77.405|102.185|108.008|104.831|313.805|16.639|16.330|27.568|open / tie / open / open|loss / loss / open / loss|
|native|http_parse|128|60.420|58.765|75.971|120.872|111.045|113.848|321.861|16.636|17.461|27.403|open / tie / open / open|loss / loss / open / loss|
|native|future_poll|512|5.120|7.758|7.353|105.515|100.558|106.797|101.332|0.591|1.046|16.653|open / win / open / open|loss / loss / open / loss|
|native|future_poll|1024|7.039|11.159|10.970|177.381|178.460|177.991|177.390|1.021|1.929|29.342|win / win / open / open|loss / loss / open / loss|
|native|future_poll|2048|13.699|21.925|21.655|392.098|395.608|385.324|378.432|2.438|4.109|61.112|open / win / open / open|loss / loss / loss / loss|
|native|mutex_two_threads|1024|162.746|160.446|166.059|167.837|157.270|167.500|157.771|110.272|110.363|85.518|open / tie / open / open|loss / loss / open / loss|
|native|mutex_two_threads|2048|337.240|332.862|346.038|313.031|342.780|347.209|345.990|230.926|230.434|171.759|open / tie / open / open|loss / loss / open / loss|
|native|mutex_two_threads|4096|674.899|692.354|674.603|668.865|659.644|670.442|657.437|382.505|404.300|319.187|open / tie / open / open|loss / loss / open / loss|

## Independent timing replay

The same decision rule applies to the new inputs and relinked executables. The final column counts wins that separated in both runs.

|Against|Wins|Losses|Open|Confirmed|
|---|---:|---:|---:|---:|
|dev.5|46|0|470|43|
|dev.4|139|4|373|124|
|dev.3|168|2|346|158|
|dev.2|294|3|219|267|
|dev.1|296|2|218|270|
|0.8|338|0|178|334|
|GCC|122|251|143|116|
|Clang|86|231|199|79|
|Rust|131|172|213|117|
|Best control|64|297|155|55|
