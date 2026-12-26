# Algorithm and library results · tep dev.5

[Dashboard](index.html) · [Additional studies](SUPPLEMENT.md) · [Adverse results](REGRESSIONS.md) · [All observations](../../results/linux-x64-dev5/measurements.csv) · [Pairwise differences](../../results/linux-x64-dev5/gaps.csv) · [Raw rounds](../../results/linux-x64-dev5/raw.json.gz) · [Method](../../dev5/README.md)

Ratios divide the rival median by dev.5. Positive time changes mean slower execution. Geometric means include unresolved rows. Only interval-separated losses appear in the worst columns. Best control takes the minimum across GCC, Clang and Rust separately for each metric.

Time and RSS use 99% median sign intervals. Heap and cumulative traffic use observed ranges. Efficient requires faster execution and lower or tied live heap. Bounded adds a demonstrated RSS increase of at most 64 KiB. Joint requires strictly lower time, live heap and RSS. A demonstrated disadvantage fails a combined criterion. Missing data take precedence. Only identical constant allocation ranges count as ties.

## Both · 516 rows

|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|
|---|---:|---:|---|---|
|dev.4|1.1144×|-0.039|native treeset 512 (0.891×, +4.721)|native treeset 2048 (0.926×, +16.767)|
|dev.3|1.2372×|-0.069|native hashset 2048 (0.580×, +19.983)|native hashset 2048 (0.580×, +19.983)|
|dev.2|1.3876×|-2.414|native hashset 2048 (0.724×, +13.140)|native hashset 4096 (0.878×, +15.017)|
|dev.1|1.3861×|-2.538|native hashset 2048 (0.714×, +13.590)|native hashset 2048 (0.714×, +13.590)|
|0.8|1.9314×|-15.894|native option_result 32768 (0.923×, +3.500)|native option_result 32768 (0.923×, +3.500)|
|GCC|0.7895×|+3.344|native async_spawn_yield 128 (0.016×, +59.965)|native cancel_child 2048 (0.055×, +446.511)|
|Clang|0.7846×|+2.613|portable async_spawn_yield 128 (0.016×, +61.096)|native cancel_child 2048 (0.052×, +447.694)|
|Rust|0.8777×|+0.793|portable thread_pool 256 (0.079×, +213.834)|native atomic_two_threads 16384 (0.433×, +457.031)|
|Best control|0.6495×|+6.153|portable async_spawn_yield 128 (0.016×, +61.096)|native atomic_two_threads 16384 (0.433×, +457.031)|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.4|92|7|0|417|0|
|time|dev.3|129|4|0|383|0|
|time|dev.2|269|9|0|238|0|
|time|dev.1|270|9|0|237|0|
|time|0.8|328|4|0|184|0|
|time|GCC|115|279|0|122|0|
|time|Clang|83|263|0|170|0|
|time|Rust|120|223|0|173|0|
|time|Best control|59|330|0|127|0|
|heap|dev.4|18|0|476|22|0|
|heap|dev.3|54|0|445|17|0|
|heap|dev.2|54|0|447|15|0|
|heap|dev.1|54|0|445|17|0|
|heap|0.8|60|0|437|19|0|
|heap|GCC|24|198|294|0|0|
|heap|Clang|24|198|294|0|0|
|heap|Rust|54|168|294|0|0|
|heap|Best control|18|204|294|0|0|
|rss|dev.4|4|0|0|512|0|
|rss|dev.3|7|0|0|509|0|
|rss|dev.2|7|0|0|509|0|
|rss|dev.1|7|0|0|509|0|
|rss|0.8|6|0|0|510|0|
|rss|GCC|0|77|0|439|0|
|rss|Clang|0|69|0|447|0|
|rss|Rust|516|0|0|0|0|
|rss|Best control|0|107|0|409|0|
|traffic|dev.4|18|0|498|0|0|
|traffic|dev.3|54|0|462|0|0|
|traffic|dev.2|54|0|462|0|0|
|traffic|dev.1|54|0|462|0|0|
|traffic|0.8|60|0|456|0|0|
|traffic|GCC|30|210|276|0|0|
|traffic|Clang|30|210|276|0|0|
|traffic|Rust|48|192|276|0|0|
|traffic|Best control|24|216|276|0|0|
|efficient|dev.4|92|7|0|417|0|
|efficient|dev.3|129|4|0|383|0|
|efficient|dev.2|259|9|0|248|0|
|efficient|dev.1|257|9|0|250|0|
|efficient|0.8|309|4|0|203|0|
|efficient|GCC|90|356|0|70|0|
|efficient|Clang|61|339|0|116|0|
|efficient|Rust|97|281|0|138|0|
|efficient|Best control|48|390|0|78|0|
|bounded|dev.4|9|7|0|500|0|
|bounded|dev.3|21|4|0|491|0|
|bounded|dev.2|22|9|0|485|0|
|bounded|dev.1|25|9|0|482|0|
|bounded|0.8|25|4|0|487|0|
|bounded|GCC|3|356|0|157|0|
|bounded|Clang|2|339|0|175|0|
|bounded|Rust|97|281|0|138|0|
|bounded|Best control|2|390|0|124|0|
|joint|dev.4|4|7|0|505|0|
|joint|dev.3|7|4|0|505|0|
|joint|dev.2|7|9|0|500|0|
|joint|dev.1|7|9|0|500|0|
|joint|0.8|6|4|0|506|0|
|joint|GCC|0|375|0|141|0|
|joint|Clang|0|358|0|158|0|
|joint|Rust|30|281|0|205|0|
|joint|Best control|0|414|0|102|0|

## Portable · 258 rows

|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|
|---|---:|---:|---|---|
|dev.4|1.1131×|-0.061|portable box_drop 1024 (0.929×, +1.378)|portable box_drop 1024 (0.929×, +1.378)|
|dev.3|1.2429×|-0.098|portable buffered_lines 1024 (0.902×, +11.240)|portable buffered_lines 1024 (0.902×, +11.240)|
|dev.2|1.3759×|-2.387|portable option_result 16384 (0.952×, +1.082)|portable option_result 32768 (0.961×, +1.763)|
|dev.1|1.3771×|-2.271|portable option_result 16384 (0.952×, +1.096)|portable option_result 32768 (0.952×, +2.188)|
|0.8|1.9144×|-16.687|portable option_result 8192 (0.941×, +0.666)|portable option_result 32768 (0.944×, +2.544)|
|GCC|0.7849×|+3.357|portable async_spawn_yield 512 (0.017×, +203.532)|portable cancel_child 2048 (0.059×, +280.061)|
|Clang|0.7960×|+2.348|portable async_spawn_yield 128 (0.016×, +61.096)|portable mutex_two_threads 4096 (0.542×, +297.039)|
|Rust|0.8693×|+0.544|portable thread_pool 256 (0.079×, +213.834)|portable bounded_channel 2048 (0.173×, +413.230)|
|Best control|0.6569×|+5.005|portable async_spawn_yield 128 (0.016×, +61.096)|portable bounded_channel 2048 (0.173×, +413.230)|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.4|47|1|0|210|0|
|time|dev.3|66|1|0|191|0|
|time|dev.2|136|3|0|119|0|
|time|dev.1|138|4|0|116|0|
|time|0.8|164|2|0|92|0|
|time|GCC|58|138|0|62|0|
|time|Clang|44|130|0|84|0|
|time|Rust|60|114|0|84|0|
|time|Best control|29|163|0|66|0|
|heap|dev.4|9|0|238|11|0|
|heap|dev.3|27|0|222|9|0|
|heap|dev.2|27|0|223|8|0|
|heap|dev.1|27|0|222|9|0|
|heap|0.8|30|0|219|9|0|
|heap|GCC|12|99|147|0|0|
|heap|Clang|12|99|147|0|0|
|heap|Rust|27|84|147|0|0|
|heap|Best control|9|102|147|0|0|
|rss|dev.4|1|0|0|257|0|
|rss|dev.3|3|0|0|255|0|
|rss|dev.2|3|0|0|255|0|
|rss|dev.1|3|0|0|255|0|
|rss|0.8|3|0|0|255|0|
|rss|GCC|0|41|0|217|0|
|rss|Clang|0|35|0|223|0|
|rss|Rust|258|0|0|0|0|
|rss|Best control|0|58|0|200|0|
|traffic|dev.4|9|0|249|0|0|
|traffic|dev.3|27|0|231|0|0|
|traffic|dev.2|27|0|231|0|0|
|traffic|dev.1|27|0|231|0|0|
|traffic|0.8|30|0|228|0|0|
|traffic|GCC|15|105|138|0|0|
|traffic|Clang|15|105|138|0|0|
|traffic|Rust|24|96|138|0|0|
|traffic|Best control|12|108|138|0|0|
|efficient|dev.4|47|1|0|210|0|
|efficient|dev.3|66|1|0|191|0|
|efficient|dev.2|129|3|0|126|0|
|efficient|dev.1|130|4|0|124|0|
|efficient|0.8|155|2|0|101|0|
|efficient|GCC|46|176|0|36|0|
|efficient|Clang|32|168|0|58|0|
|efficient|Rust|48|145|0|65|0|
|efficient|Best control|22|195|0|41|0|
|bounded|dev.4|6|1|0|251|0|
|bounded|dev.3|11|1|0|246|0|
|bounded|dev.2|13|3|0|242|0|
|bounded|dev.1|17|4|0|237|0|
|bounded|0.8|16|2|0|240|0|
|bounded|GCC|2|176|0|80|0|
|bounded|Clang|1|168|0|89|0|
|bounded|Rust|48|145|0|65|0|
|bounded|Best control|1|195|0|62|0|
|joint|dev.4|1|1|0|256|0|
|joint|dev.3|3|1|0|254|0|
|joint|dev.2|3|3|0|252|0|
|joint|dev.1|3|4|0|251|0|
|joint|0.8|3|2|0|253|0|
|joint|GCC|0|186|0|72|0|
|joint|Clang|0|176|0|82|0|
|joint|Rust|15|145|0|98|0|
|joint|Best control|0|206|0|52|0|

## Native · 258 rows

|Against|Geometric mean speed ratio|Median change µs|Worst loss by ratio|Worst loss by µs|
|---|---:|---:|---|---|
|dev.4|1.1157×|-0.013|native treeset 512 (0.891×, +4.721)|native treeset 2048 (0.926×, +16.767)|
|dev.3|1.2316×|-0.050|native hashset 2048 (0.580×, +19.983)|native hashset 2048 (0.580×, +19.983)|
|dev.2|1.3994×|-2.540|native hashset 2048 (0.724×, +13.140)|native hashset 4096 (0.878×, +15.017)|
|dev.1|1.3951×|-2.981|native hashset 2048 (0.714×, +13.590)|native hashset 2048 (0.714×, +13.590)|
|0.8|1.9485×|-15.595|native option_result 32768 (0.923×, +3.500)|native option_result 32768 (0.923×, +3.500)|
|GCC|0.7941×|+3.344|native async_spawn_yield 128 (0.016×, +59.965)|native cancel_child 2048 (0.055×, +446.511)|
|Clang|0.7733×|+2.984|native async_spawn_yield 256 (0.017×, +76.156)|native cancel_child 2048 (0.052×, +447.694)|
|Rust|0.8862×|+0.851|native thread_pool 256 (0.086×, +201.491)|native atomic_two_threads 16384 (0.433×, +457.031)|
|Best control|0.6422×|+7.135|native async_spawn_yield 128 (0.016×, +59.965)|native atomic_two_threads 16384 (0.433×, +457.031)|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.4|45|6|0|207|0|
|time|dev.3|63|3|0|192|0|
|time|dev.2|133|6|0|119|0|
|time|dev.1|132|5|0|121|0|
|time|0.8|164|2|0|92|0|
|time|GCC|57|141|0|60|0|
|time|Clang|39|133|0|86|0|
|time|Rust|60|109|0|89|0|
|time|Best control|30|167|0|61|0|
|heap|dev.4|9|0|238|11|0|
|heap|dev.3|27|0|223|8|0|
|heap|dev.2|27|0|224|7|0|
|heap|dev.1|27|0|223|8|0|
|heap|0.8|30|0|218|10|0|
|heap|GCC|12|99|147|0|0|
|heap|Clang|12|99|147|0|0|
|heap|Rust|27|84|147|0|0|
|heap|Best control|9|102|147|0|0|
|rss|dev.4|3|0|0|255|0|
|rss|dev.3|4|0|0|254|0|
|rss|dev.2|4|0|0|254|0|
|rss|dev.1|4|0|0|254|0|
|rss|0.8|3|0|0|255|0|
|rss|GCC|0|36|0|222|0|
|rss|Clang|0|34|0|224|0|
|rss|Rust|258|0|0|0|0|
|rss|Best control|0|49|0|209|0|
|traffic|dev.4|9|0|249|0|0|
|traffic|dev.3|27|0|231|0|0|
|traffic|dev.2|27|0|231|0|0|
|traffic|dev.1|27|0|231|0|0|
|traffic|0.8|30|0|228|0|0|
|traffic|GCC|15|105|138|0|0|
|traffic|Clang|15|105|138|0|0|
|traffic|Rust|24|96|138|0|0|
|traffic|Best control|12|108|138|0|0|
|efficient|dev.4|45|6|0|207|0|
|efficient|dev.3|63|3|0|192|0|
|efficient|dev.2|130|6|0|122|0|
|efficient|dev.1|127|5|0|126|0|
|efficient|0.8|154|2|0|102|0|
|efficient|GCC|44|180|0|34|0|
|efficient|Clang|29|171|0|58|0|
|efficient|Rust|49|136|0|73|0|
|efficient|Best control|26|195|0|37|0|
|bounded|dev.4|3|6|0|249|0|
|bounded|dev.3|10|3|0|245|0|
|bounded|dev.2|9|6|0|243|0|
|bounded|dev.1|8|5|0|245|0|
|bounded|0.8|9|2|0|247|0|
|bounded|GCC|1|180|0|77|0|
|bounded|Clang|1|171|0|86|0|
|bounded|Rust|49|136|0|73|0|
|bounded|Best control|1|195|0|62|0|
|joint|dev.4|3|6|0|249|0|
|joint|dev.3|4|3|0|251|0|
|joint|dev.2|4|6|0|248|0|
|joint|dev.1|4|5|0|249|0|
|joint|0.8|3|2|0|253|0|
|joint|GCC|0|189|0|69|0|
|joint|Clang|0|182|0|76|0|
|joint|Rust|15|136|0|107|0|
|joint|Best control|0|208|0|50|0|

## Per-row decisions

Medians in µs. Decisions show time, live heap, RSS and strict joint outcome, in order.

|Profile|Kernel|N|dev.5|dev.4|dev.3|dev.2|dev.1|0.8|GCC|Clang|Rust|vs dev.4|vs best|
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
|portable|integer_mix|8192|12.976|13.055|12.969|13.036|13.054|13.024|12.961|12.967|12.958|open / tie / open / open|open / tie / open / open|
|portable|integer_mix|16384|25.967|25.968|26.036|26.146|26.140|25.947|25.952|26.150|26.094|open / tie / open / open|open / tie / open / open|
|portable|integer_mix|32768|52.203|52.227|52.042|52.149|52.147|51.885|52.165|52.180|52.268|open / tie / open / open|open / tie / open / open|
|portable|float_recurrence|4096|9.792|9.756|9.806|9.814|9.802|9.746|9.702|9.751|9.818|open / tie / open / open|open / tie / open / open|
|portable|float_recurrence|8192|19.663|19.665|19.671|19.681|19.627|19.570|19.483|19.669|19.699|open / tie / open / open|open / tie / open / open|
|portable|float_recurrence|16384|39.444|39.483|39.464|39.420|39.406|39.530|39.138|39.316|39.400|open / tie / open / open|open / tie / open / open|
|portable|vector_add|4096|6.482|6.454|6.470|9.501|9.505|31.130|6.830|7.019|6.989|open / tie / open / open|win / tie / open / open|
|portable|vector_add|8192|13.288|13.258|13.281|19.216|19.216|62.826|13.917|14.282|14.175|open / tie / open / open|win / tie / open / open|
|portable|vector_add|16384|26.578|26.617|26.622|38.234|38.530|126.198|27.685|28.224|28.413|open / tie / open / open|win / tie / open / open|
|portable|dot_product|4096|5.840|5.852|5.836|8.827|8.775|30.627|6.120|6.255|6.278|open / tie / open / open|win / tie / open / open|
|portable|dot_product|8192|11.658|11.678|11.693|17.519|17.512|61.110|12.260|12.482|12.512|open / tie / open / open|win / tie / open / open|
|portable|dot_product|16384|23.404|23.425|23.385|35.431|35.106|123.126|24.511|25.049|25.019|open / tie / open / open|win / tie / open / open|
|portable|matrix_multiply|16|1.421|1.373|1.374|3.820|3.741|5.215|1.669|1.396|2.091|open / tie / open / open|open / tie / open / open|
|portable|matrix_multiply|32|9.589|9.399|9.267|34.704|35.379|32.921|11.870|9.165|18.958|open / tie / open / open|open / tie / open / open|
|portable|matrix_multiply|64|77.191|77.737|77.995|234.862|235.758|239.509|93.716|78.110|144.518|open / tie / open / open|open / tie / open / open|
|portable|integer_reduction|32768|8.359|8.415|8.462|17.497|17.490|17.754|12.712|12.216|12.126|open / tie / open / open|win / tie / open / open|
|portable|integer_reduction|65536|16.547|16.644|16.576|34.923|34.911|35.578|25.506|24.352|24.317|open / tie / open / open|win / tie / open / open|
|portable|integer_reduction|131072|33.083|32.917|33.051|69.858|70.332|73.473|52.581|48.832|48.727|open / tie / open / open|win / tie / open / open|
|portable|midpoint_integral|8192|10.576|10.571|10.553|10.528|10.521|10.749|8.723|10.402|10.445|open / tie / open / open|loss / tie / open / loss|
|portable|midpoint_integral|16384|20.666|20.689|20.679|20.766|20.774|21.068|17.460|20.520|20.708|open / tie / open / open|loss / tie / open / loss|
|portable|midpoint_integral|32768|40.942|41.197|41.078|41.054|41.081|41.128|34.924|40.556|41.192|open / tie / open / open|loss / tie / loss / loss|
|portable|polynomial|8192|9.288|9.388|9.303|9.670|9.660|9.649|9.379|9.257|9.258|open / tie / open / open|open / tie / open / open|
|portable|polynomial|16384|18.553|18.700|18.495|19.253|19.246|19.276|18.732|18.514|18.621|open / tie / open / open|open / tie / open / open|
|portable|polynomial|32768|37.026|37.232|37.112|38.617|38.503|38.810|37.946|37.081|37.100|open / tie / open / open|open / tie / open / open|
|portable|mandelbrot|16|8.110|8.109|8.154|8.070|8.092|8.175|7.927|8.037|8.005|open / tie / open / open|loss / tie / open / loss|
|portable|mandelbrot|32|32.503|32.490|32.461|32.465|32.488|32.504|31.417|32.342|32.167|open / tie / open / open|loss / tie / open / loss|
|portable|mandelbrot|64|132.488|131.836|132.462|132.581|131.854|131.503|131.240|131.588|130.663|open / tie / open / open|open / tie / open / open|
|portable|harmonic_oscillator|4096|15.209|15.227|15.271|15.237|15.287|15.272|15.193|15.271|15.211|open / tie / open / open|open / tie / open / open|
|portable|harmonic_oscillator|8192|30.511|30.465|30.693|30.464|30.460|30.467|30.601|30.543|30.520|open / tie / open / open|open / tie / open / open|
|portable|harmonic_oscillator|16384|61.001|60.629|60.965|61.056|61.109|61.048|60.997|60.979|60.975|open / tie / open / open|open / tie / open / open|
|portable|simd_u32x4|4096|10.004|9.999|10.035|10.182|10.182|10.104|9.992|10.011|4.397|open / tie / open / open|loss / tie / open / loss|
|portable|simd_u32x4|8192|20.008|20.026|20.057|20.282|20.297|20.274|19.991|20.010|8.750|open / tie / open / open|loss / tie / open / loss|
|portable|simd_u32x4|16384|39.913|39.881|39.708|40.261|40.194|40.539|39.810|39.757|17.434|open / tie / open / open|loss / tie / open / loss|
|portable|heapsort|1024|30.479|31.256|31.244|37.096|37.419|32.998|30.428|19.891|20.333|open / tie / open / open|loss / tie / open / loss|
|portable|heapsort|2048|98.876|98.180|98.034|103.653|105.082|104.731|93.222|47.610|48.291|open / tie / open / open|loss / tie / open / loss|
|portable|heapsort|4096|233.804|233.349|233.978|231.931|232.501|245.520|219.335|107.033|109.130|open / tie / open / open|loss / tie / open / loss|
|portable|binary_search|4096|1.011|0.999|0.986|2.909|2.896|14.047|1.392|0.956|1.157|open / tie / open / open|loss / tie / open / loss|
|portable|binary_search|8192|1.917|1.927|1.930|6.542|6.549|27.125|2.635|1.865|2.060|open / tie / open / open|open / tie / open / open|
|portable|binary_search|16384|3.121|3.126|3.155|13.022|13.022|53.656|4.314|3.082|3.340|open / tie / open / open|open / tie / open / open|
|portable|linear_search|1024|14.316|14.433|14.266|20.824|20.734|23.878|14.020|14.200|14.027|open / tie / open / open|loss / tie / open / loss|
|portable|linear_search|2048|27.383|27.518|27.440|41.065|41.009|46.709|27.243|27.270|27.296|open / tie / open / open|open / tie / open / open|
|portable|linear_search|4096|56.216|56.220|56.139|84.834|85.643|95.973|55.948|55.822|55.954|open / tie / open / open|open / tie / open / open|
|portable|breadth_first|2048|8.249|8.279|8.126|9.807|9.769|22.629|11.796|8.040|7.948|open / tie / open / open|loss / tie / open / loss|
|portable|breadth_first|4096|20.018|20.044|20.275|29.185|28.688|55.256|24.131|17.602|16.277|open / tie / open / open|loss / tie / open / loss|
|portable|breadth_first|8192|56.972|56.052|57.037|76.308|76.910|119.085|52.669|54.923|43.831|open / tie / open / open|loss / tie / open / loss|
|portable|shortest_path_dag|4096|10.864|10.685|10.789|12.175|12.186|21.274|7.386|8.585|9.102|open / tie / open / open|loss / tie / open / loss|
|portable|shortest_path_dag|8192|21.356|21.508|21.349|24.525|24.499|42.737|14.841|17.134|19.050|open / tie / open / open|loss / tie / open / loss|
|portable|shortest_path_dag|16384|42.959|43.050|42.705|48.651|48.951|85.469|29.282|34.390|38.085|open / tie / open / open|loss / tie / open / loss|
|portable|tree_depth_first|4096|15.734|15.914|15.802|15.998|16.094|28.050|5.770|9.046|8.672|open / tie / open / open|loss / tie / open / loss|
|portable|tree_depth_first|8192|31.699|31.623|31.733|32.169|32.111|56.318|11.646|17.898|17.233|open / tie / open / open|loss / tie / open / loss|
|portable|tree_depth_first|16384|63.266|63.330|63.027|64.527|64.783|112.673|24.093|36.513|34.739|open / tie / open / open|loss / tie / open / loss|
|portable|substring_scan|8192|12.242|12.290|12.251|13.058|13.091|34.701|8.980|8.713|4.638|open / tie / open / open|loss / tie / open / loss|
|portable|substring_scan|16384|24.626|24.633|24.606|26.259|25.997|69.391|17.520|17.306|9.271|open / tie / open / open|loss / tie / open / loss|
|portable|substring_scan|32768|48.872|48.870|49.058|51.854|51.951|138.972|34.354|34.395|18.506|open / tie / open / open|loss / tie / open / loss|
|portable|levenshtein|64|5.130|5.138|5.231|9.221|9.222|9.752|6.241|3.379|3.560|open / tie / open / open|loss / tie / open / loss|
|portable|levenshtein|128|20.317|20.233|20.178|36.980|36.961|38.361|25.901|13.376|14.043|open / tie / open / open|loss / tie / open / loss|
|portable|levenshtein|256|79.415|79.515|79.453|148.166|148.679|150.471|105.058|54.349|59.768|open / tie / open / open|loss / tie / open / loss|
|portable|stable_filter|8192|9.553|9.630|9.524|31.130|31.272|52.106|7.953|7.858|8.177|open / tie / open / open|loss / tie / open / loss|
|portable|stable_filter|16384|19.057|19.091|18.939|62.404|62.884|104.066|15.921|15.631|16.174|open / tie / open / open|loss / tie / open / loss|
|portable|stable_filter|32768|37.936|37.886|37.906|125.007|124.462|207.806|31.707|31.157|32.298|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_32b|1024|6.270|6.345|6.272|6.290|6.305|14.022|5.318|5.349|8.139|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_32b|2048|12.297|12.360|12.368|12.633|12.648|28.198|10.684|10.716|16.044|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_32b|4096|24.841|24.857|24.872|25.267|25.638|56.133|21.162|21.155|31.869|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_256kib|512|9.787|9.970|9.605|9.566|9.574|11.719|7.841|7.828|9.237|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_256kib|1024|20.291|20.018|19.552|20.026|19.459|23.393|15.879|15.969|18.817|open / tie / open / open|loss / tie / open / loss|
|portable|allocate_256kib|2048|39.159|39.515|38.960|38.218|38.644|46.910|32.287|32.065|37.657|open / tie / open / open|loss / tie / open / loss|
|portable|byte_reallocation|16384|15.539|15.507|15.505|15.634|15.501|62.440|8.903|9.245|11.060|open / tie / open / open|loss / tie / open / loss|
|portable|byte_reallocation|32768|30.793|31.061|30.995|31.042|30.947|125.378|17.693|17.981|22.116|open / tie / open / open|loss / tie / open / loss|
|portable|byte_reallocation|65536|61.538|61.492|61.323|61.574|61.850|254.593|35.445|35.609|48.712|open / tie / open / open|loss / tie / open / loss|
|portable|arena_slots|1024|17.112|17.143|17.128|17.032|17.008|17.092|2.526|2.618|2.776|open / tie / open / open|loss / loss / open / loss|
|portable|arena_slots|2048|34.281|34.194|33.897|34.154|34.095|34.157|5.023|5.298|5.509|open / tie / open / open|loss / loss / open / loss|
|portable|arena_slots|4096|68.189|68.277|68.583|67.916|68.311|67.945|10.042|10.779|12.871|open / tie / open / open|loss / loss / open / loss|
|portable|memory_copy|65536|11.144|11.206|11.162|11.230|11.117|11.239|11.549|11.317|11.719|open / tie / open / open|open / loss / open / loss|
|portable|memory_copy|131072|21.839|21.943|21.863|21.866|21.887|22.040|22.814|22.596|22.447|open / tie / open / open|open / loss / open / loss|
|portable|memory_copy|262144|132.036|132.599|131.487|133.867|131.699|132.175|132.126|132.065|133.896|open / tie / open / open|open / loss / open / loss|
|portable|memory_fill|65536|8.579|8.540|8.577|8.545|8.552|8.548|8.678|8.546|8.586|open / tie / open / open|open / loss / open / loss|
|portable|memory_fill|131072|16.996|17.055|17.016|17.096|17.054|17.010|17.143|17.140|17.151|open / tie / open / open|open / loss / open / loss|
|portable|memory_fill|262144|33.910|33.871|33.898|33.910|34.159|33.889|34.054|34.002|33.932|open / tie / open / open|open / loss / open / loss|
|portable|sequential_read|4096|47.382|47.136|47.619|48.488|48.617|58.278|16.404|43.294|43.482|open / tie / open / open|loss / tie / open / loss|
|portable|sequential_read|8192|94.633|95.112|94.852|98.608|98.472|116.663|32.873|86.755|86.959|open / tie / open / open|loss / tie / open / loss|
|portable|sequential_read|16384|187.868|187.261|189.297|195.951|198.261|231.003|65.915|172.700|173.182|open / tie / open / open|loss / tie / open / loss|
|portable|random_read|4096|57.561|57.532|56.263|57.634|57.826|69.148|29.487|29.482|34.333|open / tie / open / open|loss / tie / open / loss|
|portable|random_read|8192|117.437|117.165|118.374|116.047|119.322|140.020|62.912|59.637|85.396|open / tie / open / open|loss / tie / open / loss|
|portable|random_read|16384|221.822|224.980|221.847|230.319|230.811|271.058|137.732|130.734|165.277|open / tie / open / open|loss / tie / loss / loss|
|portable|pointer_chase|2048|49.496|49.502|49.499|50.538|50.447|55.359|49.608|49.621|49.459|open / tie / open / open|open / tie / open / open|
|portable|pointer_chase|4096|98.881|99.653|98.974|101.155|101.063|110.347|99.082|98.811|99.593|open / tie / open / open|open / tie / open / open|
|portable|pointer_chase|8192|305.395|303.415|305.815|306.993|307.429|327.193|302.724|301.534|302.301|open / tie / open / open|open / tie / open / open|
|portable|stack_histogram|16384|8.818|8.810|8.867|8.816|8.823|8.969|6.856|5.655|5.773|open / tie / open / open|loss / tie / open / loss|
|portable|stack_histogram|32768|17.534|17.575|17.602|17.662|17.615|17.552|13.595|11.353|11.506|open / tie / open / open|loss / tie / open / loss|
|portable|stack_histogram|65536|34.990|35.089|35.003|35.022|34.991|35.000|27.323|22.636|22.834|open / tie / open / open|loss / tie / open / loss|
|portable|heap_churn|512|7.370|7.409|7.393|8.796|8.852|17.048|4.917|5.110|8.095|open / tie / open / open|loss / loss / open / loss|
|portable|heap_churn|1024|32.617|32.533|32.510|35.259|35.069|49.733|27.063|27.447|33.005|open / tie / open / open|loss / loss / open / loss|
|portable|heap_churn|2048|70.647|69.592|70.264|73.022|72.896|100.952|59.697|60.230|71.120|open / tie / open / open|loss / loss / open / loss|
|portable|linear_search_miss|1024|18.793|18.734|18.828|27.432|27.336|30.365|18.245|18.388|18.448|open / tie / open / open|loss / tie / open / loss|
|portable|linear_search_miss|2048|36.524|36.419|36.289|54.203|54.121|60.106|35.943|35.910|36.090|open / tie / open / open|open / tie / open / open|
|portable|linear_search_miss|4096|71.638|72.117|71.813|107.729|107.956|120.169|71.550|71.130|71.101|open / tie / open / open|open / tie / open / open|
|portable|matrix_transposed|16|1.588|1.577|1.588|1.613|1.611|2.980|1.321|1.319|1.345|open / tie / open / open|loss / tie / open / loss|
|portable|matrix_transposed|32|9.685|9.626|9.649|10.299|10.308|15.816|9.288|9.319|9.412|open / tie / open / open|loss / tie / open / loss|
|portable|matrix_transposed|64|78.130|78.355|78.224|82.525|82.526|104.290|77.802|77.954|78.861|open / tie / open / open|open / tie / open / open|
|portable|vec_growth|8192|9.857|9.739|9.875|10.484|10.640|33.316|7.772|8.631|7.738|open / tie / open / open|loss / tie / open / loss|
|portable|vec_growth|16384|19.283|19.163|19.653|20.731|21.339|66.736|15.411|16.527|15.021|open / tie / open / open|loss / tie / open / loss|
|portable|vec_growth|32768|39.348|38.064|39.278|42.157|42.474|133.664|30.975|32.519|30.081|open / tie / open / open|loss / tie / open / loss|
|portable|vec_borrowed|8192|9.577|9.540|9.612|10.261|10.281|33.420|7.660|8.292|7.573|open / tie / open / open|loss / tie / open / loss|
|portable|vec_borrowed|16384|19.054|19.060|19.290|20.474|20.436|66.579|15.297|16.324|14.858|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_borrowed|32768|38.087|37.959|38.916|40.877|40.905|133.181|30.858|32.352|29.621|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_owned|8192|9.652|9.518|9.763|10.294|10.247|33.140|7.808|8.266|7.565|open / tie / open / open|loss / tie / open / loss|
|portable|vec_owned|16384|19.083|19.006|19.262|20.575|20.616|65.803|15.323|16.344|14.896|open / tie / open / open|loss / tie / loss / loss|
|portable|vec_owned|32768|38.004|38.061|39.042|40.832|41.156|130.999|30.618|32.501|30.826|open / tie / open / open|loss / tie / loss / loss|
|portable|hashmap_lookup|1024|8.775|11.568|11.743|11.453|11.445|25.102|5.002|5.414|19.017|win / tie / open / open|loss / loss / open / loss|
|portable|hashmap_lookup|2048|25.434|28.410|29.099|27.601|27.549|56.210|14.992|13.630|38.593|win / tie / open / open|loss / loss / loss / loss|
|portable|hashmap_lookup|4096|69.314|74.412|74.819|70.025|70.463|125.916|52.931|43.184|78.331|win / tie / open / open|loss / loss / loss / loss|
|portable|hashmap_remove|1024|11.706|14.926|14.732|16.297|16.062|29.856|4.992|5.365|21.563|win / tie / open / open|loss / loss / loss / loss|
|portable|hashmap_remove|2048|30.491|39.633|38.492|40.797|40.725|70.243|12.045|13.426|43.279|win / tie / open / open|loss / loss / open / loss|
|portable|hashmap_remove|4096|85.608|103.010|99.252|106.008|103.157|159.540|34.994|40.364|87.272|win / tie / open / open|loss / loss / loss / loss|
|portable|hashset|1024|8.160|9.951|12.875|10.133|10.227|25.333|8.636|7.639|26.000|win / tie / open / open|loss / loss / loss / loss|
|portable|hashset|2048|23.822|36.707|56.302|35.612|36.625|76.463|27.641|29.399|51.796|win / tie / open / open|win / loss / open / loss|
|portable|hashset|4096|97.784|112.436|132.490|112.592|114.916|175.845|99.336|98.443|104.352|win / tie / open / open|open / loss / loss / loss|
|portable|treemap|512|35.594|35.491|51.599|50.578|50.187|48.635|60.872|61.869|18.530|open / tie / open / open|loss / loss / loss / loss|
|portable|treemap|1024|86.579|92.141|122.611|120.388|120.430|117.870|134.631|138.769|74.799|open / tie / open / open|loss / loss / loss / loss|
|portable|treemap|2048|200.954|201.418|271.890|267.319|267.979|268.095|288.712|298.644|165.269|open / tie / open / open|loss / loss / loss / loss|
|portable|treeset|512|36.676|41.351|53.249|52.235|52.221|53.722|86.729|90.840|39.562|win / tie / open / open|win / loss / open / loss|
|portable|treeset|1024|94.377|101.301|126.974|124.826|124.353|128.561|195.360|208.879|95.212|win / tie / open / open|open / loss / open / loss|
|portable|treeset|2048|211.445|227.055|278.568|276.096|275.538|285.454|457.595|508.860|211.948|open / tie / open / open|open / loss / open / loss|
|portable|deque|2048|7.091|10.167|10.514|11.311|11.249|20.523|2.567|2.424|4.902|win / tie / open / open|loss / loss / loss / loss|
|portable|deque|4096|14.569|21.211|22.395|23.777|23.788|41.415|5.036|4.898|9.791|win / tie / open / open|loss / loss / open / loss|
|portable|deque|8192|29.915|44.477|46.244|48.563|49.320|83.046|10.057|9.567|19.623|win / tie / open / open|loss / loss / open / loss|
|portable|binary_heap|1024|18.845|19.253|46.349|51.860|52.755|54.592|31.918|24.661|22.291|open / tie / open / open|win / tie / loss / loss|
|portable|binary_heap|2048|47.780|50.424|121.116|130.070|130.969|132.738|100.468|49.896|52.594|win / tie / open / open|open / tie / open / open|
|portable|binary_heap|4096|115.354|121.925|272.570|291.158|293.558|298.272|231.087|94.200|116.258|open / tie / open / open|loss / tie / open / loss|
|portable|sort_dedup|1024|4.408|18.090|26.485|28.794|28.472|21.781|33.352|34.897|9.012|win / tie / open / open|win / tie / open / open|
|portable|sort_dedup|2048|7.994|80.487|86.638|92.986|92.755|86.696|81.048|85.544|17.967|win / tie / open / open|win / tie / open / open|
|portable|sort_dedup|4096|15.236|192.646|195.026|206.757|204.124|211.502|180.961|190.925|38.415|win / tie / open / open|win / tie / open / open|
|portable|direct_call|32768|52.405|52.356|52.406|52.414|52.344|52.409|34.886|52.382|52.444|open / tie / open / open|loss / tie / open / loss|
|portable|direct_call|65536|105.534|104.734|105.150|105.373|104.696|104.626|69.835|104.728|105.042|open / tie / open / open|loss / tie / open / loss|
|portable|direct_call|131072|209.955|209.927|210.065|209.832|209.865|209.788|139.519|209.718|210.029|open / tie / open / open|loss / tie / open / loss|
|portable|indirect_call|32768|52.523|52.461|52.562|52.793|52.620|52.541|35.004|52.699|52.553|open / tie / open / open|loss / tie / loss / loss|
|portable|indirect_call|65536|105.444|105.278|105.251|105.262|105.796|105.410|69.819|105.187|105.533|open / tie / open / open|loss / tie / open / loss|
|portable|indirect_call|131072|210.301|210.366|210.432|210.249|210.327|210.374|140.263|209.908|210.323|open / tie / open / open|loss / tie / open / loss|
|portable|generic_trait|32768|35.068|35.016|35.011|35.095|35.143|35.041|43.642|35.045|35.009|open / tie / open / open|open / tie / loss / loss|
|portable|generic_trait|65536|70.338|70.189|70.453|70.069|70.069|70.320|87.220|70.091|70.053|open / tie / open / open|open / tie / open / open|
|portable|generic_trait|131072|140.069|140.430|140.844|140.232|140.422|140.006|174.351|139.986|140.815|open / tie / open / open|open / tie / open / open|
|portable|dynamic_trait|32768|43.883|43.754|43.645|43.639|43.643|43.822|43.616|44.183|43.694|open / tie / open / open|open / tie / loss / loss|
|portable|dynamic_trait|65536|87.196|88.038|87.415|87.206|87.280|87.181|87.180|87.267|87.493|open / tie / open / open|open / tie / open / open|
|portable|dynamic_trait|131072|174.422|175.230|174.443|174.395|175.998|175.988|174.486|174.499|174.659|open / tie / open / open|open / tie / loss / loss|
|portable|closure|32768|35.010|35.051|35.137|35.057|34.977|35.085|43.799|35.125|35.094|open / tie / open / open|open / tie / loss / loss|
|portable|closure|65536|70.342|70.360|70.511|70.194|70.091|70.156|87.184|70.142|70.243|open / tie / open / open|open / tie / loss / loss|
|portable|closure|131072|139.837|140.919|140.379|140.174|140.866|140.033|175.736|140.377|140.405|open / tie / open / open|open / tie / loss / loss|
|portable|iterator_fused|8192|8.782|8.794|8.854|8.768|8.785|8.764|8.549|7.691|8.026|open / tie / open / open|loss / tie / open / loss|
|portable|iterator_fused|16384|17.555|17.516|17.558|17.711|17.579|17.559|17.024|15.366|16.057|open / tie / open / open|loss / tie / loss / loss|
|portable|iterator_fused|32768|35.290|35.079|35.071|35.096|35.387|35.049|34.478|30.717|32.026|open / tie / open / open|loss / tie / open / loss|
|portable|iterator_stored|8192|13.740|13.736|13.756|13.804|13.722|13.728|8.460|7.698|11.556|open / tie / open / open|loss / tie / loss / loss|
|portable|iterator_stored|16384|27.483|27.426|27.456|27.634|27.552|27.445|16.962|15.342|23.208|open / tie / open / open|loss / tie / loss / loss|
|portable|iterator_stored|32768|54.867|55.134|54.910|55.404|55.145|54.953|34.247|30.893|46.433|open / tie / open / open|loss / tie / open / loss|
|portable|enum_match|8192|16.596|16.584|16.531|16.541|16.563|16.571|12.320|14.442|14.716|open / tie / open / open|loss / tie / open / loss|
|portable|enum_match|16384|33.271|33.485|33.184|33.199|33.472|33.415|24.633|28.883|29.486|open / tie / open / open|loss / tie / loss / loss|
|portable|enum_match|32768|66.236|66.457|66.382|66.766|66.538|66.411|49.492|57.682|58.812|open / tie / open / open|loss / tie / open / loss|
|portable|option_result|8192|11.345|11.309|11.233|10.883|10.841|10.679|8.876|16.721|16.755|open / tie / open / open|loss / tie / open / loss|
|portable|option_result|16384|22.649|22.323|22.368|21.567|21.553|21.592|17.795|33.407|33.486|open / tie / open / open|loss / tie / open / loss|
|portable|option_result|32768|45.442|44.008|44.579|43.679|43.254|42.898|36.248|66.890|67.148|open / tie / open / open|loss / tie / loss / loss|
|portable|box_drop|1024|19.324|17.945|18.793|18.742|18.556|22.771|13.452|13.199|18.227|loss / tie / open / loss|loss / tie / open / loss|
|portable|box_drop|2048|37.637|37.065|37.972|37.955|38.152|45.645|26.616|26.755|36.113|open / tie / open / open|loss / tie / loss / loss|
|portable|box_drop|4096|80.207|77.124|80.224|79.077|80.265|96.496|56.151|56.405|76.618|open / tie / open / open|loss / tie / loss / loss|
|portable|string_build|1024|4.204|4.762|4.821|4.763|4.774|6.498|2.329|2.415|4.269|win / tie / open / open|loss / win / loss / loss|
|portable|string_build|2048|8.296|9.326|9.380|9.346|9.347|12.739|4.473|4.698|8.162|win / tie / open / open|loss / win / open / loss|
|portable|string_build|4096|16.127|18.698|18.497|18.538|18.421|25.218|8.870|9.282|16.139|win / tie / open / open|loss / win / open / loss|
|portable|string_find|1024|1.164|3.608|3.583|3.582|3.571|14.639|0.868|0.953|4.078|win / tie / open / open|loss / win / open / loss|
|portable|string_find|2048|2.257|6.958|6.873|6.852|6.870|29.047|1.563|1.771|7.880|win / tie / open / open|loss / win / open / loss|
|portable|string_find|4096|4.284|13.674|13.445|13.456|13.466|57.392|2.930|3.421|15.231|win / tie / open / open|loss / win / open / loss|
|portable|string_split|1024|4.389|6.547|6.493|6.548|6.501|22.653|6.418|6.549|11.198|win / tie / open / open|win / loss / loss / loss|
|portable|string_split|2048|8.504|12.637|12.500|12.697|12.757|44.198|12.635|12.923|22.095|win / tie / open / open|win / loss / loss / loss|
|portable|string_split|4096|16.598|24.483|24.489|24.671|24.655|86.212|25.346|25.439|43.787|win / tie / open / open|win / loss / loss / loss|
|portable|string_replace|1024|8.179|11.702|11.399|11.299|11.506|31.904|8.442|8.447|12.974|win / tie / open / open|win / loss / open / loss|
|portable|string_replace|2048|15.979|23.179|22.087|22.133|22.095|63.444|16.529|16.606|25.801|win / tie / open / open|open / loss / open / loss|
|portable|string_replace|4096|31.654|45.767|53.533|53.750|53.991|134.714|33.231|33.419|51.164|win / tie / open / open|win / loss / loss / loss|
|portable|utf8_validate|1024|5.505|10.289|10.199|11.600|11.556|34.861|4.426|5.927|8.507|win / tie / open / open|loss / tie / open / loss|
|portable|utf8_validate|2048|10.844|20.397|20.339|22.829|22.968|69.372|8.820|11.792|16.944|win / tie / open / open|loss / tie / loss / loss|
|portable|utf8_validate|4096|21.349|40.730|40.633|45.713|45.821|139.161|17.541|23.613|33.989|win / tie / open / open|loss / tie / loss / loss|
|portable|format_interpolate|256|2.031|10.668|11.875|11.473|11.578|12.115|13.409|13.019|12.495|win / win / open / open|win / tie / open / open|
|portable|format_interpolate|512|4.089|21.193|24.250|22.916|22.867|24.185|27.357|26.488|24.964|win / win / open / open|win / tie / open / open|
|portable|format_interpolate|1024|8.478|41.382|46.134|45.606|44.976|46.264|54.306|52.655|49.002|win / win / open / open|win / tie / open / open|
|portable|integer_parse|2048|9.021|10.921|10.957|10.945|10.892|10.919|22.870|23.691|8.725|win / tie / open / open|loss / tie / open / loss|
|portable|integer_parse|4096|17.692|21.881|21.990|21.943|21.895|21.922|45.636|47.106|17.421|win / tie / open / open|open / tie / open / open|
|portable|integer_parse|8192|34.972|43.680|43.779|43.783|43.861|43.651|91.619|93.505|34.887|win / tie / open / open|open / tie / loss / loss|
|portable|float_parse|256|2.607|2.875|15.846|16.185|16.122|17.919|10.957|11.075|2.919|win / tie / open / open|win / tie / open / open|
|portable|float_parse|512|5.201|5.760|31.800|32.233|32.314|35.451|21.518|21.941|5.915|win / tie / open / open|win / tie / loss / loss|
|portable|float_parse|1024|10.425|11.484|63.691|64.031|64.176|72.034|43.350|44.580|11.668|win / tie / open / open|win / tie / open / open|
|portable|json_roundtrip|128|3.167|10.519|23.314|24.840|24.655|29.117|7.607|7.916|4.152|win / win / win / win|win / win / open / open|
|portable|json_roundtrip|256|6.413|20.117|46.154|49.016|48.932|56.842|15.253|15.748|7.852|win / win / open / open|win / win / open / open|
|portable|json_roundtrip|512|12.199|39.063|89.181|95.230|94.599|111.987|29.834|30.827|15.299|win / win / open / open|win / win / loss / loss|
|portable|csv_roundtrip|128|21.584|21.679|37.980|35.702|35.722|38.988|11.993|12.803|21.292|open / win / open / open|loss / loss / open / loss|
|portable|csv_roundtrip|256|42.157|44.313|79.733|74.531|74.608|81.046|23.029|24.677|40.846|win / win / open / open|loss / loss / loss / loss|
|portable|csv_roundtrip|512|82.377|86.021|155.449|141.676|141.866|155.229|46.530|48.961|79.651|win / win / open / open|loss / loss / loss / loss|
|portable|thread_spawn_join|2|25.994|25.928|25.984|25.432|27.388|28.983|26.077|23.555|26.651|open / tie / open / open|open / loss / open / loss|
|portable|thread_spawn_join|4|49.695|52.129|55.576|48.980|51.526|48.874|45.913|46.708|50.041|open / tie / open / open|open / loss / open / loss|
|portable|thread_spawn_join|8|99.485|98.716|97.412|96.911|99.788|97.487|90.073|92.242|98.761|open / tie / open / open|open / loss / open / loss|
|portable|mutex|2048|62.146|63.755|63.106|64.013|64.282|62.410|12.781|12.785|44.686|open / tie / open / open|loss / loss / open / loss|
|portable|mutex|4096|134.698|135.515|137.446|134.927|138.686|130.043|27.113|25.800|93.323|open / tie / open / open|loss / loss / open / loss|
|portable|mutex|8192|263.714|256.090|256.065|260.299|257.824|257.312|51.657|48.685|184.230|open / tie / open / open|loss / loss / loss / loss|
|portable|rwlock|1024|160.379|161.451|159.886|159.224|164.362|160.384|119.154|118.461|53.291|open / tie / open / open|loss / loss / loss / loss|
|portable|rwlock|2048|260.984|283.396|271.442|261.449|258.764|253.359|208.565|193.113|93.459|open / tie / open / open|loss / loss / open / loss|
|portable|rwlock|4096|559.671|568.598|569.434|605.008|568.438|542.095|399.420|418.255|164.620|open / tie / open / open|loss / loss / open / loss|
|portable|atomic_two_threads|4096|189.895|162.639|166.587|182.268|141.565|184.482|112.665|122.352|100.531|open / tie / open / open|loss / loss / open / loss|
|portable|atomic_two_threads|8192|375.675|370.904|341.522|336.877|367.337|371.883|253.039|252.249|175.512|open / tie / open / open|loss / loss / open / loss|
|portable|atomic_two_threads|16384|734.760|752.779|758.989|785.214|781.506|739.504|533.098|510.185|333.073|open / tie / open / open|loss / loss / open / loss|
|portable|bounded_channel|512|119.152|129.769|128.407|131.365|134.517|127.905|103.282|95.953|39.922|open / tie / open / open|loss / loss / open / loss|
|portable|bounded_channel|1024|270.662|260.978|251.386|252.810|260.950|239.370|198.288|186.146|54.034|open / tie / open / open|loss / loss / open / loss|
|portable|bounded_channel|2048|499.793|473.089|505.995|470.031|500.507|564.318|415.755|400.877|86.564|open / tie / open / open|loss / loss / open / loss|
|portable|thread_pool|64|66.827|66.887|88.544|85.786|87.174|88.243|16.987|16.845|17.095|open / open / open / open|loss / loss / open / loss|
|portable|thread_pool|128|123.173|123.407|156.976|157.886|155.454|155.637|17.148|17.108|17.110|open / open / open / open|loss / loss / open / loss|
|portable|thread_pool|256|232.298|228.770|295.031|294.567|297.348|298.700|17.304|17.156|18.464|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sum_1|65536|119.120|121.376|122.980|142.831|147.680|317.874|83.503|76.484|79.061|open / tie / open / open|loss / loss / open / loss|
|portable|parallel_sum_1|131072|229.231|226.876|228.458|272.608|274.601|613.585|167.574|165.698|164.380|open / tie / open / open|loss / loss / open / loss|
|portable|parallel_sum_1|262144|452.752|459.428|456.448|544.357|547.823|1249.258|288.986|278.539|287.421|open / tie / open / open|loss / loss / open / loss|
|portable|parallel_sum_2|65536|92.796|93.324|93.598|117.646|117.898|292.023|67.215|66.195|68.728|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sum_2|131072|157.028|156.856|159.925|204.585|208.400|574.984|119.733|118.457|116.975|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sum_2|262144|283.634|287.197|285.930|381.814|379.997|1096.655|225.016|221.407|216.098|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sum_4|65536|113.530|114.913|110.441|135.147|138.704|321.350|73.016|71.773|73.849|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sum_4|131072|166.548|168.263|165.927|215.059|214.669|598.000|119.376|118.170|117.292|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sum_4|262144|273.587|279.459|270.573|377.920|375.423|1104.465|197.280|197.552|203.030|open / open / open / open|loss / loss / open / loss|
|portable|parallel_sort_2|2048|84.654|85.103|84.883|86.802|86.612|91.765|42.137|42.852|31.374|open / open / open / open|loss / loss / loss / loss|
|portable|parallel_sort_2|4096|145.530|144.979|144.916|148.711|149.059|157.392|71.978|73.098|47.133|open / tie / open / open|loss / loss / open / loss|
|portable|parallel_sort_2|8192|273.688|276.452|274.393|279.053|281.723|298.524|134.263|136.025|80.636|open / open / open / open|loss / loss / open / loss|
|portable|async_spawn_yield|128|62.101|58.894|120.397|126.205|120.412|118.784|1.034|1.004|23.699|open / tie / open / open|loss / loss / open / loss|
|portable|async_spawn_yield|256|110.943|109.490|238.189|231.177|246.841|234.282|1.941|1.955|45.864|open / tie / open / open|loss / loss / open / loss|
|portable|async_spawn_yield|512|206.970|208.224|420.486|415.834|421.744|432.937|3.438|3.590|84.419|open / tie / open / open|loss / loss / loss / loss|
|portable|cancel_child|512|88.227|87.226|122.875|113.508|122.215|126.599|14.357|14.882|17.052|open / tie / open / open|loss / loss / open / loss|
|portable|cancel_child|1024|213.985|246.168|313.177|321.923|349.351|329.246|22.418|22.819|32.880|open / tie / open / open|loss / loss / loss / loss|
|portable|cancel_child|2048|297.550|299.355|407.577|413.344|421.473|423.594|17.489|18.411|29.030|open / tie / open / open|loss / loss / loss / loss|
|portable|buffered_lines|512|102.047|85.392|82.249|82.250|70.925|158.173|48.801|41.982|51.620|open / tie / open / open|loss / loss / open / loss|
|portable|buffered_lines|1024|114.824|108.916|103.584|111.346|108.392|205.158|45.103|44.815|57.801|open / tie / open / open|loss / loss / open / loss|
|portable|buffered_lines|2048|230.499|232.551|210.051|233.173|253.402|438.067|73.205|87.882|109.780|open / tie / open / open|loss / loss / open / loss|
|portable|file_roundtrip|32768|70.132|69.368|72.027|103.858|98.952|260.503|61.505|56.553|50.584|open / tie / open / open|open / loss / open / loss|
|portable|file_roundtrip|65536|92.702|96.224|97.203|147.974|144.955|440.202|73.311|78.207|56.156|open / tie / open / open|loss / loss / loss / loss|
|portable|file_roundtrip|131072|162.822|165.198|164.008|265.583|279.952|890.932|129.007|126.627|80.512|open / tie / open / open|loss / loss / loss / loss|
|portable|directory_roundtrip|4|112.997|105.821|109.112|110.467|102.844|105.601|107.840|108.467|109.973|open / tie / open / open|open / loss / open / loss|
|portable|directory_roundtrip|8|159.696|167.617|178.322|157.224|177.587|178.003|164.162|152.990|168.018|open / tie / open / open|open / loss / open / loss|
|portable|directory_roundtrip|16|381.546|380.161|367.228|361.737|348.496|348.974|362.895|371.236|371.194|open / tie / open / open|open / loss / open / loss|
|portable|tcp_echo|8|74.269|73.785|73.961|72.324|76.013|79.816|70.117|77.995|76.623|open / tie / open / open|open / loss / loss / loss|
|portable|tcp_echo|16|89.780|86.098|86.862|91.657|85.916|85.110|88.417|87.950|85.446|open / tie / open / open|open / loss / loss / loss|
|portable|tcp_echo|32|159.845|155.510|164.399|167.506|169.792|167.642|160.309|158.261|168.667|open / tie / open / open|open / loss / loss / loss|
|portable|udp_echo|16|90.805|95.578|89.124|94.538|90.825|96.117|73.408|73.862|72.302|open / tie / open / open|loss / loss / loss / loss|
|portable|udp_echo|32|118.291|125.699|123.428|127.894|116.250|129.982|87.911|92.857|91.565|open / tie / open / open|open / loss / loss / loss|
|portable|udp_echo|64|190.968|221.281|203.701|198.770|190.198|201.389|156.997|163.042|161.974|open / tie / open / open|open / loss / loss / loss|
|portable|sqlite_insert_sum|64|87.649|91.667|92.270|84.741|89.209|82.592|84.474|96.440|83.701|open / tie / open / open|open / tie / open / open|
|portable|sqlite_insert_sum|128|134.418|129.210|121.277|125.932|126.510|121.331|118.583|124.095|126.237|open / tie / open / open|open / tie / open / open|
|portable|sqlite_insert_sum|256|247.159|232.913|227.404|243.119|225.553|235.929|218.828|237.076|228.536|open / tie / open / open|open / tie / loss / loss|
|portable|process_status|1|546.795|562.161|547.287|538.430|562.969|594.880|543.343|539.714|539.712|open / tie / open / open|open / loss / open / loss|
|portable|process_status|2|1328.780|1505.223|1288.073|1544.117|1378.603|1471.762|1536.044|1295.899|1269.600|open / tie / open / open|open / loss / open / loss|
|portable|process_status|4|2092.573|2233.943|2255.800|2262.301|2256.541|2381.751|2142.218|2034.741|2480.216|open / tie / open / open|open / loss / open / loss|
|portable|http_parse|32|26.968|32.395|49.507|50.963|49.798|135.429|7.621|8.211|12.153|open / tie / open / open|loss / loss / open / loss|
|portable|http_parse|64|49.873|61.097|91.668|98.834|92.921|241.977|14.898|14.660|23.978|open / tie / open / open|loss / loss / open / loss|
|portable|http_parse|128|101.489|109.174|188.753|194.422|212.943|502.602|27.966|31.007|46.167|open / tie / open / open|loss / loss / open / loss|
|portable|future_poll|512|12.731|12.111|175.615|173.361|172.205|168.178|0.933|1.536|27.983|open / tie / open / open|loss / loss / open / loss|
|portable|future_poll|1024|24.224|24.556|350.523|372.926|394.152|395.089|1.949|3.737|57.643|open / tie / open / open|loss / loss / open / loss|
|portable|future_poll|2048|38.397|38.268|664.501|651.707|676.457|658.318|3.658|5.700|111.045|open / tie / open / open|loss / loss / open / loss|
|portable|mutex_two_threads|1024|170.210|160.832|177.470|165.273|169.873|153.557|115.519|108.235|87.049|open / tie / open / open|loss / loss / open / loss|
|portable|mutex_two_threads|2048|309.688|315.744|303.311|317.043|307.459|306.909|203.739|199.185|148.516|open / tie / open / open|loss / loss / open / loss|
|portable|mutex_two_threads|4096|648.249|641.270|653.555|651.728|652.794|620.613|384.603|351.210|281.481|open / tie / open / open|loss / loss / open / loss|
|native|integer_mix|8192|13.101|13.087|13.107|13.106|13.123|13.109|13.101|13.060|13.113|open / tie / open / open|open / tie / open / open|
|native|integer_mix|16384|26.141|26.142|26.322|26.201|26.196|26.148|26.291|26.259|26.133|open / tie / open / open|open / tie / open / open|
|native|integer_mix|32768|52.341|52.288|52.287|52.347|52.340|52.338|52.288|52.505|52.334|open / tie / open / open|open / tie / open / open|
|native|float_recurrence|4096|9.782|9.797|9.769|9.769|9.755|9.767|9.787|9.800|9.784|open / tie / open / open|open / tie / open / open|
|native|float_recurrence|8192|19.621|19.615|19.636|19.622|19.687|19.731|19.598|19.630|19.619|open / tie / open / open|open / tie / open / open|
|native|float_recurrence|16384|39.221|39.234|39.434|39.292|39.455|39.494|39.262|39.545|39.287|open / tie / open / open|open / tie / open / open|
|native|vector_add|4096|4.112|4.090|4.117|8.880|8.971|31.296|6.664|4.652|4.689|open / tie / open / open|win / tie / open / open|
|native|vector_add|8192|8.872|8.864|8.954|18.039|18.078|63.037|13.366|9.685|9.665|open / tie / open / open|win / tie / open / open|
|native|vector_add|16384|17.677|17.627|17.576|36.163|35.894|125.534|27.178|19.100|19.250|open / tie / open / open|win / tie / open / open|
|native|dot_product|4096|3.557|3.552|3.555|8.220|8.220|30.656|6.076|4.023|4.037|open / tie / open / open|win / tie / open / open|
|native|dot_product|8192|7.269|7.263|7.246|16.401|16.494|61.353|11.984|8.042|8.041|open / tie / open / open|win / tie / open / open|
|native|dot_product|16384|14.461|14.459|14.469|33.040|32.852|122.507|23.955|16.031|16.140|open / tie / open / open|win / tie / open / open|
|native|matrix_multiply|16|1.457|1.469|1.467|3.567|3.762|5.163|1.997|1.494|2.187|open / tie / open / open|win / tie / open / open|
|native|matrix_multiply|32|9.736|9.731|9.669|28.034|28.033|38.737|14.454|9.822|18.398|open / tie / open / open|open / tie / open / open|
|native|matrix_multiply|64|81.761|81.865|81.499|217.291|216.249|262.025|113.608|80.969|143.475|open / tie / open / open|open / tie / open / open|
|native|integer_reduction|32768|3.382|3.329|3.353|17.794|17.914|17.499|15.787|4.778|4.919|open / tie / open / open|win / tie / open / open|
|native|integer_reduction|65536|6.870|6.828|6.831|36.034|35.879|34.911|31.881|9.468|9.885|open / tie / open / open|win / tie / open / open|
|native|integer_reduction|131072|13.406|13.571|13.564|74.394|74.929|70.351|63.348|19.026|19.543|open / tie / open / open|win / tie / open / open|
|native|midpoint_integral|8192|9.883|9.874|9.914|9.979|9.934|9.859|8.747|9.939|10.006|open / tie / open / open|loss / tie / open / loss|
|native|midpoint_integral|16384|19.954|20.055|19.862|20.051|19.968|19.994|17.467|20.248|19.924|open / tie / open / open|loss / tie / open / loss|
|native|midpoint_integral|32768|39.419|39.506|39.542|39.456|39.455|39.563|34.911|39.868|39.554|open / tie / open / open|loss / tie / open / loss|
|native|polynomial|8192|9.108|9.109|9.085|9.867|9.898|9.829|9.179|9.109|9.039|open / tie / open / open|open / tie / open / open|
|native|polynomial|16384|18.214|18.245|18.213|19.528|19.570|19.675|18.246|18.140|18.255|open / tie / open / open|open / tie / open / open|
|native|polynomial|32768|36.297|36.511|36.267|39.161|39.205|39.017|36.369|36.243|36.410|open / tie / open / open|open / tie / open / open|
|native|mandelbrot|16|7.935|7.936|7.934|8.004|8.000|7.995|7.827|7.945|7.923|open / tie / open / open|open / tie / open / open|
|native|mandelbrot|32|31.455|31.585|31.636|31.679|31.612|31.541|31.128|31.527|31.599|open / tie / open / open|open / tie / open / open|
|native|mandelbrot|64|128.610|128.968|128.860|128.133|127.718|128.613|128.127|128.482|127.767|open / tie / open / open|open / tie / open / open|
|native|harmonic_oscillator|4096|15.224|15.199|15.263|15.197|15.237|15.215|15.200|15.244|15.211|open / tie / open / open|open / tie / open / open|
|native|harmonic_oscillator|8192|30.513|30.555|30.507|30.506|30.484|30.496|30.520|30.540|30.526|open / tie / open / open|open / tie / open / open|
|native|harmonic_oscillator|16384|61.101|61.128|61.052|61.031|61.389|61.106|61.053|61.052|61.074|open / tie / open / open|open / tie / open / open|
|native|simd_u32x4|4096|12.459|12.462|12.476|12.474|12.477|12.481|12.393|12.572|12.463|open / tie / open / open|open / tie / open / open|
|native|simd_u32x4|8192|24.999|24.973|25.165|25.194|25.162|24.996|24.889|24.974|25.068|open / tie / open / open|open / tie / open / open|
|native|simd_u32x4|16384|49.980|49.962|50.053|49.989|50.015|49.983|49.633|50.002|50.053|open / tie / open / open|open / tie / open / open|
|native|heapsort|1024|30.687|30.093|30.741|38.368|38.615|34.164|31.202|19.540|19.774|open / tie / open / open|loss / tie / open / loss|
|native|heapsort|2048|97.287|96.300|97.336|105.712|105.725|105.088|94.495|46.284|46.453|open / tie / open / open|loss / tie / open / loss|
|native|heapsort|4096|229.237|228.516|230.139|235.320|235.633|244.855|226.869|106.911|107.066|open / tie / open / open|loss / tie / open / loss|
|native|binary_search|4096|1.190|1.189|1.188|2.916|2.939|13.968|1.236|1.068|1.201|open / tie / open / open|loss / tie / open / loss|
|native|binary_search|8192|2.349|2.351|2.348|6.575|6.580|27.298|2.416|2.206|2.365|open / tie / open / open|loss / tie / open / loss|
|native|binary_search|16384|3.982|3.985|4.001|12.979|13.029|53.864|4.140|3.833|4.013|open / tie / open / open|loss / tie / open / loss|
|native|linear_search|1024|14.073|14.145|14.078|21.039|21.025|23.871|6.677|14.041|14.071|open / tie / open / open|loss / tie / open / loss|
|native|linear_search|2048|27.263|27.265|27.503|41.122|41.017|46.727|12.193|27.260|27.271|open / tie / open / open|loss / tie / open / loss|
|native|linear_search|4096|56.031|56.200|56.039|85.072|85.049|96.689|22.777|56.000|56.232|open / tie / open / open|loss / tie / open / loss|
|native|breadth_first|2048|8.366|8.373|8.322|9.794|9.810|23.608|11.925|7.555|7.754|open / tie / open / open|open / tie / open / open|
|native|breadth_first|4096|18.917|18.850|18.803|24.732|25.066|55.374|24.495|16.681|15.715|open / tie / open / open|loss / tie / open / loss|
|native|breadth_first|8192|54.145|52.579|51.989|68.519|68.548|119.451|52.763|54.279|45.533|open / tie / open / open|loss / tie / open / loss|
|native|shortest_path_dag|4096|10.562|10.692|10.604|12.312|12.349|21.428|7.329|8.065|9.221|open / tie / open / open|loss / tie / open / loss|
|native|shortest_path_dag|8192|21.105|21.184|21.154|24.639|24.671|42.382|14.649|16.051|18.970|open / tie / open / open|loss / tie / open / loss|
|native|shortest_path_dag|16384|42.250|42.258|42.397|49.232|49.199|84.854|29.279|32.223|38.031|open / tie / open / open|loss / tie / open / loss|
|native|tree_depth_first|4096|13.876|13.839|13.956|16.113|16.235|28.167|5.584|10.232|8.229|open / tie / open / open|loss / tie / open / loss|
|native|tree_depth_first|8192|28.300|28.400|27.991|32.271|32.365|56.336|11.333|20.052|16.982|open / tie / open / open|loss / tie / open / loss|
|native|tree_depth_first|16384|56.474|56.339|56.704|65.105|64.925|112.953|23.039|39.169|32.845|open / tie / open / open|loss / tie / open / loss|
|native|substring_scan|8192|11.849|11.864|11.857|13.309|13.388|34.054|5.672|5.743|3.560|open / tie / open / open|loss / tie / open / loss|
|native|substring_scan|16384|23.746|23.578|23.697|26.161|26.991|67.770|11.293|11.102|6.959|open / tie / open / open|loss / tie / open / loss|
|native|substring_scan|32768|47.091|47.754|47.131|52.698|52.809|135.106|22.231|22.128|14.240|open / tie / open / open|loss / tie / open / loss|
|native|levenshtein|64|5.157|5.154|5.154|9.297|9.229|9.775|6.335|2.765|3.526|open / tie / open / open|loss / tie / open / loss|
|native|levenshtein|128|20.296|20.205|20.240|37.106|37.208|38.201|25.931|11.432|13.987|open / tie / open / open|loss / tie / open / loss|
|native|levenshtein|256|78.869|79.249|78.973|147.722|148.655|150.197|104.956|74.385|59.554|open / tie / open / open|loss / tie / open / loss|
|native|stable_filter|8192|8.928|8.990|8.968|31.275|31.038|51.930|8.874|5.493|5.426|open / tie / open / open|loss / tie / open / loss|
|native|stable_filter|16384|18.484|18.461|18.457|62.906|62.627|103.476|17.582|11.557|11.309|open / tie / open / open|loss / tie / open / loss|
|native|stable_filter|32768|37.025|37.045|36.817|126.104|125.685|205.799|34.919|22.922|22.715|open / tie / open / open|loss / tie / open / loss|
|native|allocate_32b|1024|6.268|6.285|6.312|6.346|6.302|14.035|5.291|5.299|7.583|open / tie / open / open|loss / tie / open / loss|
|native|allocate_32b|2048|12.495|12.477|12.484|12.679|12.663|28.237|10.591|10.592|15.046|open / tie / open / open|loss / tie / open / loss|
|native|allocate_32b|4096|24.343|24.409|24.437|25.336|25.276|58.382|21.423|21.386|30.476|open / tie / open / open|loss / tie / open / loss|
|native|allocate_256kib|512|9.536|9.722|9.649|8.866|8.900|12.053|8.128|8.276|9.187|open / tie / open / open|loss / tie / open / loss|
|native|allocate_256kib|1024|19.320|19.430|19.331|17.754|18.044|24.211|16.286|16.309|18.468|open / tie / open / open|loss / tie / open / loss|
|native|allocate_256kib|2048|38.537|38.661|37.684|36.053|35.313|47.685|32.782|33.271|36.856|open / tie / open / open|loss / tie / open / loss|
|native|byte_reallocation|16384|15.533|15.505|15.508|15.613|15.457|62.368|9.642|7.831|9.963|open / tie / open / open|loss / tie / open / loss|
|native|byte_reallocation|32768|30.925|30.824|30.855|31.010|30.798|125.631|19.000|15.443|19.893|open / tie / open / open|loss / tie / open / loss|
|native|byte_reallocation|65536|61.699|61.468|61.404|61.572|61.419|253.732|38.142|30.770|44.490|open / tie / open / open|loss / tie / open / loss|
|native|arena_slots|1024|16.009|15.991|15.902|15.972|15.986|15.900|3.227|1.536|1.674|open / tie / open / open|loss / loss / open / loss|
|native|arena_slots|2048|31.809|31.707|31.851|31.730|31.735|31.841|6.413|3.057|3.326|open / tie / open / open|loss / loss / open / loss|
|native|arena_slots|4096|63.516|63.452|63.618|63.453|63.391|63.629|12.896|6.357|8.370|open / tie / open / open|loss / loss / open / loss|
|native|memory_copy|65536|11.112|11.110|11.202|11.254|11.115|11.184|11.393|11.508|11.909|open / tie / open / open|open / loss / open / loss|
|native|memory_copy|131072|21.854|21.865|21.815|21.845|21.773|22.064|22.548|22.523|22.232|open / tie / open / open|win / loss / open / loss|
|native|memory_copy|262144|131.986|131.830|131.278|132.707|132.975|132.744|132.313|132.035|131.812|open / tie / open / open|open / loss / open / loss|
|native|memory_fill|65536|8.550|8.536|8.547|8.557|8.500|8.539|8.559|8.579|8.644|open / tie / open / open|open / loss / open / loss|
|native|memory_fill|131072|16.984|16.998|17.038|17.054|17.030|17.087|17.124|16.940|17.110|open / tie / open / open|open / loss / open / loss|
|native|memory_fill|262144|33.877|33.918|33.928|33.833|33.948|33.982|33.974|34.076|33.915|open / tie / open / open|open / loss / open / loss|
|native|sequential_read|4096|49.008|47.418|49.986|48.896|48.719|59.056|16.367|27.539|28.282|open / tie / open / open|loss / tie / open / loss|
|native|sequential_read|8192|97.363|96.089|96.604|98.533|98.623|116.441|33.297|55.685|55.203|open / tie / open / open|loss / tie / open / loss|
|native|sequential_read|16384|191.252|188.596|186.774|196.401|196.238|231.131|66.649|108.448|109.095|open / tie / open / open|loss / tie / open / loss|
|native|random_read|4096|58.533|58.735|58.920|57.767|58.126|68.614|29.371|37.408|34.228|open / tie / open / open|loss / tie / open / loss|
|native|random_read|8192|119.370|119.875|115.742|115.702|116.804|136.798|62.691|75.907|85.087|open / tie / open / open|loss / tie / open / loss|
|native|random_read|16384|227.168|225.163|222.365|230.937|232.474|268.315|138.961|155.289|167.927|open / tie / open / open|loss / tie / open / loss|
|native|pointer_chase|2048|49.829|49.875|49.659|50.527|50.503|55.533|49.507|49.744|49.832|open / tie / open / open|open / tie / open / open|
|native|pointer_chase|4096|100.216|99.666|99.172|100.857|101.448|110.421|99.138|99.258|99.173|open / tie / open / open|open / tie / open / open|
|native|pointer_chase|8192|304.577|304.772|303.535|309.639|308.842|324.471|301.594|300.914|302.822|open / tie / open / open|open / tie / open / open|
|native|stack_histogram|16384|8.787|8.826|8.901|8.819|8.806|8.800|6.916|5.094|5.307|open / tie / open / open|loss / tie / open / loss|
|native|stack_histogram|32768|17.532|17.497|17.577|17.528|17.542|17.639|13.986|10.409|10.050|open / tie / open / open|loss / tie / open / loss|
|native|stack_histogram|65536|34.975|34.984|34.984|34.984|35.035|34.985|27.663|20.901|20.439|open / tie / open / open|loss / tie / open / loss|
|native|heap_churn|512|7.145|7.151|7.210|8.670|8.706|17.165|4.993|5.094|7.948|open / tie / open / open|loss / loss / open / loss|
|native|heap_churn|1024|32.673|32.605|32.782|35.464|35.424|50.039|27.569|27.865|32.852|open / tie / open / open|loss / loss / open / loss|
|native|heap_churn|2048|70.739|70.574|70.848|74.314|74.007|101.055|60.910|61.693|70.851|open / tie / open / open|loss / loss / open / loss|
|native|linear_search_miss|1024|18.435|18.444|18.481|27.466|27.496|30.409|8.298|18.413|18.267|open / tie / open / open|loss / tie / open / loss|
|native|linear_search_miss|2048|36.297|35.956|36.037|54.282|54.280|59.864|15.093|36.055|36.099|open / tie / open / open|loss / tie / open / loss|
|native|linear_search_miss|4096|71.696|71.296|71.141|107.695|108.953|119.549|29.380|71.551|71.129|open / tie / open / open|loss / tie / open / loss|
|native|matrix_transposed|16|1.553|1.545|1.552|1.734|1.741|3.131|1.453|1.269|1.267|open / tie / open / open|loss / tie / open / loss|
|native|matrix_transposed|32|9.647|9.609|9.550|10.846|10.717|16.439|10.317|9.363|9.369|open / tie / open / open|loss / tie / open / loss|
|native|matrix_transposed|64|85.102|85.220|85.230|89.797|89.773|112.323|79.437|83.643|85.861|open / tie / open / open|loss / tie / open / loss|
|native|vec_growth|8192|9.562|9.543|9.484|10.397|10.449|30.682|7.845|8.297|7.807|open / tie / open / open|loss / tie / loss / loss|
|native|vec_growth|16384|18.799|19.032|18.875|20.552|20.613|61.296|15.200|15.317|15.576|open / tie / open / open|loss / tie / open / loss|
|native|vec_growth|32768|37.195|37.764|37.648|40.970|40.960|123.856|30.467|30.743|29.913|open / tie / open / open|loss / tie / open / loss|
|native|vec_borrowed|8192|9.271|9.280|9.233|10.241|10.249|30.681|7.717|7.606|7.731|open / tie / open / open|loss / tie / open / loss|
|native|vec_borrowed|16384|18.537|18.577|18.565|20.506|20.429|61.270|15.157|15.404|15.118|open / tie / open / open|loss / tie / open / loss|
|native|vec_borrowed|32768|36.742|37.550|37.973|40.873|40.855|123.335|30.573|30.037|30.037|win / tie / open / open|loss / tie / open / loss|
|native|vec_owned|8192|9.291|9.502|9.289|10.308|10.218|30.618|7.737|7.599|7.759|open / tie / open / open|loss / tie / open / loss|
|native|vec_owned|16384|18.384|18.586|18.644|20.538|20.431|61.281|15.075|15.068|15.552|open / tie / open / open|loss / tie / loss / loss|
|native|vec_owned|32768|37.277|37.661|37.652|40.883|40.971|123.541|30.484|29.889|29.743|open / tie / open / open|loss / tie / loss / loss|
|native|hashmap_lookup|1024|8.624|12.112|11.661|11.733|11.700|25.292|5.134|5.324|18.824|win / tie / open / open|loss / loss / open / loss|
|native|hashmap_lookup|2048|21.788|33.263|28.958|28.549|28.037|58.661|13.005|14.097|38.533|win / tie / open / open|loss / loss / open / loss|
|native|hashmap_lookup|4096|56.705|79.942|72.826|71.802|70.709|128.668|37.302|49.023|77.273|win / tie / open / open|loss / loss / loss / loss|
|native|hashmap_remove|1024|12.140|16.399|14.556|16.159|16.102|28.575|5.046|5.351|21.447|win / tie / open / open|loss / loss / loss / loss|
|native|hashmap_remove|2048|32.264|47.105|37.429|46.983|47.019|66.073|14.649|12.822|43.069|win / tie / open / open|loss / loss / loss / loss|
|native|hashmap_remove|4096|91.497|114.616|101.615|116.136|115.737|155.686|52.456|36.084|86.099|win / tie / open / open|loss / loss / loss / loss|
|native|hashset|1024|9.628|10.379|9.599|9.993|9.951|24.360|8.184|7.393|25.447|win / tie / open / open|loss / loss / loss / loss|
|native|hashset|2048|47.528|45.242|27.545|34.388|33.938|61.227|37.438|22.673|51.198|open / tie / open / open|loss / loss / open / loss|
|native|hashset|4096|122.600|121.669|108.235|107.582|109.079|160.343|102.526|93.845|102.480|open / tie / open / open|loss / loss / open / loss|
|native|treemap|512|37.232|40.114|47.367|47.938|46.867|52.805|60.948|61.715|23.910|win / tie / open / open|loss / loss / open / loss|
|native|treemap|1024|93.374|94.311|113.389|116.829|116.036|124.619|134.836|136.818|71.716|open / tie / open / open|loss / loss / open / loss|
|native|treemap|2048|201.924|212.565|261.271|264.892|267.787|276.704|289.060|298.679|158.797|win / tie / open / open|loss / loss / open / loss|
|native|treeset|512|43.229|38.508|48.830|52.289|52.195|54.709|87.062|89.680|29.169|loss / tie / open / loss|loss / loss / open / loss|
|native|treeset|1024|104.677|95.680|122.272|128.050|125.479|131.424|202.976|206.330|89.656|loss / tie / open / loss|loss / loss / loss / loss|
|native|treeset|2048|225.391|208.623|268.983|279.140|279.148|292.645|459.262|506.620|211.629|loss / tie / open / loss|loss / loss / open / loss|
|native|deque|2048|7.105|10.260|10.244|10.734|10.666|20.794|2.511|2.284|5.084|win / tie / open / open|loss / loss / open / loss|
|native|deque|4096|14.565|22.053|21.481|22.456|22.283|42.225|4.997|4.510|10.240|win / tie / open / open|loss / loss / open / loss|
|native|deque|8192|29.888|44.978|45.037|46.270|46.742|81.663|9.919|8.973|20.404|win / tie / open / open|loss / loss / loss / loss|
|native|binary_heap|1024|18.547|18.416|47.587|55.485|55.271|54.583|28.237|24.003|21.267|open / tie / open / open|win / tie / open / open|
|native|binary_heap|2048|48.390|47.871|122.138|134.854|134.887|132.914|96.192|52.258|49.702|open / tie / open / open|open / tie / open / open|
|native|binary_heap|4096|116.362|118.662|270.280|297.888|297.013|298.159|224.920|97.947|113.048|open / tie / open / open|loss / tie / loss / loss|
|native|sort_dedup|1024|4.138|25.291|17.077|19.442|18.849|21.815|33.134|34.335|8.885|win / tie / open / open|win / tie / open / open|
|native|sort_dedup|2048|7.499|87.206|80.520|85.001|83.005|85.129|80.757|84.722|17.545|win / tie / open / open|win / tie / loss / loss|
|native|sort_dedup|4096|13.509|191.277|194.743|203.467|205.185|211.025|180.262|189.344|37.810|win / tie / open / open|win / tie / loss / loss|
|native|direct_call|32768|52.372|52.528|52.425|52.565|52.354|52.426|34.969|52.519|52.274|open / tie / open / open|loss / tie / open / loss|
|native|direct_call|65536|105.250|105.333|104.730|104.730|104.856|104.744|69.784|104.744|105.230|open / tie / open / open|loss / tie / loss / loss|
|native|direct_call|131072|210.148|209.981|209.978|209.949|209.960|209.900|139.550|209.558|209.442|open / tie / open / open|loss / tie / open / loss|
|native|indirect_call|32768|52.460|52.445|52.429|52.534|52.499|52.428|43.609|52.446|52.569|open / tie / open / open|loss / tie / loss / loss|
|native|indirect_call|65536|104.951|105.351|104.945|105.072|105.393|105.098|87.248|104.672|105.708|open / tie / open / open|loss / tie / loss / loss|
|native|indirect_call|131072|210.406|210.160|209.654|209.689|209.698|209.950|174.930|210.296|210.328|open / tie / open / open|loss / tie / open / loss|
|native|generic_trait|32768|35.099|35.016|35.002|34.969|34.946|34.994|43.577|34.912|35.132|open / tie / open / open|open / tie / open / open|
|native|generic_trait|65536|70.121|70.010|69.932|70.090|69.966|70.031|87.197|69.890|70.554|open / tie / open / open|open / tie / loss / loss|
|native|generic_trait|131072|140.741|139.901|139.655|141.086|140.083|141.981|174.357|140.476|139.891|open / tie / open / open|open / tie / open / open|
|native|dynamic_trait|32768|43.964|43.632|44.379|43.840|43.685|43.879|43.940|43.949|43.998|open / tie / open / open|open / tie / open / open|
|native|dynamic_trait|65536|87.393|87.193|87.272|87.196|87.178|87.265|87.556|87.171|87.772|open / tie / open / open|open / tie / open / open|
|native|dynamic_trait|131072|175.632|174.389|174.392|174.370|175.544|175.677|174.375|174.216|174.376|open / tie / open / open|open / tie / open / open|
|native|closure|32768|35.056|34.987|35.023|35.073|35.084|35.010|43.617|34.953|35.100|open / tie / open / open|open / tie / loss / loss|
|native|closure|65536|69.896|69.894|69.882|70.112|70.137|70.059|87.171|69.885|70.132|open / tie / open / open|open / tie / loss / loss|
|native|closure|131072|139.667|140.797|140.171|140.447|140.942|140.061|173.887|140.121|140.898|open / tie / open / open|open / tie / open / open|
|native|iterator_fused|8192|8.793|8.869|8.778|8.789|8.862|8.780|8.511|8.943|8.029|open / tie / open / open|loss / tie / open / loss|
|native|iterator_fused|16384|17.618|17.711|17.660|17.543|17.539|17.543|17.071|17.745|16.095|open / tie / open / open|loss / tie / open / loss|
|native|iterator_fused|32768|35.417|35.121|35.089|35.387|35.227|35.090|34.271|34.178|32.029|open / tie / open / open|loss / tie / open / loss|
|native|iterator_stored|8192|13.601|13.601|13.610|13.629|13.595|13.659|8.517|8.405|182.637|open / tie / open / open|loss / tie / open / loss|
|native|iterator_stored|16384|27.235|27.136|27.273|27.212|27.209|27.192|17.033|16.927|368.143|open / tie / open / open|loss / tie / open / loss|
|native|iterator_stored|32768|54.510|54.501|54.428|54.583|54.405|54.391|34.278|34.019|733.201|open / tie / open / open|loss / tie / loss / loss|
|native|enum_match|8192|16.102|16.100|16.073|16.002|15.971|15.978|12.334|13.870|16.550|open / tie / open / open|loss / tie / open / loss|
|native|enum_match|16384|32.033|31.971|32.035|32.206|31.900|31.946|25.018|27.754|33.239|open / tie / open / open|loss / tie / open / loss|
|native|enum_match|32768|63.901|63.975|63.863|64.045|63.784|64.180|49.475|55.486|66.468|open / tie / open / open|loss / tie / open / loss|
|native|option_result|8192|11.162|11.374|11.165|11.849|11.892|10.547|8.980|9.790|9.558|open / tie / open / open|loss / tie / open / loss|
|native|option_result|16384|22.557|22.725|22.405|23.947|23.911|21.542|18.086|19.698|19.402|open / tie / open / open|loss / tie / open / loss|
|native|option_result|32768|45.727|45.685|46.365|47.687|47.443|42.227|36.648|36.896|36.070|open / tie / open / open|loss / tie / open / loss|
|native|box_drop|1024|19.109|19.170|18.507|18.508|18.422|23.627|13.239|13.151|18.287|open / tie / open / open|loss / tie / loss / loss|
|native|box_drop|2048|38.387|38.086|37.542|37.552|37.668|47.725|26.186|26.402|37.062|open / tie / open / open|loss / tie / open / loss|
|native|box_drop|4096|80.636|80.388|78.626|80.835|79.447|102.550|56.750|56.614|78.205|open / tie / open / open|loss / tie / open / loss|
|native|string_build|1024|4.132|5.103|4.851|4.889|4.843|6.476|2.628|1.920|4.069|win / tie / open / open|loss / win / open / loss|
|native|string_build|2048|8.169|9.847|9.449|9.430|9.400|12.732|4.937|3.787|7.773|win / tie / open / open|loss / win / open / loss|
|native|string_build|4096|16.063|19.264|18.612|18.709|18.685|25.335|9.632|7.339|14.951|win / tie / open / open|loss / win / loss / loss|
|native|string_find|1024|1.160|3.573|3.566|3.594|3.588|16.367|0.952|0.962|4.094|win / tie / open / open|loss / win / loss / loss|
|native|string_find|2048|2.219|6.986|6.877|6.929|6.885|32.199|1.665|1.777|8.049|win / tie / open / open|loss / win / open / loss|
|native|string_find|4096|4.254|13.445|13.468|13.546|13.516|63.854|3.217|3.393|15.851|win / tie / open / open|loss / win / loss / loss|
|native|string_split|1024|4.418|6.460|6.506|6.547|6.503|22.080|6.553|6.775|11.581|win / tie / open / open|win / loss / open / loss|
|native|string_split|2048|8.487|12.524|12.535|12.495|12.624|43.863|12.828|12.986|23.065|win / tie / open / open|win / loss / loss / loss|
|native|string_split|4096|16.805|24.556|24.839|24.692|24.730|86.685|25.365|26.446|45.970|win / tie / open / open|win / loss / loss / loss|
|native|string_replace|1024|8.243|11.473|11.298|11.312|11.291|31.502|8.783|7.993|12.530|win / tie / open / open|open / loss / open / loss|
|native|string_replace|2048|16.050|22.725|22.018|22.401|22.201|62.542|17.153|15.394|25.689|win / tie / open / open|open / loss / open / loss|
|native|string_replace|4096|31.713|44.892|52.685|54.629|54.221|133.208|33.976|31.539|48.502|win / tie / open / open|open / loss / open / loss|
|native|utf8_validate|1024|5.302|10.223|10.212|11.349|11.286|39.986|4.725|5.533|8.129|win / tie / open / open|loss / tie / open / loss|
|native|utf8_validate|2048|10.491|20.380|20.335|22.514|22.472|78.839|9.222|11.228|16.187|win / tie / open / open|loss / tie / open / loss|
|native|utf8_validate|4096|21.179|40.833|41.279|45.172|45.232|158.355|18.572|22.240|32.494|win / tie / open / open|loss / tie / open / loss|
|native|format_interpolate|256|2.055|9.789|12.234|11.605|11.682|11.581|13.618|13.585|12.845|win / win / open / open|win / tie / loss / loss|
|native|format_interpolate|512|4.059|19.696|24.407|23.185|22.846|23.338|27.192|27.208|25.912|win / win / open / open|win / tie / loss / loss|
|native|format_interpolate|1024|8.251|38.057|47.743|45.881|45.567|45.883|54.960|52.421|50.363|win / win / open / open|win / tie / loss / loss|
|native|integer_parse|2048|7.238|11.145|11.132|11.210|11.290|11.196|22.343|22.959|9.273|win / tie / open / open|win / tie / open / open|
|native|integer_parse|4096|14.324|22.308|22.249|22.241|22.344|22.278|44.736|45.940|18.518|win / tie / open / open|win / tie / loss / loss|
|native|integer_parse|8192|28.790|44.640|44.517|44.574|44.525|44.678|90.319|91.384|36.857|win / tie / open / open|win / tie / loss / loss|
|native|float_parse|256|2.587|2.834|15.810|16.007|15.957|17.406|10.836|10.780|2.948|win / tie / open / open|win / tie / loss / loss|
|native|float_parse|512|5.138|5.667|31.431|32.380|31.975|35.073|21.468|21.559|5.863|win / tie / open / open|win / tie / open / open|
|native|float_parse|1024|10.272|11.291|63.227|63.764|63.727|69.823|43.137|43.205|11.632|win / tie / open / open|win / tie / loss / loss|
|native|json_roundtrip|128|3.114|10.902|23.866|24.707|24.814|29.054|7.971|7.716|4.400|win / win / win / win|win / win / open / open|
|native|json_roundtrip|256|6.155|20.782|46.087|48.847|49.124|57.246|15.465|15.600|8.411|win / win / win / win|win / win / open / open|
|native|json_roundtrip|512|11.926|40.113|89.484|95.236|95.079|112.407|30.363|32.018|15.996|win / win / win / win|win / win / open / open|
|native|csv_roundtrip|128|21.620|21.923|36.818|37.681|38.075|38.029|11.984|13.054|20.963|open / win / open / open|loss / loss / open / loss|
|native|csv_roundtrip|256|42.074|44.768|76.430|79.017|78.515|78.897|23.548|24.962|39.581|win / win / open / open|loss / loss / open / loss|
|native|csv_roundtrip|512|81.854|87.603|147.402|152.304|152.334|151.501|47.082|48.797|77.003|win / win / open / open|loss / loss / open / loss|
|native|thread_spawn_join|2|28.852|29.088|27.848|26.758|26.315|26.816|27.444|27.519|30.207|open / tie / open / open|open / loss / open / loss|
|native|thread_spawn_join|4|52.206|50.252|49.274|50.889|49.774|51.260|50.332|45.678|50.715|open / tie / open / open|open / loss / open / loss|
|native|thread_spawn_join|8|96.403|95.274|95.551|94.816|95.226|96.014|90.066|89.135|97.069|open / tie / open / open|open / loss / open / loss|
|native|mutex|2048|34.223|34.109|34.587|33.931|34.093|34.181|6.941|6.794|23.995|open / tie / open / open|loss / loss / open / loss|
|native|mutex|4096|137.130|133.217|138.352|137.994|140.477|133.277|26.701|26.749|90.257|open / tie / open / open|loss / loss / open / loss|
|native|mutex|8192|298.178|286.517|292.239|285.018|285.731|289.623|59.404|54.637|196.562|open / tie / open / open|loss / loss / open / loss|
|native|rwlock|1024|147.170|152.393|147.500|145.755|137.541|146.588|110.649|118.871|48.013|open / tie / open / open|loss / loss / open / loss|
|native|rwlock|2048|188.838|182.260|177.851|176.219|186.219|195.999|143.518|137.807|65.454|open / tie / open / open|loss / loss / open / loss|
|native|rwlock|4096|533.359|446.390|490.720|475.365|503.610|499.519|337.636|359.121|158.897|open / tie / open / open|loss / loss / open / loss|
|native|atomic_two_threads|4096|180.254|156.887|159.453|186.794|183.201|155.516|135.183|142.993|97.501|open / tie / open / open|loss / loss / open / loss|
|native|atomic_two_threads|8192|359.760|393.392|357.101|409.965|343.564|365.973|256.023|260.092|183.662|open / tie / open / open|loss / loss / loss / loss|
|native|atomic_two_threads|16384|805.967|761.092|746.989|740.930|732.362|755.234|544.996|499.584|348.937|open / tie / open / open|loss / loss / open / loss|
|native|bounded_channel|512|135.456|134.742|133.458|134.593|138.471|122.013|107.112|92.734|40.191|open / tie / open / open|loss / loss / open / loss|
|native|bounded_channel|1024|258.061|261.093|243.731|293.592|259.159|266.617|211.063|197.996|57.792|open / tie / open / open|loss / loss / loss / loss|
|native|bounded_channel|2048|483.543|503.897|530.831|531.400|517.074|487.043|418.255|376.034|91.274|open / tie / open / open|loss / loss / open / loss|
|native|thread_pool|64|66.708|65.943|87.419|87.155|87.926|85.837|17.036|16.734|17.390|open / open / open / open|loss / loss / open / loss|
|native|thread_pool|128|124.055|122.094|155.053|157.055|154.737|158.504|17.062|16.907|17.046|open / open / open / open|loss / loss / loss / loss|
|native|thread_pool|256|220.459|232.627|295.952|296.354|296.551|299.686|16.789|17.182|18.968|open / open / open / open|loss / loss / open / loss|
|native|parallel_sum_1|65536|127.649|127.817|128.168|136.736|136.403|313.452|78.293|84.091|88.690|open / tie / open / open|loss / loss / open / loss|
|native|parallel_sum_1|131072|250.166|252.613|249.664|263.299|264.054|623.286|139.524|159.412|157.474|open / tie / open / open|loss / loss / open / loss|
|native|parallel_sum_1|262144|487.384|495.260|486.927|520.506|512.626|1211.249|262.293|301.462|320.659|open / tie / open / open|loss / loss / open / loss|
|native|parallel_sum_2|65536|105.028|107.905|106.150|115.269|114.418|293.193|66.398|74.929|76.989|open / open / open / open|loss / loss / open / loss|
|native|parallel_sum_2|131072|180.378|177.075|178.347|194.395|194.716|563.361|115.075|135.887|136.553|open / open / open / open|loss / loss / open / loss|
|native|parallel_sum_2|262144|329.757|327.377|324.851|366.668|360.779|1100.511|207.807|247.516|253.915|open / open / open / open|loss / loss / open / loss|
|native|parallel_sum_4|65536|120.007|120.127|121.897|132.337|140.920|329.068|71.555|85.847|84.695|open / open / open / open|loss / loss / open / loss|
|native|parallel_sum_4|131072|185.625|184.836|183.307|201.270|202.586|593.741|113.228|133.911|136.610|open / open / open / open|loss / loss / open / loss|
|native|parallel_sum_4|262144|315.182|316.737|315.678|353.443|348.488|1097.819|195.743|232.861|238.761|open / open / open / open|loss / loss / open / loss|
|native|parallel_sort_2|2048|86.470|84.741|87.655|86.864|86.008|92.570|45.517|42.659|31.230|loss / open / open / loss|loss / loss / open / loss|
|native|parallel_sort_2|4096|149.919|144.085|150.001|151.035|149.329|161.644|78.028|72.841|46.157|loss / open / open / loss|loss / loss / open / loss|
|native|parallel_sort_2|8192|279.964|270.740|281.312|282.377|280.997|304.600|145.839|134.808|80.392|loss / tie / open / loss|loss / loss / open / loss|
|native|async_spawn_yield|128|60.954|58.294|124.225|118.731|119.287|127.479|0.989|1.066|22.756|open / tie / open / open|loss / loss / open / loss|
|native|async_spawn_yield|256|77.509|70.412|148.105|163.103|150.055|151.682|1.276|1.352|33.627|open / tie / open / open|loss / loss / open / loss|
|native|async_spawn_yield|512|194.629|208.377|412.515|422.252|409.719|429.899|3.490|3.870|89.831|open / tie / open / open|loss / loss / loss / loss|
|native|cancel_child|512|100.263|99.508|140.276|136.693|143.402|136.778|14.486|15.569|20.418|open / tie / open / open|loss / loss / open / loss|
|native|cancel_child|1024|165.774|176.700|226.781|224.018|222.160|227.031|15.867|15.247|21.813|open / tie / open / open|loss / loss / loss / loss|
|native|cancel_child|2048|472.333|486.070|553.207|626.264|497.221|661.824|25.822|24.639|40.992|open / tie / open / open|loss / loss / loss / loss|
|native|buffered_lines|512|123.032|107.682|111.789|110.923|113.307|201.349|56.769|60.026|72.706|open / tie / open / open|loss / loss / open / loss|
|native|buffered_lines|1024|203.357|182.384|185.095|203.357|197.132|403.709|84.708|84.387|113.132|open / tie / open / open|loss / loss / open / loss|
|native|buffered_lines|2048|289.033|248.748|253.602|283.647|288.541|584.693|99.185|103.630|139.655|open / tie / open / open|loss / loss / open / loss|
|native|file_roundtrip|32768|63.677|64.112|61.604|107.374|97.896|242.826|53.895|46.022|42.718|open / tie / open / open|open / loss / open / loss|
|native|file_roundtrip|65536|67.762|62.354|67.037|121.033|123.671|337.492|54.245|45.430|37.492|open / tie / open / open|open / loss / loss / loss|
|native|file_roundtrip|131072|135.032|139.552|152.750|270.793|240.832|804.732|113.111|89.398|61.843|open / tie / open / open|loss / loss / loss / loss|
|native|directory_roundtrip|4|120.142|119.548|118.465|118.736|126.421|117.977|121.049|117.656|121.916|open / tie / open / open|open / loss / open / loss|
|native|directory_roundtrip|8|199.561|194.142|196.055|193.274|191.451|198.780|175.636|189.770|190.365|open / tie / open / open|open / loss / open / loss|
|native|directory_roundtrip|16|313.396|326.813|329.443|315.752|321.617|331.806|305.963|300.182|347.360|open / tie / open / open|open / loss / open / loss|
|native|tcp_echo|8|69.244|66.114|68.927|70.037|65.199|67.635|63.444|60.433|64.775|open / tie / open / open|open / loss / loss / loss|
|native|tcp_echo|16|111.238|109.803|112.046|111.486|114.366|111.960|113.368|106.907|104.688|open / tie / open / open|open / loss / loss / loss|
|native|tcp_echo|32|185.867|189.416|173.519|168.851|189.002|182.922|174.100|182.354|179.504|open / tie / open / open|open / loss / loss / loss|
|native|udp_echo|16|97.166|95.605|99.416|97.110|96.750|97.809|77.047|77.077|76.598|open / tie / open / open|loss / loss / loss / loss|
|native|udp_echo|32|143.866|146.598|153.341|154.049|154.465|153.173|116.180|109.586|124.954|open / tie / open / open|open / loss / loss / loss|
|native|udp_echo|64|248.096|238.338|260.190|240.596|249.636|228.391|199.845|177.454|203.506|open / tie / open / open|open / loss / loss / loss|
|native|sqlite_insert_sum|64|100.453|100.843|105.880|101.908|102.906|105.867|103.701|107.498|97.518|open / tie / open / open|open / tie / open / open|
|native|sqlite_insert_sum|128|186.406|181.802|192.004|189.445|190.532|188.435|184.493|182.410|183.018|open / tie / open / open|open / tie / open / open|
|native|sqlite_insert_sum|256|300.783|285.435|287.682|333.798|298.142|282.519|291.359|301.700|282.036|open / tie / open / open|open / tie / loss / loss|
|native|process_status|1|758.741|724.051|761.650|723.356|739.611|754.266|734.986|745.477|719.420|open / tie / open / open|open / loss / open / loss|
|native|process_status|2|1057.637|1100.072|1139.018|1114.357|1064.034|1088.016|1081.781|1047.315|1048.112|open / tie / open / open|open / loss / loss / loss|
|native|process_status|4|2147.438|2305.936|2243.075|2167.396|2440.198|2447.956|2061.509|2314.618|2414.209|open / tie / open / open|open / loss / open / loss|
|native|http_parse|32|28.792|34.889|53.101|54.562|53.850|145.581|8.343|8.319|12.944|open / tie / open / open|loss / loss / open / loss|
|native|http_parse|64|51.967|64.158|99.763|91.820|85.897|218.069|14.793|15.277|24.911|open / tie / open / open|loss / loss / open / loss|
|native|http_parse|128|69.283|92.574|148.166|147.238|141.262|364.404|23.294|22.093|36.609|open / tie / open / open|loss / loss / open / loss|
|native|future_poll|512|10.195|11.720|149.644|157.320|182.092|146.960|0.956|1.540|27.730|open / tie / open / open|loss / loss / open / loss|
|native|future_poll|1024|19.932|19.487|329.935|320.625|315.252|288.957|1.803|3.192|48.103|open / tie / open / open|loss / loss / open / loss|
|native|future_poll|2048|33.518|34.648|659.064|649.574|600.446|642.634|3.728|6.613|100.703|open / tie / open / open|loss / loss / open / loss|
|native|mutex_two_threads|1024|157.012|162.352|147.638|150.490|152.667|154.898|104.660|109.430|83.476|open / tie / open / open|loss / loss / open / loss|
|native|mutex_two_threads|2048|300.666|310.440|312.442|329.970|324.915|311.361|186.261|195.090|156.842|open / tie / open / open|loss / loss / open / loss|
|native|mutex_two_threads|4096|671.524|669.768|677.136|650.552|663.030|664.625|362.332|382.597|248.512|open / tie / open / open|loss / loss / open / loss|
