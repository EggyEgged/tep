# Low-load follow-up at 1,000 offers/s

This follow-up used the same binaries after the primary sweep found no rate with complete delivery across every trial. The client offered 200 requests over 200 ms in each of 15 randomized blocks and 5 independent replays. Each service used the same eight lanes as the original experiment.

## Paired p99 latency

Ratios divide rival p99 by tep p99. Brackets give a 96.5% pointwise median interval from primary ranks 4 and 12. A win or loss requires all five replay ratios on the same side of one, full completion, p99 within 2 ms and no trial above the 85% client CPU limit. Over budget means at least one trial of either build missed the latency gate. These short trials have only two events above the empirical p99 rank. They do not establish long-run service levels.

| Service | dev.5 | GCC | Clang | Rust |
|---|---|---|---|---|
| http | unresolved 0.983× [0.795, 1.657] | unresolved 1.266× [0.711, 1.649] | unresolved 1.066× [0.675, 1.432] | unresolved 0.985× [0.615, 1.439] |
| static | over budget 0.762× [0.479, 1.215] | over budget 0.911× [0.443, 1.155] | over budget 0.775× [0.581, 1.235] | over budget 0.644× [0.332, 1.664] |
| tcp | over budget 1.115× [0.592, 1.492] | over budget 1.111× [0.835, 1.722] | over budget 1.038× [0.565, 1.662] | unresolved 0.713× [0.528, 1.765] |
| udp | over budget 1.248× [0.490, 1.536] | over budget 1.217× [0.760, 2.429] | over budget 1.217× [0.698, 2.278] | over budget 1.457× [0.622, 2.323] |

## Matched-load efficiency

Times are microseconds. The budget column requires every trial in the phase to meet a 2 ms p99, complete every offered operation and remain below the client CPU cap. Core rates divide completions by server CPU seconds. Memory rates use resident MiB after the trial. These are descriptive medians.

| Service | Build | Phase | Done / offered | p50 | p95 | p99 | p99.9 | Ops/CPU s | Ops/s/MiB | RSS KiB | Budget |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| http | dev5 | primary | 3000 / 3000 | 150.6 | 231.2 | 1060.5 | 1946.2 | 16,106 | 380 | 2,704 | met |
| http | dev5 | replay | 1000 / 1000 | 150.1 | 228.8 | 793.4 | 1355.3 | 16,329 | 381 | 2,700 | met |
| http | tep | primary | 3000 / 3000 | 140.3 | 280.9 | 1043.9 | 1567.8 | 20,605 | 384 | 2,676 | met |
| http | tep | replay | 1000 / 1000 | 137.1 | 186.3 | 590.0 | 867.7 | 21,281 | 386 | 2,668 | met |
| http | gcc | primary | 3000 / 3000 | 135.9 | 293.6 | 1321.4 | 1994.9 | 23,092 | 434 | 2,368 | met |
| http | gcc | replay | 1000 / 1000 | 125.3 | 169.5 | 1103.5 | 1702.3 | 24,079 | 434 | 2,368 | met |
| http | clang | primary | 3000 / 3000 | 135.2 | 244.8 | 1011.7 | 1685.0 | 24,584 | 437 | 2,356 | met |
| http | clang | replay | 1000 / 1000 | 136.1 | 197.8 | 1095.5 | 1553.3 | 24,840 | 431 | 2,384 | met |
| http | rust | primary | 3000 / 3000 | 111.4 | 200.0 | 853.4 | 1374.4 | 38,155 | 380 | 2,704 | met |
| http | rust | replay | 1000 / 1000 | 100.5 | 137.3 | 804.2 | 1130.0 | 45,562 | 382 | 2,692 | met |
| static | dev5 | primary | 3000 / 3000 | 160.6 | 243.4 | 925.0 | 1792.9 | 14,308 | 375 | 2,740 | met |
| static | dev5 | replay | 1000 / 1000 | 178.2 | 292.6 | 837.3 | 1521.1 | 12,537 | 377 | 2,724 | met |
| static | tep | primary | 3000 / 3000 | 153.9 | 295.2 | 1464.3 | 2329.1 | 17,120 | 381 | 2,696 | exceeded |
| static | tep | replay | 1000 / 1000 | 154.9 | 230.4 | 1705.1 | 2651.4 | 16,956 | 376 | 2,728 | exceeded |
| static | gcc | primary | 3000 / 3000 | 153.9 | 296.0 | 987.4 | 2064.0 | 19,444 | 432 | 2,372 | met |
| static | gcc | replay | 1000 / 1000 | 160.9 | 383.7 | 1321.7 | 2289.1 | 17,215 | 433 | 2,376 | met |
| static | clang | primary | 3000 / 3000 | 154.7 | 467.6 | 1052.6 | 1777.2 | 19,975 | 434 | 2,368 | met |
| static | clang | replay | 1000 / 1000 | 165.0 | 457.8 | 1403.4 | 1910.4 | 18,800 | 434 | 2,372 | met |
| static | rust | primary | 3000 / 3000 | 139.8 | 231.3 | 781.6 | 1620.0 | 28,004 | 383 | 2,688 | exceeded |
| static | rust | replay | 1000 / 1000 | 148.7 | 225.8 | 1239.3 | 2205.4 | 27,393 | 380 | 2,704 | exceeded |
| tcp | dev5 | primary | 3000 / 3000 | 131.0 | 320.1 | 1069.5 | 1735.0 | 27,501 | 422 | 2,432 | exceeded |
| tcp | dev5 | replay | 1000 / 1000 | 132.1 | 234.6 | 1076.1 | 1920.8 | 26,487 | 425 | 2,416 | met |
| tcp | tep | primary | 3000 / 3000 | 120.9 | 218.1 | 1015.6 | 1456.2 | 31,136 | 426 | 2,412 | met |
| tcp | tep | replay | 1000 / 1000 | 129.8 | 169.1 | 1034.7 | 1436.6 | 28,587 | 426 | 2,416 | met |
| tcp | gcc | primary | 3000 / 3000 | 131.4 | 211.8 | 1184.2 | 2059.5 | 27,944 | 440 | 2,336 | met |
| tcp | gcc | replay | 1000 / 1000 | 131.6 | 235.7 | 727.3 | 1639.9 | 27,620 | 440 | 2,340 | exceeded |
| tcp | clang | primary | 3000 / 3000 | 131.6 | 252.6 | 1224.9 | 1992.3 | 29,471 | 440 | 2,336 | exceeded |
| tcp | clang | replay | 1000 / 1000 | 134.2 | 340.5 | 985.6 | 1808.2 | 25,745 | 441 | 2,332 | exceeded |
| tcp | rust | primary | 3000 / 3000 | 126.6 | 325.0 | 1098.2 | 1558.2 | 38,225 | 384 | 2,672 | met |
| tcp | rust | replay | 1000 / 1000 | 125.5 | 183.4 | 981.2 | 1800.4 | 38,437 | 388 | 2,652 | met |
| udp | dev5 | primary | 3000 / 3000 | 127.3 | 290.9 | 1013.6 | 1518.1 | 27,233 | 429 | 2,396 | exceeded |
| udp | dev5 | replay | 1000 / 1000 | 126.0 | 295.0 | 827.1 | 1795.8 | 26,228 | 430 | 2,392 | met |
| udp | tep | primary | 3000 / 3000 | 125.0 | 180.3 | 906.5 | 1756.7 | 28,941 | 430 | 2,392 | met |
| udp | tep | replay | 1000 / 1000 | 121.3 | 179.5 | 623.4 | 1610.3 | 28,530 | 434 | 2,372 | exceeded |
| udp | gcc | primary | 3000 / 3000 | 111.9 | 353.9 | 1024.7 | 2019.5 | 42,653 | 445 | 2,312 | exceeded |
| udp | gcc | replay | 1000 / 1000 | 116.7 | 135.0 | 475.0 | 746.3 | 41,063 | 440 | 2,336 | met |
| udp | clang | primary | 3000 / 3000 | 118.0 | 353.6 | 1127.5 | 2040.6 | 41,290 | 443 | 2,312 | exceeded |
| udp | clang | replay | 1000 / 1000 | 100.3 | 193.3 | 1050.5 | 1585.2 | 51,963 | 446 | 2,308 | met |
| udp | rust | primary | 3000 / 3000 | 118.4 | 251.6 | 1329.3 | 2155.7 | 36,370 | 396 | 2,596 | exceeded |
| udp | rust | replay | 1000 / 1000 | 120.4 | 209.7 | 973.5 | 1531.8 | 34,159 | 394 | 2,608 | met |
