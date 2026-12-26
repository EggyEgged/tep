# Worker applications and loopback services

[Dashboard](index.html) · [All metrics](../../results/linux-x64-dev6/supplement.csv) · [Reproduce](../../dev6/README.md) · [Async](../../../../docs/performance/ASYNC6.md) · [Parallel scaling](../../../../docs/performance/CONCURRENCY.md) · [Network trials](../../../../docs/performance/NETWORKING.md)

These experiments remain outside the historical 516 comparisons. Time decisions require separated 99% median intervals. Rates and ratios are descriptive, including on unresolved rows. On loopback, a single trial exceeding the p99 budget of 2 ms, dropping work or using more than 85% of the generator core makes that implementation ineligible. No five-way award is possible with an ineligible rival. Open-loop clocks are paced by the generator and receive no timing or rate rank. Each worker app time includes executable startup, I/O and cleanup. The SQLite API measures a request batch, with fresh service startup recorded separately. Taskapi-native uses a compiled generator. Python client trials are diagnostic only. The linked [application protocol](../../dev6/apps/README.md) defines units and fixture limits.

## workers · 16 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|file_search|16384|930.14|1547.89|1209.15|1152.43|1154.01|win|win|
|file_search|65536|1759.25|3068.58|2198.45|2608.25|2090.55|win|open|
|mixed_io|16384|1044.10|1404.23|1116.81|1054.99|1068.49|open|open|
|mixed_io|65536|1722.12|2796.33|2119.29|1980.64|2114.04|open|open|
|parallel_json|32768|845.44|744.23|922.51|1000.72|820.24|open|open|
|parallel_json|131072|1264.05|1286.65|1310.45|1293.61|1192.01|open|open|
|parallel_csv|32768|855.78|821.41|835.99|851.55|938.13|open|open|
|parallel_csv|131072|1041.62|1001.08|830.45|834.81|1089.23|open|loss|
|word_frequency|32768|2547.28|2473.72|2213.45|2170.78|2046.85|open|loss|
|word_frequency|131072|3528.01|3418.01|3947.32|3964.34|3697.93|open|open|
|diffusion|65536|1080.56|1081.32|790.89|784.54|790.47|open|loss|
|diffusion|262144|3028.88|2928.74|1488.36|1417.61|1469.95|open|loss|
|shared_kv|8192|2287.84|2318.65|2176.68|2168.55|1764.80|open|loss|
|shared_kv|32768|6661.23|6621.38|5918.86|5822.17|4658.05|open|loss|
|bounded_pipeline|8192|2265.50|2626.81|1755.59|1629.41|710.07|open|loss|
|bounded_pipeline|32768|7402.90|8248.59|5895.21|4954.24|1169.98|open|loss|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|2|0|0|14|0|
|time|GCC|1|6|0|9|0|
|time|Clang|1|7|0|8|0|
|time|Rust|1|7|0|8|0|
|time|Best control|1|8|0|7|0|
|heap|dev.5|2|3|3|8|0|
|heap|GCC|0|6|0|2|8|
|heap|Clang|0|6|0|2|8|
|heap|Rust|2|11|0|3|0|
|heap|Best control|0|6|0|2|8|
|rss|dev.5|0|0|0|16|0|
|rss|GCC|12|2|0|2|0|
|rss|Clang|14|2|0|0|0|
|rss|Rust|2|3|0|11|0|
|rss|Best control|2|3|0|11|0|
|traffic|dev.5|7|1|8|0|0|
|traffic|GCC|0|8|0|0|8|
|traffic|Clang|0|8|0|0|8|
|traffic|Rust|2|14|0|0|0|
|traffic|Best control|0|8|0|0|8|
|efficient|dev.5|0|3|0|13|0|
|efficient|GCC|0|8|0|0|8|
|efficient|Clang|0|8|0|0|8|
|efficient|Rust|0|15|0|1|0|
|efficient|Best control|0|8|0|0|8|
|bounded|dev.5|0|3|0|13|0|
|bounded|GCC|0|8|0|0|8|
|bounded|Clang|0|8|0|0|8|
|bounded|Rust|0|15|0|1|0|
|bounded|Best control|0|8|0|0|8|
|joint|dev.5|0|3|0|13|0|
|joint|GCC|0|8|0|0|8|
|joint|Clang|0|8|0|0|8|
|joint|Rust|0|15|0|1|0|
|joint|Best control|0|8|0|0|8|
|resident|dev.5|0|0|0|16|0|
|resident|GCC|1|7|0|8|0|
|resident|Clang|1|8|0|7|0|
|resident|Rust|0|9|0|7|0|
|resident|Best control|0|10|0|6|0|

## heldout · 8 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|file_search|32768|1173.35|2091.19|1455.83|1452.83|1531.82|win|open|
|mixed_io|32768|1407.98|2526.09|1667.53|1565.12|1887.80|win|open|
|parallel_json|65536|1243.70|1180.01|1200.28|1230.28|1320.90|open|open|
|parallel_csv|65536|896.31|986.82|857.22|858.64|1131.50|open|open|
|word_frequency|65536|3302.89|3316.80|3210.44|3806.75|2888.72|open|open|
|diffusion|131072|2655.21|2636.83|1423.93|1424.26|1453.59|open|loss|
|shared_kv|16384|3893.20|3949.58|3630.68|3603.36|2807.59|open|loss|
|bounded_pipeline|16384|4031.58|4350.63|3276.12|2926.29|960.10|open|loss|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|2|0|0|6|0|
|time|GCC|0|1|0|7|0|
|time|Clang|0|2|0|6|0|
|time|Rust|0|3|0|5|0|
|time|Best control|0|3|0|5|0|
|heap|dev.5|2|1|1|4|0|
|heap|GCC|0|3|0|1|4|
|heap|Clang|0|3|0|1|4|
|heap|Rust|1|5|0|2|0|
|heap|Best control|0|3|0|1|4|
|rss|dev.5|0|0|0|8|0|
|rss|GCC|5|1|0|2|0|
|rss|Clang|5|1|0|2|0|
|rss|Rust|2|2|0|4|0|
|rss|Best control|2|2|0|4|0|
|traffic|dev.5|3|1|4|0|0|
|traffic|GCC|0|4|0|0|4|
|traffic|Clang|0|4|0|0|4|
|traffic|Rust|1|7|0|0|0|
|traffic|Best control|0|4|0|0|4|
|efficient|dev.5|1|1|0|6|0|
|efficient|GCC|0|4|0|0|4|
|efficient|Clang|0|4|0|0|4|
|efficient|Rust|0|7|0|1|0|
|efficient|Best control|0|4|0|0|4|
|bounded|dev.5|0|1|0|7|0|
|bounded|GCC|0|4|0|0|4|
|bounded|Clang|0|4|0|0|4|
|bounded|Rust|0|7|0|1|0|
|bounded|Best control|0|4|0|0|4|
|joint|dev.5|0|1|0|7|0|
|joint|GCC|0|4|0|0|4|
|joint|Clang|0|4|0|0|4|
|joint|Rust|0|7|0|1|0|
|joint|Best control|0|4|0|0|4|
|resident|dev.5|0|0|0|8|0|
|resident|GCC|0|2|0|6|0|
|resident|Clang|0|3|0|5|0|
|resident|Rust|0|5|0|3|0|
|resident|Best control|0|5|0|3|0|

## taskapi-native · 2 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|SQLite · 1 client|384|26132.08|28757.05|20115.52|20140.77|20350.74|win|loss|
|SQLite · 4 clients|1536|45957.28|42399.39|28537.51|29212.76|31877.12|open|open|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|1|0|0|1|0|
|time|GCC|0|1|0|1|0|
|time|Clang|0|1|0|1|0|
|time|Rust|0|1|0|1|0|
|time|Best control|0|1|0|1|0|
|heap|dev.5|0|0|0|0|2|
|heap|GCC|0|0|0|0|2|
|heap|Clang|0|0|0|0|2|
|heap|Rust|0|0|0|0|2|
|heap|Best control|0|0|0|0|2|

## taskapi · 2 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|SQLite · 1 client|96|26106.24|26954.89|24835.52|24932.96|24909.77|n/a|n/a|
|SQLite · 4 clients|384|27260.27|27749.79|25426.73|25490.21|25454.16|n/a|n/a|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|0|0|0|0|2|
|time|GCC|0|0|0|0|2|
|time|Clang|0|0|0|0|2|
|time|Rust|0|0|0|0|2|
|time|Best control|0|0|0|0|2|
|heap|dev.5|0|0|0|0|2|
|heap|GCC|0|0|0|0|2|
|heap|Clang|0|0|0|0|2|
|heap|Rust|0|0|0|0|2|
|heap|Best control|0|0|0|0|2|

## loopback · 20 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|http · burst 10000/s|800|79471.72|79547.18|79608.32|79471.10|79393.31|n/a|n/a|
|http · fixed|6144|36012.53|49391.04|27240.63|25292.63|16347.11|win|loss|
|http · sustained 10000/s|800|79995.52|79976.23|79981.28|79987.08|79971.83|n/a|n/a|
|http · sustained 40000/s|3200|80012.62|80025.79|80013.73|80014.88|80036.41|n/a|n/a|
|http · sustained 100000/s|8000|80030.16|80007.15|80010.49|80030.68|80030.24|n/a|n/a|
|static · burst 10000/s|800|79538.54|79609.68|79582.70|79575.75|79475.34|n/a|n/a|
|static · fixed|6144|46082.74|67829.07|48528.90|49364.04|21625.13|win|loss|
|static · sustained 10000/s|800|79994.89|79955.95|79989.80|79965.19|79984.95|n/a|n/a|
|static · sustained 40000/s|3200|79997.42|80012.70|80002.84|80028.81|80006.97|n/a|n/a|
|static · sustained 100000/s|8000|80008.57|80074.67|80008.52|80008.73|80005.55|n/a|n/a|
|tcp · burst 10000/s|800|79408.59|79441.65|79459.05|79425.01|79394.66|n/a|n/a|
|tcp · fixed|6144|25067.86|25449.13|23700.44|23025.91|13858.85|open|open|
|tcp · sustained 10000/s|800|79984.51|79984.41|79977.28|79990.60|79982.62|n/a|n/a|
|tcp · sustained 40000/s|3200|80013.50|80010.20|80021.14|80017.00|80015.16|n/a|n/a|
|tcp · sustained 100000/s|8000|80013.03|80013.92|80018.85|80027.23|80014.89|n/a|n/a|
|udp · burst 10000/s|800|79408.74|79397.17|79366.52|79359.85|79376.38|n/a|n/a|
|udp · fixed|6144|14693.89|15171.25|9500.90|9523.91|13212.95|open|open|
|udp · sustained 10000/s|800|79981.07|79994.20|79984.77|79972.18|79982.80|n/a|n/a|
|udp · sustained 40000/s|3200|80016.32|80034.08|80010.46|80003.55|79993.65|n/a|n/a|
|udp · sustained 100000/s|8000|80029.82|80005.52|80008.15|80017.50|80028.04|n/a|n/a|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|2|0|0|2|16|
|time|GCC|0|1|0|3|16|
|time|Clang|0|1|0|3|16|
|time|Rust|0|2|0|2|16|
|time|Best control|0|2|0|2|16|
|heap|dev.5|0|0|0|0|20|
|heap|GCC|0|0|0|0|20|
|heap|Clang|0|0|0|0|20|
|heap|Rust|0|0|0|0|20|
|heap|Best control|0|0|0|0|20|

## net-replay · 8 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|http · fixed|7168|40542.39|57366.46|29507.82|30193.63|17630.07|n/a|n/a|
|http · sustained 10000/s|800|79980.38|80000.34|79965.13|79986.23|79995.04|n/a|n/a|
|static · fixed|7168|53219.58|77506.79|54203.12|53813.79|24862.41|n/a|n/a|
|static · sustained 10000/s|800|80006.06|79961.55|79971.74|80002.40|80003.82|n/a|n/a|
|tcp · fixed|7168|25332.72|25644.73|26623.53|26515.55|16197.50|n/a|n/a|
|tcp · sustained 10000/s|800|79994.74|79987.45|79993.42|79959.77|79987.13|n/a|n/a|
|udp · fixed|7168|16280.93|16618.16|11183.80|11414.13|11103.36|n/a|n/a|
|udp · sustained 10000/s|800|79982.12|79992.34|79978.20|79982.56|79978.99|n/a|n/a|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|0|0|0|0|8|
|time|GCC|0|0|0|0|8|
|time|Clang|0|0|0|0|8|
|time|Rust|0|0|0|0|8|
|time|Best control|0|0|0|0|8|
|heap|dev.5|0|0|0|0|8|
|heap|GCC|0|0|0|0|8|
|heap|Clang|0|0|0|0|8|
|heap|Rust|0|0|0|0|8|
|heap|Best control|0|0|0|0|8|

## budget · 4 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|http · sustained 1000/s|200|199143.31|199142.96|199135.88|199138.18|199111.77|n/a|n/a|
|static · sustained 1000/s|200|199170.77|199147.86|199143.99|199162.87|199149.57|n/a|n/a|
|tcp · sustained 1000/s|200|199122.10|199128.58|199127.77|199114.87|199129.66|n/a|n/a|
|udp · sustained 1000/s|200|199114.22|199113.27|199112.30|199131.08|199115.90|n/a|n/a|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|0|0|0|0|4|
|time|GCC|0|0|0|0|4|
|time|Clang|0|0|0|0|4|
|time|Rust|0|0|0|0|4|
|time|Best control|0|0|0|0|4|
|heap|dev.5|0|0|0|0|4|
|heap|GCC|0|0|0|0|4|
|heap|Clang|0|0|0|0|4|
|heap|Rust|0|0|0|0|4|
|heap|Best control|0|0|0|0|4|

## budget-replay · 4 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|http · sustained 1000/s|200|199131.07|199159.22|199113.30|199136.24|199122.48|n/a|n/a|
|static · sustained 1000/s|200|199155.26|199176.00|199161.74|199167.41|199153.44|n/a|n/a|
|tcp · sustained 1000/s|200|199117.23|199130.54|199108.48|199125.80|199121.46|n/a|n/a|
|udp · sustained 1000/s|200|199129.57|199125.70|199112.71|199099.71|199122.10|n/a|n/a|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|0|0|0|0|4|
|time|GCC|0|0|0|0|4|
|time|Clang|0|0|0|0|4|
|time|Rust|0|0|0|0|4|
|time|Best control|0|0|0|0|4|
|heap|dev.5|0|0|0|0|4|
|heap|GCC|0|0|0|0|4|
|heap|Clang|0|0|0|0|4|
|heap|Rust|0|0|0|0|4|
|heap|Best control|0|0|0|0|4|

## scheduler · 20 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|direct-ready · current thread|32768|133.26|325.94|130.57|113.21|130.83|win|open|
|direct-yield · current thread|32768|230.84|591.35|129.67|112.36|2402.92|win|n/a|
|spawn-yield · current thread|128|21.29|30.56|0.80|0.65|26.71|win|loss|
|spawn-yield · current thread|2048|307.48|457.23|13.96|11.42|411.81|win|loss|
|spawn-yield · current thread|256|1213.60|1813.74|34.62|32.22|1603.32|win|loss|
|retry-jobs · current thread|512|1123.74|1214.66|924.45|772.72|949.22|win|loss|
|retry-jobs · current thread|128|2226.05|2409.81|1802.00|1505.72|1852.26|win|loss|
|retry-jobs · 1 workers|512|3199.16|3220.10|2739.41|2389.87|2484.38|open|open|
|retry-jobs · 2 workers|512|1590.33|1750.87|1261.57|1132.86|1185.86|open|loss|
|retry-jobs · 4 workers|512|1600.70|1728.54|870.90|845.65|608.02|open|loss|
|retry-jobs · 12 workers|512|4573.02|5522.19|2596.73|2280.34|820.83|open|loss|
|retry-jobs · 1 workers|128|4401.70|4101.65|3347.18|3005.95|3787.09|open|open|
|retry-jobs · 2 workers|128|2830.82|3359.87|2354.96|2099.98|2079.71|open|loss|
|retry-jobs · 4 workers|128|3651.23|3719.62|1909.69|1695.36|1281.64|open|loss|
|retry-jobs · 12 workers|128|9195.31|8530.49|3878.12|4371.54|1596.29|open|loss|
|idle · 4 workers|1|25649.63|25717.74|25464.09|25546.23|25535.58|n/a|n/a|
|retry-jobs · current thread|157|2781.66|3005.25|2268.67|1900.25|2330.19|win|loss|
|spawn-yield · current thread|233|1104.81|1644.36|31.73|29.42|1464.03|win|loss|
|direct-ready · current thread|40009|161.03|396.26|158.36|137.69|163.86|win|loss|
|direct-yield · current thread|40009|281.57|722.80|158.33|137.20|2963.44|win|n/a|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|11|0|0|8|1|
|time|GCC|0|12|0|5|3|
|time|Clang|0|13|0|4|3|
|time|Rust|6|9|0|4|1|
|time|Best control|0|14|0|3|3|
|heap|dev.5|0|0|0|0|20|
|heap|GCC|0|0|0|0|20|
|heap|Clang|0|0|0|0|20|
|heap|Rust|0|0|0|0|20|
|heap|Best control|0|0|0|0|20|

## scaling · 44 rows

Times in µs per batch. The last two columns compare dev.6 with dev.5 and with the fastest of GCC, Clang and Rust.

|Work|N|dev.6|dev.5|GCC|Clang|Rust|vs dev.5|vs best|
|---|---:|---:|---:|---:|---:|---:|---|---|
|channel_rendezvous · 2 workers|1024|1780.76|1746.88|3161.92|3166.79|1763.82|open|open|
|tiny · 12 workers|16384|79.27|5293.05|36.36|36.73|42.42|win|loss|
|compute · 4 workers|4096|18.06|26.28|12.83|12.81|14.18|win|loss|
|compute · 1 workers|256|2.62|2.70|2.75|2.63|2.79|open|open|
|tiny · 1 workers|16384|56.02|56.32|61.59|45.40|39.59|open|loss|
|stream · 1 workers|4194304|3121.23|3073.79|3031.20|3375.65|3132.55|open|open|
|channel_unbounded · 4 workers|16384|3362.26|3605.39|3309.85|3464.89|441.88|open|loss|
|compute · 1 workers|16384|100.54|101.31|101.54|101.10|100.92|open|open|
|tiny · 2 workers|16384|26.15|3978.84|26.66|20.52|19.86|win|loss|
|compute · 1 workers|65536|409.01|403.19|402.51|409.78|407.80|open|open|
|compute · 1 workers|262144|1549.58|1557.22|1564.52|1551.33|1567.71|open|open|
|compute · 12 workers|262144|695.21|908.57|896.11|854.20|842.35|open|open|
|compute · 12 workers|65536|129.48|159.94|205.60|204.00|218.98|open|open|
|tiny · 4 workers|16384|24.45|3239.28|15.01|13.74|12.19|win|loss|
|stream · 2 workers|4194304|2166.65|2376.77|2370.55|2334.57|2517.08|open|open|
|stream · 12 workers|4194304|2317.50|2265.99|2351.52|2563.33|2348.90|open|open|
|compute · 12 workers|4096|142.12|315.31|63.13|60.17|130.87|open|loss|
|compute · 2 workers|4096|17.04|20.36|15.57|15.27|17.20|open|open|
|weak · 4 workers|131072|218.29|253.16|211.44|221.11|230.34|open|open|
|channel_mpsc · 5 workers|16384|7122.75|8877.77|8241.23|8225.79|801.13|open|loss|
|tiny · 4 workers|8192|23.70|1578.30|9.44|8.47|8.30|win|loss|
|compute · 4 workers|65536|117.51|120.70|108.32|106.50|109.99|open|open|
|weak · 2 workers|65536|206.53|210.12|205.03|204.07|204.58|open|open|
|channel_mpmc · 8 workers|16384|9745.20|9728.90|8696.80|9121.69|1694.07|open|loss|
|compute · 2 workers|262144|819.05|810.49|813.96|806.44|807.43|open|open|
|compute · 2 workers|256|3.61|6.37|3.40|3.41|3.51|win|loss|
|weak · 12 workers|393216|1318.98|1304.39|1391.60|1305.07|1439.44|open|open|
|compute · 2 workers|16384|56.38|58.76|53.51|53.90|54.01|open|open|
|compute · 12 workers|256|115.93|211.39|40.02|29.77|52.36|open|open|
|compute · 2 workers|65536|211.83|216.47|209.73|205.44|209.10|open|open|
|channel_mpmc_large · 8 workers|8192|7894.16|8194.99|6945.37|6825.33|1332.68|open|loss|
|channel_spmc · 5 workers|16384|8115.47|9559.01|8716.61|8586.06|772.43|open|loss|
|weak · 1 workers|32768|212.03|212.54|209.54|211.48|211.73|open|open|
|compute · 4 workers|16384|36.89|43.37|29.59|28.96|29.51|win|loss|
|tiny · 4 workers|4096|18.32|850.68|7.83|6.87|7.01|win|loss|
|compute · 4 workers|262144|484.34|440.78|417.89|435.29|447.17|open|open|
|channel_spsc · 2 workers|32768|7384.01|7611.93|7196.45|7054.74|611.30|open|loss|
|channel_single_slot · 2 workers|1024|2706.67|2742.20|2765.07|2721.22|340.34|open|loss|
|channel_skew · 8 workers|16384|12474.37|13609.04|12831.78|12696.35|981.66|open|loss|
|compute · 4 workers|256|8.36|15.97|4.00|3.94|4.10|win|loss|
|channel_spsc_large · 2 workers|8192|2166.80|3520.66|3716.25|3933.52|877.51|win|loss|
|compute · 12 workers|16384|106.56|181.38|64.77|65.09|78.46|open|open|
|compute · 1 workers|4096|26.11|25.86|26.12|25.52|25.85|open|open|
|stream · 4 workers|4194304|1905.66|2000.91|1761.09|1879.97|1846.93|open|open|

|Measure|Against|Wins|Losses|Ties|Open|Unavailable|
|---|---|---:|---:|---:|---:|---:|
|time|dev.5|10|0|0|34|0|
|time|GCC|2|8|0|34|0|
|time|Clang|3|9|0|32|0|
|time|Rust|0|15|0|29|0|
|time|Best control|0|20|0|24|0|
|heap|dev.5|0|0|0|0|44|
|heap|GCC|0|0|0|0|44|
|heap|Clang|0|0|0|0|44|
|heap|Rust|0|0|0|0|44|
|heap|Best control|0|0|0|0|44|

## Throughput and resource efficiency

A winner must separate from all four peers. Throughput uses the stated work units per second. CPU efficiency divides units by server or process CPU seconds. Memory efficiency uses measured process RSS in MiB. SQLite charges the complete server CPU lifetime. Loopback uses the active window and its ending resident set. Latency decisions use the median per-trial p99 for matched fixed-rate loopback only. Closed-loop and saturation tests have no equal-throughput latency winner.

|Study|Work|N|dev.6 units/s|Rate winner|Lowest p99|Per CPU second|Per MiB|
|---|---|---:|---:|---|---|---|---|
|workers|file_search|16384|17,614,591|tep|n/a|tep|tep|
|workers|file_search|65536|37,252,206|open|n/a|tep|open|
|workers|mixed_io|16384|15,691,916|open|n/a|open|open|
|workers|mixed_io|65536|38,055,387|open|n/a|tep|open|
|workers|parallel_json|32768|38,758,700|open|n/a|open|open|
|workers|parallel_json|131072|103,691,732|open|n/a|open|open|
|workers|parallel_csv|32768|38,290,036|open|n/a|open|open|
|workers|parallel_csv|131072|125,834,335|open|n/a|open|open|
|workers|word_frequency|32768|12,863,895|open|n/a|rust|open|
|workers|word_frequency|131072|37,151,822|open|n/a|rust|open|
|workers|diffusion|65536|60,649,893|open|n/a|open|open|
|workers|diffusion|262144|86,548,220|open|n/a|open|open|
|workers|shared_kv|8192|3,580,668|rust|n/a|open|rust|
|workers|shared_kv|32768|4,919,208|rust|n/a|open|rust|
|workers|bounded_pipeline|8192|3,615,975|rust|n/a|rust|rust|
|workers|bounded_pipeline|32768|4,426,372|rust|n/a|rust|rust|
|heldout|file_search|32768|27,926,971|open|n/a|tep|tep|
|heldout|mixed_io|32768|23,272,975|open|n/a|tep|open|
|heldout|parallel_json|65536|52,694,358|open|n/a|open|open|
|heldout|parallel_csv|65536|73,117,845|open|n/a|open|open|
|heldout|word_frequency|65536|19,842,008|open|n/a|open|open|
|heldout|diffusion|131072|49,364,015|open|n/a|open|open|
|heldout|shared_kv|16384|4,208,365|rust|n/a|open|rust|
|heldout|bounded_pipeline|16384|4,063,915|rust|n/a|rust|rust|
|taskapi-native|SQLite · 1 client|384|14,695|open|n/a|open|open|
|taskapi-native|SQLite · 4 clients|1536|33,422|open|n/a|open|open|
|taskapi|SQLite · 1 client|96|3,677|n/a|n/a|n/a|n/a|
|taskapi|SQLite · 4 clients|384|14,086|n/a|n/a|n/a|n/a|
|loopback|http · burst 10000/s|800|9,852|n/a|n/a|n/a|n/a|
|loopback|http · fixed|6144|170,607|rust|n/a|rust|open|
|loopback|http · sustained 10000/s|800|9,912|n/a|n/a|n/a|n/a|
|loopback|http · sustained 40000/s|3200|39,891|n/a|n/a|n/a|n/a|
|loopback|http · sustained 100000/s|8000|99,382|n/a|n/a|n/a|n/a|
|loopback|static · burst 10000/s|800|9,968|n/a|n/a|n/a|n/a|
|loopback|static · fixed|6144|133,325|rust|n/a|rust|rust|
|loopback|static · sustained 10000/s|800|9,864|n/a|n/a|n/a|n/a|
|loopback|static · sustained 40000/s|3200|39,803|n/a|n/a|n/a|n/a|
|loopback|static · sustained 100000/s|8000|98,651|n/a|n/a|n/a|n/a|
|loopback|tcp · burst 10000/s|800|9,874|n/a|n/a|n/a|n/a|
|loopback|tcp · fixed|6144|245,095|open|n/a|open|open|
|loopback|tcp · sustained 10000/s|800|9,920|n/a|n/a|n/a|n/a|
|loopback|tcp · sustained 40000/s|3200|39,690|n/a|n/a|n/a|n/a|
|loopback|tcp · sustained 100000/s|8000|99,427|n/a|n/a|n/a|n/a|
|loopback|udp · burst 10000/s|800|9,772|n/a|n/a|n/a|n/a|
|loopback|udp · fixed|6144|418,133|open|n/a|open|open|
|loopback|udp · sustained 10000/s|800|9,902|n/a|n/a|n/a|n/a|
|loopback|udp · sustained 40000/s|3200|39,589|n/a|n/a|n/a|n/a|
|loopback|udp · sustained 100000/s|8000|99,429|n/a|n/a|n/a|n/a|
|net-replay|http · fixed|7168|176,803|n/a|n/a|n/a|n/a|
|net-replay|http · sustained 10000/s|800|9,998|n/a|n/a|n/a|n/a|
|net-replay|static · fixed|7168|134,687|n/a|n/a|n/a|n/a|
|net-replay|static · sustained 10000/s|800|9,927|n/a|n/a|n/a|n/a|
|net-replay|tcp · fixed|7168|282,954|n/a|n/a|n/a|n/a|
|net-replay|tcp · sustained 10000/s|800|9,990|n/a|n/a|n/a|n/a|
|net-replay|udp · fixed|7168|440,270|n/a|n/a|n/a|n/a|
|net-replay|udp · sustained 10000/s|800|9,958|n/a|n/a|n/a|n/a|
|budget|http · sustained 1000/s|200|1,004|n/a|open|rust|open|
|budget|static · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|
|budget|tcp · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|
|budget|udp · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|
|budget-replay|http · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|
|budget-replay|static · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|
|budget-replay|tcp · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|
|budget-replay|udp · sustained 1000/s|200|1,004|n/a|n/a|n/a|n/a|

## Multicore scaling

Throughput divided by each implementation’s own one-worker throughput. Weak scaling keeps input per worker fixed. Ratios measure scaling only. They can favor a slow serial implementation. A winner must separate from every other ratio using conservative endpoint division. Bounds use the second and fourteenth of 15 observations for each of ten medians, giving at least 99% simultaneous coverage per comparison under the sign model. No suite-wide correction applies.

|Work|N|Workers|dev.6|dev.5|GCC|Clang|Rust|Best scaling|
|---|---:|---:|---:|---:|---:|---:|---:|---|
|compute|256|2|0.73×|0.42×|0.81×|0.77×|0.80×|open|
|compute|256|4|0.31×|0.17×|0.69×|0.67×|0.68×|open|
|compute|256|12|0.02×|0.01×|0.07×|0.09×|0.05×|open|
|compute|4096|2|1.53×|1.27×|1.68×|1.67×|1.50×|open|
|compute|4096|4|1.45×|0.98×|2.04×|1.99×|1.82×|open|
|compute|4096|12|0.18×|0.08×|0.41×|0.42×|0.20×|open|
|compute|16384|2|1.78×|1.72×|1.90×|1.88×|1.87×|open|
|compute|16384|4|2.73×|2.34×|3.43×|3.49×|3.42×|open|
|compute|16384|12|0.94×|0.56×|1.57×|1.55×|1.29×|open|
|compute|65536|2|1.93×|1.86×|1.92×|1.99×|1.95×|open|
|compute|65536|4|3.48×|3.34×|3.72×|3.85×|3.71×|open|
|compute|65536|12|3.16×|2.52×|1.96×|2.01×|1.86×|open|
|compute|262144|2|1.89×|1.92×|1.92×|1.92×|1.94×|open|
|compute|262144|4|3.20×|3.53×|3.74×|3.56×|3.51×|open|
|compute|262144|12|2.23×|1.71×|1.75×|1.82×|1.86×|open|
|stream|4194304|2|1.44×|1.29×|1.28×|1.45×|1.24×|open|
|stream|4194304|4|1.64×|1.54×|1.72×|1.80×|1.70×|open|
|stream|4194304|12|1.35×|1.36×|1.29×|1.32×|1.33×|open|
|tiny|16384|2|2.14×|0.01×|2.31×|2.21×|1.99×|open|
|tiny|16384|4|2.29×|0.02×|4.10×|3.30×|3.25×|open|
|tiny|16384|12|0.71×|0.01×|1.69×|1.24×|0.93×|open|
|weak|65536|2|2.05×|2.02×|2.04×|2.07×|2.07×|open|
|weak|131072|4|3.89×|3.36×|3.96×|3.83×|3.68×|open|
|weak|393216|12|1.93×|1.96×|1.81×|1.94×|1.77×|open|

## Concurrent allocation ranges

Three initial invocations can miss scheduling variation. The first decision uses those ranges. The second uses 100 more invocations per revision with alternating order, the same checksum and identical executables. Live bytes include all concurrent shards. The final column is the difference in cumulative requested bytes per program, using the extended medians. A positive number means more in dev.6. The [full census](../../results/linux-x64-dev6/app-recheck.json.gz) retains both revisions.

|Dataset|Work|N|Initial|dev.5 range B|dev.6 range B|Extended|Δ requested B|
|---|---|---:|---|---:|---:|---|---:|
|workers|file_search|16384|open|44,189–60,781|44,258–60,887|open|-35|
|workers|file_search|65536|loss|52,642–60,799|44,134–69,040|open|+43|
|workers|mixed_io|16384|open|44,099–60,782|35,746–60,586|open|-178|
|workers|mixed_io|65536|loss|52,607–68,890|44,257–60,822|open|-177|
|workers|parallel_json|32768|tie|281,369–527,129|396,001–527,145|open|+0|
|workers|parallel_json|131072|open|1,248,026–2,099,994|1,575,650–2,099,994|open|+0|
|workers|parallel_csv|32768|loss|133,921–264,985|133,921–265,001|open|+0|
|workers|parallel_csv|131072|open|658,202–1,051,418|789,274–1,051,418|open|+0|
|workers|word_frequency|32768|open|2,014,131–2,682,371|1,898,545–2,682,339|open|-32|
|workers|word_frequency|131072|open|2,628,810–3,468,779|2,628,748–3,468,747|open|-32|
|workers|diffusion|65536|open|658,202–1,051,434|788,962–1,051,434|open|+0|
|workers|diffusion|262144|open|4,197,146–4,197,162|3,148,570–4,197,162|open|+0|
|workers|shared_kv|8192|tie|396,209–396,209|396,209–396,209|tie|+0|
|workers|shared_kv|32768|tie|396,209–396,209|396,209–396,209|tie|+0|
|workers|bounded_pipeline|8192|win|2,745–2,745|2,713–2,713|win|-32|
|workers|bounded_pipeline|32768|win|2,746–2,746|2,714–2,714|win|-32|
|heldout|file_search|32768|loss|52,593–60,797|44,371–68,514|open|+200|
|heldout|mixed_io|32768|win|52,584–60,796|43,982–60,773|open|-310|
|heldout|parallel_json|65536|open|543,514–1,051,418|527,130–1,051,418|open|+0|
|heldout|parallel_csv|65536|open|297,754–527,130|264,394–527,130|open|+0|
|heldout|word_frequency|65536|open|2,234,710–2,944,519|2,103,953–2,944,487|open|-32|
|heldout|diffusion|131072|open|1,575,394–2,100,010|1,050,826–2,100,010|open|+0|
|heldout|shared_kv|16384|tie|396,209–396,209|396,209–396,209|tie|+0|
|heldout|bounded_pipeline|16384|win|2,746–2,746|2,714–2,714|win|-32|
