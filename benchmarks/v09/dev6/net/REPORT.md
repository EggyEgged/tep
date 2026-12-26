# Linux loopback application ledger

The same eight lanes run against each single-threaded server. Every reply is checked byte for byte. These primary medians include incomplete and client-limited cells. Only eligible cells enter the comparisons below. See [method and scope](../../../../docs/performance/NETWORKING.md).

## Fixed-work throughput

Ratios above one favor tep. Brackets give pointwise 96.1% intervals for the paired median. A decision also requires five replay blocks in the same direction. Limited cells had one or more incomplete trials or a client above 85% CPU in either phase.

| Service | dev.5 | GCC | Clang | Rust |
|---|---|---|---|---|
| http | win 1.395× [1.122, 1.423] | loss 0.729× [0.669, 0.831] | loss 0.710× [0.672, 0.832] | loss 0.438× [0.420, 0.526] |
| static | win 1.448× [1.431, 1.654] | unresolved 1.038× [0.980, 1.217] | unresolved 1.040× [0.988, 1.133] | loss 0.471× [0.461, 0.712] |
| tcp | unresolved 1.041× [0.879, 1.216] | unresolved 1.011× [0.902, 1.158] | unresolved 0.967× [0.881, 1.136] | loss 0.573× [0.534, 0.656] |
| udp | unresolved 1.057× [0.934, 1.128] | unresolved 0.699× [0.608, 0.901] | unresolved 0.640× [0.500, 0.698] | unresolved 0.686× [0.598, 1.410] |

## p99 latency at 10,000 offers/s

Ratios above one favor tep. Brackets give pointwise 96.1% intervals for the paired median. A decision also requires five replay blocks in the same direction. Limited cells had one or more incomplete trials or a client above 85% CPU in either phase.

| Service | dev.5 | GCC | Clang | Rust |
|---|---|---|---|---|
| http | limited | limited | limited | limited |
| static | limited | limited | limited | limited |
| tcp | limited | limited | limited | limited |
| udp | limited | limited | limited | limited |

## Sustained rate within a 2 ms p99 budget

Highest tested offers/s with full completion and all primary trials within budget and client limit. A dash indicates no qualifying rate. Values are lower bounds on sustainable rate over these short windows. Only the 10,000/s point has a replay.

| Service | dev.5 | tep | GCC | Clang | Rust |
|---|---:|---:|---:|---:|---:|
| http | — | — | — | — | — |
| static | — | — | — | — | — |
| tcp | — | — | — | — | — |
| udp | — | — | — | — | — |

## Efficiency for fixed work

Core rates divide operations by server CPU seconds. Memory rates divide wall throughput by server resident MiB after the trial. The client runs separately. These are descriptive medians.

| Service | Build | Ops/s | Ops/CPU s | Ops/s/MiB | RSS KiB | Status |
|---|---|---:|---:|---:|---:|---|
| http | dev5 | 124,395 | 152,652 | 47,672 | 2,672 | eligible |
| http | tep | 170,607 | 208,213 | 65,692 | 2,660 | eligible |
| http | gcc | 225,545 | 275,810 | 98,197 | 2,380 | eligible |
| http | clang | 242,917 | 303,879 | 103,644 | 2,368 | eligible |
| http | rust | 375,846 | 524,204 | 143,694 | 2,684 | eligible |
| static | dev5 | 90,581 | 118,359 | 34,610 | 2,704 | eligible |
| static | tep | 133,325 | 158,426 | 50,687 | 2,692 | eligible |
| static | gcc | 126,605 | 175,638 | 54,934 | 2,368 | eligible |
| static | clang | 124,463 | 170,986 | 53,104 | 2,380 | eligible |
| static | rust | 284,114 | 368,630 | 108,234 | 2,684 | eligible |
| tcp | dev5 | 241,423 | 313,337 | 100,250 | 2,420 | eligible |
| tcp | tep | 245,095 | 320,029 | 105,987 | 2,404 | eligible |
| tcp | gcc | 259,236 | 327,769 | 113,057 | 2,348 | eligible |
| tcp | clang | 266,830 | 343,542 | 117,079 | 2,320 | eligible |
| tcp | rust | 443,327 | 654,310 | 171,363 | 2,664 | eligible |
| udp | dev5 | 404,977 | 513,970 | 174,878 | 2,412 | eligible |
| udp | tep | 418,133 | 525,964 | 177,842 | 2,404 | eligible |
| udp | gcc | 646,676 | 878,390 | 283,320 | 2,324 | eligible |
| udp | clang | 645,113 | 891,170 | 286,717 | 2,308 | eligible |
| udp | rust | 464,998 | 613,452 | 183,420 | 2,592 | eligible |

## All primary cells

Rates and latency quantiles (µs) are medians over trials. Counts are totals. Tail values describe completed requests only. CPU is the maximum client CPU fraction.

| Service | Mode | Build | Offered | Done | Dropped | Failed | Timeout | Ops/s | p50 | p95 | p99 | p99.9 | CPU | Status |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| http | fixed | dev5 | 55296 | 55296 | 0 | 0 | 0 | 124,395 | 62.4 | 73.1 | 101.9 | 154.1 | 51.5% | eligible |
| http | fixed | tep | 55296 | 55296 | 0 | 0 | 0 | 170,607 | 45.3 | 57.2 | 82.9 | 176.4 | 52.8% | eligible |
| http | fixed | gcc | 55296 | 55296 | 0 | 0 | 0 | 225,545 | 33.0 | 39.9 | 63.9 | 116.8 | 53.5% | eligible |
| http | fixed | clang | 55296 | 55296 | 0 | 0 | 0 | 242,917 | 31.5 | 37.1 | 63.4 | 137.2 | 54.1% | eligible |
| http | fixed | rust | 55296 | 55296 | 0 | 0 | 0 | 375,846 | 18.7 | 23.1 | 31.6 | 95.7 | 70.0% | eligible |
| http | sustained 10k | dev5 | 7200 | 7144 | 56 | 0 | 0 | 9,957 | 89.7 | 126.7 | 773.6 | 1112.0 | 20.5% | incomplete |
| http | sustained 10k | tep | 7200 | 7105 | 95 | 0 | 0 | 9,912 | 88.5 | 160.4 | 1033.6 | 1456.8 | 18.4% | incomplete |
| http | sustained 10k | gcc | 7200 | 7026 | 174 | 0 | 0 | 9,790 | 88.6 | 202.3 | 1343.4 | 1863.8 | 19.7% | incomplete |
| http | sustained 10k | clang | 7200 | 7113 | 87 | 0 | 0 | 9,961 | 88.1 | 118.2 | 839.7 | 1515.3 | 20.7% | incomplete |
| http | sustained 10k | rust | 7200 | 7101 | 99 | 0 | 0 | 9,918 | 81.1 | 221.4 | 874.4 | 1336.7 | 19.4% | incomplete |
| http | sustained 40k | dev5 | 28800 | 28318 | 482 | 0 | 0 | 39,497 | 45.9 | 70.1 | 207.9 | 497.2 | 27.8% | incomplete |
| http | sustained 40k | tep | 28800 | 28487 | 313 | 0 | 0 | 39,891 | 41.4 | 71.5 | 107.9 | 303.4 | 28.3% | incomplete |
| http | sustained 40k | gcc | 28800 | 28521 | 279 | 0 | 0 | 39,641 | 41.5 | 73.3 | 93.5 | 513.0 | 31.0% | incomplete |
| http | sustained 40k | clang | 28800 | 28016 | 784 | 0 | 0 | 39,054 | 41.5 | 74.4 | 143.6 | 887.1 | 28.9% | incomplete |
| http | sustained 40k | rust | 28800 | 27937 | 863 | 0 | 0 | 39,320 | 39.8 | 71.5 | 212.5 | 587.4 | 32.1% | incomplete |
| http | sustained 100k | dev5 | 72000 | 69505 | 2495 | 0 | 0 | 99,020 | 18.4 | 73.3 | 109.5 | 177.6 | 45.1% | incomplete |
| http | sustained 100k | tep | 72000 | 69920 | 2080 | 0 | 0 | 99,382 | 23.2 | 63.7 | 69.8 | 128.9 | 38.8% | incomplete |
| http | sustained 100k | gcc | 72000 | 70914 | 1086 | 0 | 0 | 98,975 | 31.7 | 64.3 | 68.8 | 355.8 | 33.8% | incomplete |
| http | sustained 100k | clang | 72000 | 70666 | 1334 | 0 | 0 | 99,101 | 32.5 | 64.3 | 67.9 | 322.3 | 35.3% | incomplete |
| http | sustained 100k | rust | 72000 | 71029 | 971 | 0 | 0 | 99,663 | 28.4 | 66.2 | 69.0 | 157.2 | 45.6% | incomplete |
| http | burst 10k | dev5 | 7200 | 7086 | 114 | 0 | 0 | 9,893 | 240.5 | 489.9 | 1414.4 | 1704.5 | 19.4% | incomplete |
| http | burst 10k | tep | 7200 | 6994 | 206 | 0 | 0 | 9,852 | 222.5 | 381.6 | 1862.5 | 1930.1 | 15.7% | incomplete |
| http | burst 10k | gcc | 7200 | 6974 | 226 | 0 | 0 | 9,722 | 209.2 | 439.9 | 1661.6 | 1911.4 | 15.2% | incomplete |
| http | burst 10k | clang | 7200 | 7096 | 104 | 0 | 0 | 9,960 | 201.1 | 353.3 | 1176.2 | 1213.0 | 14.3% | incomplete |
| http | burst 10k | rust | 7200 | 7033 | 167 | 0 | 0 | 9,878 | 161.1 | 394.0 | 1314.5 | 1390.7 | 15.2% | incomplete |
| static | fixed | dev5 | 55296 | 55296 | 0 | 0 | 0 | 90,581 | 84.6 | 106.4 | 146.8 | 416.8 | 59.2% | eligible |
| static | fixed | tep | 55296 | 55296 | 0 | 0 | 0 | 133,325 | 57.8 | 71.2 | 98.5 | 157.8 | 57.5% | eligible |
| static | fixed | gcc | 55296 | 55296 | 0 | 0 | 0 | 126,605 | 58.6 | 76.5 | 104.4 | 182.0 | 66.8% | eligible |
| static | fixed | clang | 55296 | 55296 | 0 | 0 | 0 | 124,463 | 59.1 | 81.5 | 105.1 | 173.7 | 67.0% | eligible |
| static | fixed | rust | 55296 | 55296 | 0 | 0 | 0 | 284,114 | 25.3 | 33.7 | 54.4 | 135.9 | 75.9% | eligible |
| static | sustained 10k | dev5 | 7200 | 7136 | 64 | 0 | 0 | 9,988 | 94.6 | 118.4 | 590.8 | 954.0 | 23.8% | incomplete |
| static | sustained 10k | tep | 7200 | 7086 | 114 | 0 | 0 | 9,864 | 92.8 | 264.4 | 1142.5 | 1705.1 | 21.6% | incomplete |
| static | sustained 10k | gcc | 7200 | 7133 | 67 | 0 | 0 | 9,961 | 93.5 | 151.1 | 1048.6 | 1673.5 | 26.3% | incomplete |
| static | sustained 10k | clang | 7200 | 7099 | 101 | 0 | 0 | 9,869 | 95.2 | 137.9 | 1142.2 | 1505.7 | 27.5% | incomplete |
| static | sustained 10k | rust | 7200 | 7147 | 53 | 0 | 0 | 9,951 | 88.6 | 144.5 | 757.3 | 1070.6 | 24.3% | incomplete |
| static | sustained 40k | dev5 | 28800 | 27440 | 1360 | 0 | 0 | 39,737 | 40.7 | 72.4 | 135.3 | 435.8 | 41.3% | incomplete |
| static | sustained 40k | tep | 28800 | 28599 | 201 | 0 | 0 | 39,803 | 41.2 | 70.2 | 84.1 | 458.3 | 30.6% | incomplete |
| static | sustained 40k | gcc | 28800 | 28419 | 381 | 0 | 0 | 39,770 | 40.0 | 74.8 | 147.6 | 322.9 | 36.8% | incomplete |
| static | sustained 40k | clang | 28800 | 28568 | 232 | 0 | 0 | 39,966 | 39.6 | 73.7 | 87.1 | 176.5 | 37.0% | incomplete |
| static | sustained 40k | rust | 28800 | 28600 | 200 | 0 | 0 | 39,761 | 41.7 | 73.5 | 124.9 | 529.4 | 38.7% | incomplete |
| static | sustained 100k | dev5 | 72000 | 62272 | 9728 | 0 | 0 | 89,312 | 86.8 | 102.6 | 134.3 | 172.0 | 56.7% | incomplete |
| static | sustained 100k | tep | 72000 | 69689 | 2311 | 0 | 0 | 98,651 | 18.0 | 52.6 | 94.0 | 210.6 | 46.8% | incomplete |
| static | sustained 100k | gcc | 72000 | 68464 | 3536 | 0 | 0 | 98,977 | 19.6 | 45.6 | 83.4 | 281.9 | 60.9% | incomplete |
| static | sustained 100k | clang | 72000 | 70210 | 1790 | 0 | 0 | 99,577 | 19.4 | 42.8 | 87.9 | 124.9 | 60.8% | incomplete |
| static | sustained 100k | rust | 72000 | 70795 | 1205 | 0 | 0 | 98,493 | 16.5 | 65.6 | 69.2 | 380.2 | 47.7% | incomplete |
| static | burst 10k | dev5 | 7200 | 7148 | 52 | 0 | 0 | 10,004 | 290.6 | 463.9 | 951.5 | 1235.4 | 27.8% | incomplete |
| static | burst 10k | tep | 7200 | 7126 | 74 | 0 | 0 | 9,968 | 265.4 | 422.5 | 1040.4 | 1357.0 | 21.1% | incomplete |
| static | burst 10k | gcc | 7200 | 7112 | 88 | 0 | 0 | 9,953 | 320.6 | 465.0 | 1261.2 | 1359.9 | 28.9% | incomplete |
| static | burst 10k | clang | 7200 | 7110 | 90 | 0 | 0 | 10,052 | 286.0 | 466.1 | 559.7 | 738.1 | 27.8% | incomplete |
| static | burst 10k | rust | 7200 | 7085 | 115 | 0 | 0 | 9,965 | 198.1 | 298.1 | 1328.8 | 1530.1 | 19.4% | incomplete |
| tcp | fixed | dev5 | 55296 | 55296 | 0 | 0 | 0 | 241,423 | 30.2 | 43.6 | 58.4 | 129.8 | 64.2% | eligible |
| tcp | fixed | tep | 55296 | 55296 | 0 | 0 | 0 | 245,095 | 27.7 | 55.6 | 69.1 | 114.2 | 65.9% | eligible |
| tcp | fixed | gcc | 55296 | 55296 | 0 | 0 | 0 | 259,236 | 29.3 | 35.6 | 62.6 | 100.0 | 59.8% | eligible |
| tcp | fixed | clang | 55296 | 55296 | 0 | 0 | 0 | 266,830 | 28.5 | 34.3 | 52.2 | 107.2 | 58.5% | eligible |
| tcp | fixed | rust | 55296 | 55296 | 0 | 0 | 0 | 443,327 | 14.4 | 18.8 | 28.9 | 72.8 | 66.0% | eligible |
| tcp | sustained 10k | dev5 | 7200 | 7099 | 101 | 0 | 0 | 9,913 | 88.3 | 276.3 | 1004.3 | 1490.9 | 21.3% | incomplete |
| tcp | sustained 10k | tep | 7200 | 7118 | 82 | 0 | 0 | 9,920 | 87.6 | 142.4 | 992.7 | 1420.0 | 19.8% | incomplete |
| tcp | sustained 10k | gcc | 7200 | 7014 | 186 | 0 | 0 | 9,852 | 86.4 | 241.2 | 1158.2 | 1560.5 | 20.4% | incomplete |
| tcp | sustained 10k | clang | 7200 | 7018 | 182 | 0 | 0 | 9,764 | 88.6 | 216.5 | 1250.1 | 1786.0 | 19.2% | incomplete |
| tcp | sustained 10k | rust | 7200 | 7046 | 154 | 0 | 0 | 9,907 | 87.0 | 184.0 | 904.0 | 1370.8 | 20.5% | incomplete |
| tcp | sustained 40k | dev5 | 28800 | 28517 | 283 | 0 | 0 | 39,926 | 39.9 | 73.8 | 91.1 | 291.7 | 29.4% | incomplete |
| tcp | sustained 40k | tep | 28800 | 28564 | 236 | 0 | 0 | 39,690 | 40.2 | 71.3 | 90.5 | 676.4 | 32.9% | incomplete |
| tcp | sustained 40k | gcc | 28800 | 28650 | 150 | 0 | 0 | 39,935 | 39.7 | 73.8 | 85.5 | 258.4 | 29.5% | incomplete |
| tcp | sustained 40k | clang | 28800 | 28401 | 399 | 0 | 0 | 39,442 | 40.9 | 74.5 | 97.6 | 825.1 | 32.0% | incomplete |
| tcp | sustained 40k | rust | 28800 | 28410 | 390 | 0 | 0 | 39,543 | 40.1 | 71.6 | 128.8 | 500.6 | 33.1% | incomplete |
| tcp | sustained 100k | dev5 | 72000 | 71113 | 887 | 0 | 0 | 99,385 | 30.3 | 64.3 | 67.3 | 133.8 | 34.2% | incomplete |
| tcp | sustained 100k | tep | 72000 | 71197 | 803 | 0 | 0 | 99,427 | 29.7 | 65.3 | 67.5 | 286.6 | 34.3% | incomplete |
| tcp | sustained 100k | gcc | 72000 | 71008 | 992 | 0 | 0 | 99,363 | 31.9 | 64.6 | 74.8 | 283.6 | 36.6% | incomplete |
| tcp | sustained 100k | clang | 72000 | 71024 | 976 | 0 | 0 | 99,623 | 30.4 | 64.4 | 68.6 | 120.8 | 33.7% | incomplete |
| tcp | sustained 100k | rust | 72000 | 68621 | 3379 | 0 | 0 | 99,546 | 29.4 | 67.8 | 70.0 | 235.1 | 35.3% | incomplete |
| tcp | burst 10k | dev5 | 7200 | 7037 | 163 | 0 | 0 | 9,919 | 186.9 | 354.7 | 1333.3 | 1453.0 | 15.6% | incomplete |
| tcp | burst 10k | tep | 7200 | 7063 | 137 | 0 | 0 | 9,874 | 179.1 | 346.2 | 1363.0 | 1534.6 | 16.4% | incomplete |
| tcp | burst 10k | gcc | 7200 | 7001 | 199 | 0 | 0 | 9,866 | 207.2 | 537.9 | 1305.4 | 1374.1 | 15.5% | incomplete |
| tcp | burst 10k | clang | 7200 | 7023 | 177 | 0 | 0 | 9,846 | 199.7 | 383.8 | 1441.0 | 1522.0 | 17.4% | incomplete |
| tcp | burst 10k | rust | 7200 | 7035 | 165 | 0 | 0 | 9,791 | 168.8 | 282.4 | 1213.3 | 1258.3 | 14.4% | incomplete |
| udp | fixed | dev5 | 55296 | 55296 | 0 | 0 | 0 | 404,977 | 19.1 | 23.7 | 36.2 | 82.0 | 76.8% | eligible |
| udp | fixed | tep | 55296 | 55296 | 0 | 0 | 0 | 418,133 | 18.8 | 22.8 | 36.3 | 84.6 | 77.8% | eligible |
| udp | fixed | gcc | 55296 | 55296 | 0 | 0 | 0 | 646,676 | 9.5 | 13.2 | 15.5 | 42.6 | 70.6% | eligible |
| udp | fixed | clang | 55296 | 55296 | 0 | 0 | 0 | 645,113 | 9.5 | 13.2 | 15.4 | 28.2 | 70.8% | eligible |
| udp | fixed | rust | 55296 | 55296 | 0 | 0 | 0 | 464,998 | 11.7 | 27.6 | 33.3 | 57.3 | 71.8% | eligible |
| udp | sustained 10k | dev5 | 7200 | 7013 | 187 | 0 | 0 | 9,900 | 88.1 | 152.6 | 828.3 | 1631.0 | 19.4% | incomplete |
| udp | sustained 10k | tep | 7200 | 7061 | 139 | 0 | 0 | 9,902 | 85.2 | 139.8 | 1047.8 | 1663.1 | 17.5% | incomplete |
| udp | sustained 10k | gcc | 7200 | 7056 | 144 | 0 | 0 | 9,851 | 82.8 | 177.8 | 1035.1 | 1615.0 | 18.5% | incomplete |
| udp | sustained 10k | clang | 7200 | 7123 | 77 | 0 | 0 | 9,965 | 84.6 | 271.4 | 777.8 | 1375.3 | 19.9% | incomplete |
| udp | sustained 10k | rust | 7200 | 7011 | 189 | 0 | 0 | 9,852 | 84.7 | 205.8 | 1152.6 | 1661.3 | 20.9% | incomplete |
| udp | sustained 40k | dev5 | 28800 | 28310 | 490 | 0 | 0 | 39,355 | 41.3 | 76.4 | 120.9 | 879.2 | 32.0% | incomplete |
| udp | sustained 40k | tep | 28800 | 28403 | 397 | 0 | 0 | 39,589 | 40.6 | 76.5 | 116.1 | 829.6 | 32.3% | incomplete |
| udp | sustained 40k | gcc | 28800 | 28175 | 625 | 0 | 0 | 39,359 | 38.8 | 75.6 | 126.1 | 811.8 | 30.4% | incomplete |
| udp | sustained 40k | clang | 28800 | 28170 | 630 | 0 | 0 | 39,104 | 40.0 | 76.2 | 164.7 | 951.3 | 32.5% | incomplete |
| udp | sustained 40k | rust | 28800 | 27908 | 892 | 0 | 0 | 38,863 | 39.8 | 79.8 | 300.9 | 1038.3 | 33.2% | incomplete |
| udp | sustained 100k | dev5 | 72000 | 70349 | 1651 | 0 | 0 | 98,750 | 25.8 | 60.7 | 70.9 | 451.0 | 37.0% | incomplete |
| udp | sustained 100k | tep | 72000 | 71041 | 959 | 0 | 0 | 99,429 | 26.7 | 61.3 | 65.5 | 364.6 | 36.7% | incomplete |
| udp | sustained 100k | gcc | 72000 | 70700 | 1300 | 0 | 0 | 99,059 | 24.2 | 66.6 | 69.7 | 285.1 | 46.9% | incomplete |
| udp | sustained 100k | clang | 72000 | 71187 | 813 | 0 | 0 | 98,762 | 24.5 | 66.9 | 74.0 | 298.0 | 37.4% | incomplete |
| udp | sustained 100k | rust | 72000 | 71200 | 800 | 0 | 0 | 98,487 | 24.1 | 65.6 | 68.5 | 535.1 | 38.9% | incomplete |
| udp | burst 10k | dev5 | 7200 | 7090 | 110 | 0 | 0 | 9,974 | 165.4 | 243.8 | 854.4 | 909.1 | 13.6% | incomplete |
| udp | burst 10k | tep | 7200 | 6888 | 312 | 0 | 0 | 9,772 | 160.9 | 323.6 | 1913.4 | 1926.5 | 13.3% | incomplete |
| udp | burst 10k | gcc | 7200 | 7101 | 99 | 0 | 0 | 9,980 | 140.8 | 260.3 | 1354.1 | 1497.1 | 10.9% | incomplete |
| udp | burst 10k | clang | 7200 | 7110 | 90 | 0 | 0 | 9,984 | 146.0 | 423.8 | 1049.0 | 1208.3 | 11.9% | incomplete |
| udp | burst 10k | rust | 7200 | 7148 | 52 | 0 | 0 | 10,078 | 138.9 | 199.7 | 762.9 | 854.9 | 10.6% | incomplete |

## All replay cells

Rates and latency quantiles (µs) are medians over trials. Counts are totals. Tail values describe completed requests only. CPU is the maximum client CPU fraction.

| Service | Mode | Build | Offered | Done | Dropped | Failed | Timeout | Ops/s | p50 | p95 | p99 | p99.9 | CPU | Status |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| http | fixed | dev5 | 35840 | 35840 | 0 | 0 | 0 | 124,951 | 62.0 | 75.8 | 103.8 | 175.8 | 52.1% | eligible |
| http | fixed | tep | 35840 | 35840 | 0 | 0 | 0 | 176,803 | 43.9 | 51.3 | 71.8 | 131.1 | 52.7% | eligible |
| http | fixed | gcc | 35840 | 35840 | 0 | 0 | 0 | 242,919 | 31.5 | 36.1 | 53.5 | 129.0 | 52.6% | eligible |
| http | fixed | clang | 35840 | 35840 | 0 | 0 | 0 | 237,401 | 32.0 | 39.1 | 56.9 | 125.2 | 52.4% | eligible |
| http | fixed | rust | 35840 | 35840 | 0 | 0 | 0 | 406,578 | 18.2 | 20.6 | 27.5 | 84.1 | 68.9% | eligible |
| http | sustained 10k | dev5 | 4000 | 3970 | 30 | 0 | 0 | 9,975 | 91.5 | 140.6 | 787.6 | 1145.2 | 19.9% | incomplete |
| http | sustained 10k | tep | 4000 | 3975 | 25 | 0 | 0 | 9,998 | 90.4 | 121.9 | 340.4 | 609.5 | 18.8% | incomplete |
| http | sustained 10k | gcc | 4000 | 3965 | 35 | 0 | 0 | 9,969 | 89.2 | 122.0 | 787.7 | 1100.5 | 19.0% | incomplete |
| http | sustained 10k | clang | 4000 | 3970 | 30 | 0 | 0 | 9,968 | 88.7 | 130.8 | 549.3 | 1072.2 | 19.2% | incomplete |
| http | sustained 10k | rust | 4000 | 3982 | 18 | 0 | 0 | 9,999 | 85.6 | 110.4 | 470.3 | 1019.0 | 19.9% | incomplete |
| static | fixed | dev5 | 35840 | 35840 | 0 | 0 | 0 | 92,482 | 84.5 | 100.2 | 120.2 | 166.1 | 58.3% | eligible |
| static | fixed | tep | 35840 | 35840 | 0 | 0 | 0 | 134,687 | 57.5 | 70.9 | 93.0 | 130.1 | 56.3% | eligible |
| static | fixed | gcc | 35840 | 35840 | 0 | 0 | 0 | 132,243 | 58.6 | 73.7 | 106.1 | 196.2 | 67.0% | eligible |
| static | fixed | clang | 35840 | 35840 | 0 | 0 | 0 | 133,200 | 58.2 | 72.8 | 101.3 | 157.4 | 67.5% | eligible |
| static | fixed | rust | 35840 | 35840 | 0 | 0 | 0 | 288,307 | 25.2 | 31.7 | 40.3 | 104.6 | 75.1% | eligible |
| static | sustained 10k | dev5 | 4000 | 3984 | 16 | 0 | 0 | 9,982 | 93.4 | 120.0 | 667.0 | 1040.5 | 23.3% | incomplete |
| static | sustained 10k | tep | 4000 | 3968 | 32 | 0 | 0 | 9,927 | 95.9 | 133.8 | 970.5 | 1454.9 | 21.5% | incomplete |
| static | sustained 10k | gcc | 4000 | 3965 | 35 | 0 | 0 | 9,919 | 95.3 | 171.3 | 1335.6 | 1858.0 | 27.5% | incomplete |
| static | sustained 10k | clang | 4000 | 3962 | 38 | 0 | 0 | 9,862 | 95.4 | 132.8 | 987.9 | 1173.7 | 27.2% | incomplete |
| static | sustained 10k | rust | 4000 | 3966 | 34 | 0 | 0 | 9,912 | 90.2 | 126.4 | 1420.4 | 2129.0 | 24.5% | incomplete |
| tcp | fixed | dev5 | 35840 | 35840 | 0 | 0 | 0 | 279,512 | 27.5 | 32.1 | 51.5 | 124.4 | 64.4% | eligible |
| tcp | fixed | tep | 35840 | 35840 | 0 | 0 | 0 | 282,954 | 27.4 | 33.9 | 43.2 | 117.6 | 65.1% | eligible |
| tcp | fixed | gcc | 35840 | 35840 | 0 | 0 | 0 | 269,236 | 28.2 | 33.2 | 52.3 | 125.8 | 58.2% | eligible |
| tcp | fixed | clang | 35840 | 35840 | 0 | 0 | 0 | 270,332 | 28.4 | 32.8 | 48.7 | 114.1 | 58.1% | eligible |
| tcp | fixed | rust | 35840 | 35840 | 0 | 0 | 0 | 442,537 | 14.3 | 20.1 | 31.3 | 106.2 | 65.0% | eligible |
| tcp | sustained 10k | dev5 | 4000 | 3980 | 20 | 0 | 0 | 9,990 | 87.6 | 109.5 | 415.0 | 1104.7 | 19.2% | incomplete |
| tcp | sustained 10k | tep | 4000 | 3979 | 21 | 0 | 0 | 9,990 | 88.6 | 109.0 | 355.5 | 958.0 | 21.3% | incomplete |
| tcp | sustained 10k | gcc | 4000 | 3969 | 31 | 0 | 0 | 9,999 | 86.9 | 107.8 | 311.4 | 691.0 | 19.2% | incomplete |
| tcp | sustained 10k | clang | 4000 | 3951 | 49 | 0 | 0 | 9,895 | 88.2 | 114.8 | 967.9 | 1486.5 | 21.4% | incomplete |
| tcp | sustained 10k | rust | 4000 | 3983 | 17 | 0 | 0 | 9,964 | 84.2 | 112.1 | 492.8 | 1194.5 | 20.3% | incomplete |
| udp | fixed | dev5 | 35840 | 35840 | 0 | 0 | 0 | 431,335 | 18.0 | 22.2 | 28.9 | 68.5 | 77.4% | eligible |
| udp | fixed | tep | 35840 | 35840 | 0 | 0 | 0 | 440,270 | 17.7 | 20.9 | 27.6 | 53.3 | 77.3% | eligible |
| udp | fixed | gcc | 35840 | 35840 | 0 | 0 | 0 | 640,927 | 9.4 | 13.3 | 16.1 | 58.8 | 70.6% | eligible |
| udp | fixed | clang | 35840 | 35840 | 0 | 0 | 0 | 627,993 | 9.6 | 13.6 | 23.4 | 87.2 | 70.5% | eligible |
| udp | fixed | rust | 35840 | 35840 | 0 | 0 | 0 | 645,571 | 9.7 | 13.7 | 22.7 | 34.6 | 71.1% | eligible |
| udp | sustained 10k | dev5 | 4000 | 3942 | 58 | 0 | 0 | 9,788 | 87.1 | 185.0 | 1141.5 | 1346.5 | 17.8% | incomplete |
| udp | sustained 10k | tep | 4000 | 3964 | 36 | 0 | 0 | 9,958 | 82.9 | 107.4 | 690.4 | 1180.6 | 18.5% | incomplete |
| udp | sustained 10k | gcc | 4000 | 3931 | 69 | 0 | 0 | 9,814 | 83.2 | 260.8 | 1243.9 | 1551.8 | 21.5% | incomplete |
| udp | sustained 10k | clang | 4000 | 3950 | 50 | 0 | 0 | 9,803 | 83.6 | 235.4 | 1142.1 | 1761.2 | 18.4% | incomplete |
| udp | sustained 10k | rust | 4000 | 3972 | 28 | 0 | 0 | 10,001 | 83.3 | 100.2 | 227.0 | 823.4 | 18.7% | incomplete |
