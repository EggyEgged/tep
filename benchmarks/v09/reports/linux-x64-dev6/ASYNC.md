# Async scheduling and event dispatch

Each row uses 20 shuffled rounds on one host. Times are medians in µs per full invocation, including runtime creation and teardown. Workers 0 selects the current thread. Seed 1907 marks the separate replay. The last column compares paired dev.5 / dev.6 times with a 98.82% sign interval.

| Work | Workers | Seed | dev.5 | dev.6 | GCC | Clang | Tokio | Ratio [low, high] |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| direct-ready 1 × 32768 | 0 | 37 | 325.94 | 133.26 | 130.57 | 113.21 | 130.83 | 2.445 [2.402, 3.683] |
| direct-yield 1 × 32768 | 0 | 37 | 591.35 | 230.84 | 129.67 | 112.36 | 2402.92 | 2.559 [2.533, 2.605] |
| spawn-yield 1 × 128 | 0 | 37 | 30.56 | 21.29 | 0.80 | 0.65 | 26.71 | 1.436 [1.418, 1.449] |
| spawn-yield 1 × 2048 | 0 | 37 | 457.23 | 307.48 | 13.96 | 11.42 | 411.81 | 1.497 [1.444, 1.537] |
| spawn-yield 32 × 256 | 0 | 37 | 1813.74 | 1213.60 | 34.62 | 32.22 | 1603.32 | 1.488 [1.468, 1.509] |
| retry-jobs 1 × 512 | 0 | 37 | 1214.66 | 1123.74 | 924.45 | 772.72 | 949.22 | 1.081 [1.068, 1.098] |
| retry-jobs 8 × 128 | 0 | 37 | 2409.81 | 2226.05 | 1802.00 | 1505.72 | 1852.26 | 1.080 [1.075, 1.091] |
| retry-jobs 1 × 512 | 1 | 37 | 3220.10 | 3199.16 | 2739.41 | 2389.87 | 2484.38 | 1.029 [0.797, 1.464] |
| retry-jobs 1 × 512 | 2 | 37 | 1750.87 | 1590.33 | 1261.57 | 1132.86 | 1185.86 | 1.058 [1.036, 1.160] |
| retry-jobs 1 × 512 | 4 | 37 | 1728.54 | 1600.70 | 870.90 | 845.65 | 608.02 | 1.060 [1.017, 1.106] |
| retry-jobs 1 × 512 | 12 | 37 | 5522.19 | 4573.02 | 2596.73 | 2280.34 | 820.83 | 1.107 [0.775, 1.370] |
| retry-jobs 8 × 128 | 1 | 37 | 4101.65 | 4401.70 | 3347.18 | 3005.95 | 3787.09 | 1.060 [0.864, 1.230] |
| retry-jobs 8 × 128 | 2 | 37 | 3359.87 | 2830.82 | 2354.96 | 2099.98 | 2079.71 | 1.140 [0.928, 1.287] |
| retry-jobs 8 × 128 | 4 | 37 | 3719.62 | 3651.23 | 1909.69 | 1695.36 | 1281.64 | 1.016 [0.906, 1.195] |
| retry-jobs 8 × 128 | 12 | 37 | 8530.49 | 9195.31 | 3878.12 | 4371.54 | 1596.29 | 0.980 [0.812, 1.172] |
| idle 1 × 1 | 4 | 37 | 25717.74 | 25649.63 | 25464.09 | 25546.23 | 25535.58 | 1.002 [0.995, 1.005] |
| retry-jobs 8 × 157 | 0 | 1907 | 3005.25 | 2781.66 | 2268.67 | 1900.25 | 2330.19 | 1.081 [1.077, 1.089] |
| spawn-yield 32 × 233 | 0 | 1907 | 1644.36 | 1104.81 | 31.73 | 29.42 | 1464.03 | 1.487 [1.478, 1.500] |
| direct-ready 1 × 40009 | 0 | 1907 | 396.26 | 161.03 | 158.36 | 137.69 | 163.86 | 2.456 [2.368, 2.497] |
| direct-yield 1 × 40009 | 0 | 1907 | 722.80 | 281.57 | 158.33 | 137.20 | 2963.44 | 2.580 [2.497, 2.677] |

## Time and memory by workload

These are diagnostics. The full supplemental scoreboard uses separate 99% median intervals. Here W and L require the paired interval to exclude 1. Each question mark denotes an unresolved comparison. Dashes exclude idle sleeps and the two specialized C no-peer yield bounds. Intervals are per comparison. Concurrent heap observations are one independent census each. The last columns show peak requested live bytes, retained bytes, allocation calls and median peak RSS in KiB.

| Work | Workers | Seed | vs dev.5 | vs GCC | vs Clang | vs Tokio | dev.5 live | dev.6 live | GCC live | Clang live | Tokio live | dev.6 retained | dev.6 calls | dev.5 RSS | dev.6 RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| direct-ready 1 × 32768 | 0 | 37 | W | ? | L | L | 1,472 | 1,152 | 0 | 0 | 2,592 | 0 | 3 | 2250 | 2252 |
| direct-yield 1 × 32768 | 0 | 37 | W | — | — | W | 1,496 | 1,152 | 0 | 0 | 2,656 | 0 | 3 | 2254 | 2268 |
| spawn-yield 1 × 128 | 0 | 37 | W | L | L | W | 85,368 | 43,136 | 5,120 | 5,120 | 37,920 | 0 | 260 | 2380 | 2380 |
| spawn-yield 1 × 2048 | 0 | 37 | W | L | L | W | 1,344,888 | 672,896 | 81,920 | 81,920 | 560,160 | 0 | 4100 | 3658 | 3020 |
| spawn-yield 32 × 256 | 0 | 37 | W | L | L | W | 169,336 | 85,120 | 10,240 | 10,240 | 72,736 | 0 | 16481 | 2516 | 2388 |
| retry-jobs 1 × 512 | 0 | 37 | W | L | L | L | 337,272 | 169,088 | 20,480 | 20,480 | 142,368 | 0 | 1028 | 2642 | 2598 |
| retry-jobs 8 × 128 | 0 | 37 | W | L | L | L | 85,368 | 43,136 | 5,120 | 5,120 | 37,920 | 0 | 2073 | 2380 | 2386 |
| retry-jobs 1 × 512 | 1 | 37 | ? | ? | L | ? | 315,320 | 167,896 | 20,480 | 20,480 | 141,556 | 0 | 1029 | 2760 | 2626 |
| retry-jobs 1 × 512 | 2 | 37 | W | L | L | L | 315,328 | 162,704 | 20,480 | 20,480 | 145,580 | 0 | 1029 | 2792 | 2636 |
| retry-jobs 1 × 512 | 4 | 37 | W | L | L | L | 246,048 | 96,440 | 20,480 | 20,480 | 150,304 | 0 | 1029 | 2804 | 2648 |
| retry-jobs 1 × 512 | 12 | 37 | ? | L | L | L | 96,984 | 68,184 | 20,480 | 20,480 | 177,000 | 0 | 1029 | 2642 | 2530 |
| retry-jobs 8 × 128 | 1 | 37 | ? | ? | L | ? | 85,376 | 43,144 | 5,120 | 5,120 | 40,180 | 0 | 2074 | 2496 | 2508 |
| retry-jobs 8 × 128 | 2 | 37 | ? | L | L | L | 84,408 | 41,752 | 5,120 | 5,120 | 44,204 | 0 | 2074 | 2574 | 2540 |
| retry-jobs 8 × 128 | 4 | 37 | ? | L | L | L | 77,592 | 41,368 | 5,120 | 5,120 | 52,384 | 0 | 2074 | 2552 | 2540 |
| retry-jobs 8 × 128 | 12 | 37 | ? | L | L | L | 42,520 | 24,832 | 5,120 | 5,120 | 80,616 | 0 | 2074 | 2488 | 2540 |
| idle 1 × 1 | 4 | 37 | — | — | — | — | 616 | 616 | 0 | 0 | 14,660 | 0 | 2 | 2494 | 2528 |
| retry-jobs 8 × 157 | 0 | 1907 | W | L | L | L | 104,392 | 52,648 | 6,280 | 6,280 | 46,600 | 0 | 2537 | 2380 | 2422 |
| spawn-yield 32 × 233 | 0 | 1907 | W | L | L | W | 154,248 | 77,576 | 9,320 | 9,320 | 66,664 | 0 | 15009 | 2512 | 2384 |
| direct-ready 1 × 40009 | 0 | 1907 | W | L | L | ? | 1,472 | 1,152 | 0 | 0 | 2,592 | 0 | 3 | 2258 | 2254 |
| direct-yield 1 × 40009 | 0 | 1907 | W | — | — | W | 1,496 | 1,152 | 0 | 0 | 2,656 | 0 | 3 | 2258 | 2344 |

## Scaling for a fresh page of 512 retry jobs

Rates are descriptive medians of samples. Jobs/s uses the timed invocation. Jobs/s per MiB divides that rate by peak process RSS. CPU seconds include the full child process and its worker threads, so CPU throughput includes the jobs in both warmups too. Cores divides child CPU time by process elapsed time. Switches include the two warmups. Scaling divides the median one-worker time by the median time at the stated count. Efficiency divides scaling by the worker count, excluding extra driver and reactor threads. The zero-worker case has its own execution model.

| Workers | Build | Jobs/s | Jobs/s per MiB | Jobs per CPU second | Cores | Voluntary switches | Scaling | Efficiency |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 0 | dev5 | 421,518 | 161,701 | 373,683 | 0.97 | 1.0 | — | — |
| 0 | dev6 | 455,623 | 180,004 | 402,885 | 0.97 | 1.0 | — | — |
| 0 | gcc | 553,843 | 239,341 | 491,520 | 0.98 | 1.0 | — | — |
| 0 | clang | 662,593 | 284,247 | 571,748 | 0.97 | 1.0 | — | — |
| 0 | tokio | 539,391 | 189,145 | 456,599 | 0.97 | 1.0 | — | — |
| 1 | dev5 | 159,058 | 58,331 | 115,344 | 1.08 | 33.0 | 1.00× | 100.0% |
| 1 | dev6 | 160,092 | 62,919 | 129,084 | 1.06 | 28.0 | 1.00× | 100.0% |
| 1 | gcc | 186,973 | 77,755 | 169,058 | 0.96 | 10.0 | 1.00× | 100.0% |
| 1 | clang | 214,267 | 87,953 | 195,393 | 0.97 | 10.0 | 1.00× | 100.0% |
| 1 | tokio | 206,094 | 64,819 | 155,706 | 1.07 | 53.5 | 1.00× | 100.0% |
| 2 | dev5 | 292,425 | 106,487 | 130,524 | 1.95 | 89.0 | 1.84× | 92.0% |
| 2 | dev6 | 322,398 | 121,696 | 142,032 | 1.92 | 73.0 | 2.01× | 100.6% |
| 2 | gcc | 405,852 | 166,151 | 190,193 | 1.74 | 19.0 | 2.17× | 108.6% |
| 2 | clang | 451,956 | 193,267 | 210,325 | 1.72 | 19.0 | 2.11× | 105.5% |
| 2 | tokio | 431,824 | 136,370 | 192,108 | 1.81 | 49.5 | 2.10× | 104.8% |
| 4 | dev5 | 296,204 | 107,635 | 78,270 | 3.36 | 1,321.5 | 1.86× | 46.6% |
| 4 | dev6 | 319,867 | 123,571 | 84,252 | 3.29 | 1,442.5 | 2.00× | 50.0% |
| 4 | gcc | 587,911 | 240,291 | 149,942 | 2.94 | 294.5 | 3.15× | 78.6% |
| 4 | clang | 605,449 | 252,094 | 158,630 | 2.86 | 355.0 | 2.83× | 70.7% |
| 4 | tokio | 842,095 | 269,054 | 198,813 | 2.75 | 59.0 | 4.09× | 102.2% |
| 12 | dev5 | 93,285 | 37,164 | 13,601 | 7.51 | 5,128.0 | 0.58× | 4.9% |
| 12 | dev6 | 112,243 | 44,387 | 14,022 | 7.08 | 4,845.5 | 0.70× | 5.8% |
| 12 | gcc | 197,404 | 82,345 | 33,809 | 5.70 | 2,215.5 | 1.05× | 8.8% |
| 12 | clang | 224,715 | 93,599 | 38,412 | 5.69 | 2,164.0 | 1.05× | 8.7% |
| 12 | tokio | 624,291 | 195,618 | 97,328 | 4.02 | 334.5 | 3.03× | 25.2% |

## Readiness dispatch

Median ns per ready socket, one byte per socketpair in every round. Direct lookup is independent. Transport includes write, dispatch, readiness consumption and read. Setup and teardown are outside the timing.

| Sockets | Phase | dev.5 | dev.6 | Ratio [low, high] |
|---:|---|---:|---:|---:|
| 64 | lookup | 26.4 | 3.0 | 8.764 [8.297, 9.073] |
| 64 | dispatch | 76.8 | 49.6 | 1.546 [1.392, 1.570] |
| 64 | transport | 707.9 | 693.5 | 1.021 [0.980, 1.054] |
| 384 | lookup | 89.0 | 2.7 | 33.829 [32.517, 35.085] |
| 384 | dispatch | 183.9 | 91.8 | 2.053 [1.966, 2.120] |
| 384 | transport | 1014.0 | 891.2 | 1.147 [1.087, 1.191] |
| 768 | lookup | 330.6 | 3.2 | 102.203 [98.266, 108.852] |
| 768 | dispatch | 439.9 | 115.1 | 3.856 [3.495, 4.109] |
| 768 | transport | 1407.1 | 1070.5 | 1.311 [1.243, 1.403] |
| 1536 | lookup | 1583.2 | 4.2 | 372.416 [357.486, 389.089] |
| 1536 | dispatch | 1795.7 | 158.8 | 11.346 [8.846, 12.131] |
| 1536 | transport | 3360.3 | 1371.0 | 2.387 [2.146, 2.681] |

## Task progress and idle CPU

The instrumented C probe submits 2,048 tasks per batch with 1–8 yields per task. Latency runs from submission through the last poll. Quantiles pool the last batch from ten process runs for each short probe. The 512-batch retention run is one diagnostic per build. The largest gap includes first-poll delay. CPU usage covers a 50 ms idle sleep. RSS is in KiB before submissions, after one batch, after the final batch and after shutdown.

| Workers | Batches | Build | p50 µs | p95 µs | p99 µs | p99.9 µs | Max gap µs | Idle CPU µs | RSS KiB |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---|
| 0 | 8 | dev5 | 732.10 | 1367.30 | 1536.93 | 1585.60 | 313.63 | 21.07 | 2492 / 3018 / 3082 / 3082 |
| 0 | 8 | dev6 | 582.37 | 1066.17 | 1230.66 | 1287.38 | 229.19 | 21.52 | 2496 / 2952 / 3016 / 3016 |
| 4 | 8 | dev5 | 2151.70 | 3844.13 | 4220.80 | 4463.65 | 822.16 | 25.08 | 2614 / 3000 / 3138 / 3322 |
| 4 | 8 | dev6 | 1583.14 | 3412.15 | 3839.47 | 4232.34 | 1388.51 | 24.85 | 2640 / 2930 / 3062 / 3246 |
| 0 | 512 | dev5 | 557.75 | 771.61 | 781.88 | 783.96 | 124.94 | 22.68 | 2508 / 3024 / 3088 / 3088 |
| 0 | 512 | dev6 | 334.06 | 463.63 | 469.24 | 470.61 | 77.95 | 32.93 | 2416 / 2900 / 2964 / 2964 |
