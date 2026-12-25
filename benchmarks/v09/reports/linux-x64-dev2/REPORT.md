# Compiler measurements · 0.9.0-dev.2

[Interactive report](index.html) · [Interpretation](../../../../docs/performance/DEV2.md) · [CSV](../../results/linux-x64-dev2/measurements.csv) · [Raw observations](../../results/linux-x64-dev2/raw.json.gz)

## How to read the measurements

All durations below are medians in ms. Ratios divide the comparison time by the dev.2 time. For 20 or more trials the brackets divide opposite ends of distribution-free 99% median intervals. The fastest available external comparator is selected separately for each boundary. Its interval accounts for all measured competitors, including uncertainty about which is fastest. A range spanning 1 is inconclusive. Smaller trials are exploratory. Coverage applies per comparison, with no correction across workloads.

The driver interval measures a version query. Direct runs use fresh processes and output paths. Project runs include package or Make overhead. The edit rows keep prior outputs and apply changes in sequence. The history rows use direct release builds of a single file. Editor and REPL rows time one response in an initialized session. Phase rows exclude process launch and teardown. A run row times the built executable through exit. RSS in the CSV is the largest individual process peak observed by wait4. Session resident_kib is measured after a successful repair or expression. Time fields in the CSV are nanoseconds. Source throughput uses bytes per second.

N counts records, queries, instances, imported modules or packages, or dependent arithmetic operations. Editor N counts preceding statements. The zero row is a small document. Declarations N counts the operations in functions loaded by the REPL. The worker series shows the configured limit, with all eight physical cores available. See [the session and scaling protocols](../../dev2/README.md).

C checks include name and type analysis. Rust emits metadata. The languages differ in safety guarantees, runtime and debug information. Missing cells represent unsupported or unmeasured boundaries. See [the contracts](../../dev2/competition.md) for flags and checksum requirements.

## Phase

| Workload | Metric | N | Trials | 0.8 | dev.1 | dev.2 | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|
| records | lex | 256 | 20 | 0.2720 | 0.2739 | 0.1262 | 2.17× [2.08, 2.25] faster | — |
| records | parse | 256 | 20 | 0.1347 | 0.1407 | 0.1237 | 1.14× [1.08, 1.21] faster | — |
| records | resolve | 256 | 20 | 7.4955 | 7.7690 | 1.2343 | 6.29× [6.05, 6.54] faster | — |
| records | check | 256 | 20 | 65.6981 | 42.7177 | 2.5129 | 17.00× [16.31, 18.76] faster | — |
| records | ownership | 256 | 20 | 8.7631 | 1.6256 | 0.1419 | 11.46× [10.68, 12.46] faster | — |
| records | llvm | 256 | 20 | 2.6051 | 2.7083 | 2.7628 | 0.98× [0.95, 1.02] inconclusive | — |
| records | lex | 512 | 20 | 0.5408 | 0.5124 | 0.2760 | 1.86× [1.82, 1.91] faster | — |
| records | parse | 512 | 20 | 0.2762 | 0.2891 | 0.2620 | 1.10× [1.03, 1.16] faster | — |
| records | resolve | 512 | 20 | 7.5861 | 7.6887 | 1.2234 | 6.28× [5.80, 6.57] faster | — |
| records | check | 512 | 20 | 89.5541 | 46.0017 | 3.6514 | 12.60× [12.03, 13.20] faster | — |
| records | ownership | 512 | 20 | 31.9626 | 3.4499 | 0.2882 | 11.97× [10.64, 13.06] faster | — |
| records | llvm | 512 | 20 | 5.3716 | 5.4878 | 5.4167 | 1.01× [0.96, 1.06] inconclusive | — |
| records | lex | 1024 | 20 | 1.1112 | 1.0891 | 0.6830 | 1.59× [1.57, 1.84] faster | — |
| records | parse | 1024 | 20 | 0.5957 | 0.5657 | 0.5595 | 1.01× [0.96, 1.12] inconclusive | — |
| records | resolve | 1024 | 20 | 7.8589 | 7.6707 | 1.2427 | 6.17× [5.96, 6.41] faster | — |
| records | check | 1024 | 20 | 180.2946 | 51.5491 | 6.1763 | 8.35× [7.95, 8.65] faster | — |
| records | ownership | 1024 | 20 | 120.4319 | 7.2630 | 0.5834 | 12.45× [11.17, 13.25] faster | — |
| records | llvm | 1024 | 20 | 10.6908 | 11.0824 | 11.1624 | 0.99× [0.97, 1.03] inconclusive | — |
| instances | unification | 1024 | 20 | 0.1012 | 0.0945 | 0.1011 | 0.94× [0.91, 0.97] slower | — |
| instances | trait_queries | 1024 | 20 | 0.1244 | 0.0920 | 0.0473 | 1.94× [1.83, 2.07] faster | — |
| instances | constant_queries | 32 | 20 | 0.0162 | 0.0162 | 0.0160 | 1.01× [0.96, 1.06] inconclusive | — |
| instances | specialization_check | 32 | 20 | 55.3240 | 40.7187 | 22.8406 | 1.78× [1.71, 1.83] faster | — |

## Release file

| Workload | Metric | N | Trials | 0.8 | dev.1 | dev.2 | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|
| hello.tep | fresh | 1 | 20 | 114.2463 | 98.7689 | 46.8150 | 2.11× [2.05, 2.18] faster | — |
| hello.tep | unchanged | 1 | 20 | 11.4944 | 11.4805 | 2.6105 | 4.40× [4.16, 4.57] faster | — |
| hello.tep | edit | 1 | 20 | 113.7357 | 98.9931 | 46.8647 | 2.11× [2.03, 2.16] faster | — |

## Session

| Workload | Metric | N | Trials | 0.8 | dev.1 | dev.2 | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|
| editor | diagnostic | 0 | 20 | 57.5453 | 43.7916 | 2.0182 | 21.70× [20.27, 22.78] faster | — |
| repl | expression | 1 | 20 | 57.1067 | 41.9662 | 0.9020 | 46.52× [41.53, 48.62] faster | — |
| editor | diagnostic | 512 | 20 | 87.8982 | 50.3576 | 5.3069 | 9.49× [9.14, 9.94] faster | — |
| editor | diagnostic | 8192 | 20 | 505.5066 | 148.2158 | 51.1106 | 2.90× [2.78, 2.97] faster | — |
| modules | initialize | 8 | 4 | 60.6822 | 45.9508 | 4.8677 | 9.44× exploratory | — |
| modules | open | 8 | 4 | 57.3081 | 42.7406 | 1.2172 | 35.11× exploratory | — |
| modules | private_body | 8 | 4 | 57.8509 | 43.1858 | 1.1624 | 37.15× exploratory | — |
| modules | diagnostic | 8 | 4 | 58.1573 | 44.0631 | 1.4599 | 30.18× exploratory | — |
| modules | repair | 8 | 4 | 57.2869 | 42.6409 | 0.8362 | 50.99× exploratory | — |
| modules | shutdown | 8 | 4 | 1.6059 | 1.6736 | 1.2146 | 1.38× exploratory | — |
| modules | initialize | 64 | 4 | 62.2079 | 47.4804 | 6.7722 | 7.01× exploratory | — |
| modules | open | 64 | 4 | 56.8415 | 42.9779 | 2.4459 | 17.57× exploratory | — |
| modules | private_body | 64 | 4 | 58.7851 | 42.8467 | 2.5440 | 16.84× exploratory | — |
| modules | diagnostic | 64 | 4 | 60.0416 | 43.6935 | 2.9345 | 14.89× exploratory | — |
| modules | repair | 64 | 4 | 58.7465 | 42.4219 | 2.3774 | 17.84× exploratory | — |
| modules | shutdown | 64 | 4 | 1.8171 | 2.1016 | 1.5916 | 1.32× exploratory | — |
| declarations | expression | 512 | 4 | 84.1827 | 46.4312 | 2.3802 | 19.51× exploratory | — |
| declarations | expression | 8192 | 4 | 481.5232 | 119.0945 | 27.9443 | 4.26× exploratory | — |

## Driver

| Workload | Metric | N | Trials | 0.8 | dev.1 | dev.2 | Make | Cargo | Clang | GCC | rustc | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| driver | startup | 1 | 20 | 1.0878 | 1.1111 | 1.1738 | 1.1292 | 5.0600 | 9.5161 | 0.6324 | 7.5133 | 0.95× [0.83, 1.02] inconclusive | GCC 0.54× [0.49, 0.62] slower |

## Direct

| Workload | Metric | N | Trials | 0.8 | dev.1 | dev.2 | Clang | GCC | rustc | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|---|---|---|
| hello | diagnostic | 1 | 20 | 59.9735 | 45.6440 | 3.9360 | 12.2018 | 7.1975 | 17.0088 | 11.60× [11.17, 12.06] faster | GCC 1.83× [1.75, 1.95] faster |
| hello | check | 1 | 20 | 60.2846 | 45.6831 | 3.7785 | 12.7556 | 7.2505 | 13.6003 | 12.09× [11.50, 12.47] faster | GCC 1.92× [1.79, 2.01] faster |
| hello | object | 1 | 20 | 85.1470 | 70.5155 | 19.4976 | 16.2434 | 14.1615 | 22.1759 | 3.62× [3.51, 3.75] faster | GCC 0.73× [0.70, 0.76] slower |
| hello | link | 1 | 20 | 25.3971 | 25.5363 | 24.9761 | 23.9265 | 15.5725 | — | 1.02× [0.96, 1.06] inconclusive | GCC 0.62× [0.58, 0.64] slower |
| hello | run_clean_dev | 1 | 20 | 0.4871 | 0.4783 | 0.4750 | 0.4822 | 0.4442 | 0.5530 | 1.01× [0.91, 1.07] inconclusive | GCC 0.94× [0.86, 1.00] inconclusive |
| hello | clean_dev | 1 | 20 | 119.2515 | 104.7821 | 45.8785 | 38.5236 | 27.8268 | 40.8037 | 2.28× [2.22, 2.34] faster | GCC 0.61× [0.59, 0.62] slower |
| hello | run_clean_release | 1 | 20 | 0.4919 | 0.4791 | 0.4897 | 0.4853 | 0.4436 | 0.5538 | 0.98× [0.93, 1.08] inconclusive | GCC 0.91× [0.86, 1.03] inconclusive |
| hello | clean_release | 1 | 20 | 112.7810 | 97.6516 | 46.7302 | 39.8541 | 29.0875 | 44.5543 | 2.09× [2.02, 2.16] faster | GCC 0.62× [0.60, 0.64] slower |
| generics | check | 256 | 4 | 94.9424 | 60.2567 | 14.3733 | 17.2439 | 12.2572 | 29.1700 | 4.19× exploratory | GCC 0.85× exploratory |
| generics | run_clean_release | 256 | 4 | 0.4753 | 0.5035 | 0.4767 | 0.4789 | 0.4813 | 0.5721 | 1.06× exploratory | Clang 1.00× exploratory |
| generics | clean_release | 256 | 4 | 235.0882 | 203.3552 | 145.1175 | 71.8086 | 76.2065 | 82.6381 | 1.40× exploratory | Clang 0.49× exploratory |
| scale | check | 10 | 3 | 61.5204 | 46.5232 | 4.1883 | 12.9815 | 7.5101 | 15.2014 | 11.11× exploratory | GCC 1.79× exploratory |
| scale | check | 100 | 3 | 63.2845 | 47.1532 | 4.5707 | 13.3445 | 7.7330 | 17.6321 | 10.32× exploratory | GCC 1.69× exploratory |
| scale | check | 1000 | 3 | 114.0975 | 56.0018 | 8.5699 | 15.8527 | 10.8223 | 40.0538 | 6.53× exploratory | GCC 1.26× exploratory |
| scale | check | 10000 | 3 | 582.1016 | 145.5782 | 53.6590 | 41.6060 | 45.0096 | 266.5010 | 2.71× exploratory | Clang 0.78× exploratory |
| scale | check | 50000 | 3 | 2650.3082 | 567.4454 | 262.4340 | 153.3439 | 205.8458 | 1331.9848 | 2.16× exploratory | Clang 0.58× exploratory |
| scale | check | 100000 | 3 | 5264.1646 | 1095.3347 | 505.6142 | 293.8220 | 416.8285 | 2609.4089 | 2.17× exploratory | Clang 0.58× exploratory |
| flow | run_clean_release | 1 | 3 | 0.4692 | 0.4903 | 0.4854 | 0.4604 | 0.4341 | 0.5757 | 1.01× exploratory | GCC 0.89× exploratory |
| flow | clean_release | 1 | 3 | 117.8831 | 104.8444 | 51.4336 | 46.0590 | 37.7280 | 54.1674 | 2.04× exploratory | GCC 0.73× exploratory |
| calc | run_clean_release | 256 | 3 | 0.9825 | 0.9567 | 0.9915 | 0.9063 | 0.8970 | 0.9801 | 0.96× exploratory | GCC 0.90× exploratory |
| calc | clean_release | 256 | 3 | 231.7691 | 218.3959 | 181.2619 | 60.4553 | 84.5447 | 164.0306 | 1.20× exploratory | Clang 0.33× exploratory |
| search | run_clean_release | 4096 | 3 | 1.3493 | 1.0014 | 1.0245 | 0.7366 | 0.7524 | 0.6707 | 0.98× exploratory | rustc 0.65× exploratory |
| search | clean_release | 4096 | 3 | 238.1724 | 226.7338 | 184.2882 | 75.4405 | 74.5491 | 295.4873 | 1.23× exploratory | GCC 0.40× exploratory |
| wordfreq | run_clean_release | 2048 | 3 | 1.6632 | 1.7457 | 1.7425 | 1.3386 | 1.2825 | 0.9997 | 1.00× exploratory | rustc 0.57× exploratory |
| wordfreq | clean_release | 2048 | 3 | 353.8665 | 343.4606 | 307.0954 | 80.8515 | 80.2356 | 345.2570 | 1.12× exploratory | GCC 0.26× exploratory |
| parstats | run_clean_release | 4096 | 3 | 2.0455 | 1.8086 | 1.7139 | 0.9886 | 0.9216 | 1.0000 | 1.06× exploratory | GCC 0.54× exploratory |
| parstats | clean_release | 4096 | 3 | 493.9612 | 474.0706 | 432.6601 | 77.5982 | 83.5384 | 645.5637 | 1.10× exploratory | Clang 0.18× exploratory |
| jsonfmt | run_clean_release | 256 | 3 | 0.9752 | 0.9360 | 0.9043 | 0.6540 | 0.6002 | — | 1.04× exploratory | GCC 0.66× exploratory |
| jsonfmt | clean_release | 256 | 3 | 462.2412 | 423.6326 | 391.1016 | 69.0086 | 59.9227 | — | 1.08× exploratory | GCC 0.15× exploratory |
| scale | check | 500000 | 1 | — | 5370.3510 | 2589.9653 | 1423.8356 | 2460.1821 | 13442.7264 | 2.07× exploratory | Clang 0.55× exploratory |
| scale | check | 1000000 | 1 | — | 10665.0140 | 5134.1267 | 2843.8007 | 5362.2102 | 27440.8772 | 2.08× exploratory | Clang 0.55× exploratory |

## Project

| Workload | Metric | N | Trials | 0.8 | dev.1 | dev.2 | Make | Cargo | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|---|---|
| hello | run_project_dev | 1 | 20 | 0.4880 | 0.4890 | 0.4724 | 0.4704 | 0.5579 | 1.04× [0.94, 1.09] inconclusive | Make 1.00× [0.90, 1.10] inconclusive |
| hello | project_dev | 1 | 20 | 119.2951 | 104.8149 | 45.5404 | 30.1551 | 83.8029 | 2.30× [2.22, 2.36] faster | Make 0.66× [0.64, 0.70] slower |
| hello | unchanged | 1 | 20 | 11.6294 | 11.4842 | 2.7904 | 1.4121 | 10.3790 | 4.12× [3.81, 4.34] faster | Make 0.51× [0.46, 0.55] slower |
| hello | comment | 1 | 20 | 71.1451 | 56.5408 | 2.6946 | 30.0543 | 48.4794 | 20.98× [18.99, 21.95] faster | Make 11.15× [9.98, 11.72] faster |
| hello | run_project_release | 1 | 20 | 0.4825 | 0.4773 | 0.4806 | 0.4532 | 0.5637 | 0.99× [0.88, 1.11] inconclusive | Make 0.94× [0.85, 1.04] inconclusive |
| hello | project_release | 1 | 20 | 112.3279 | 97.7302 | 46.7071 | 31.0199 | 82.1749 | 2.09× [2.02, 2.14] faster | Make 0.66× [0.64, 0.68] slower |
| hello | relink | 1 | 20 | — | — | — | 16.9433 | — | — | — |
| arithmetic | run_project_dev | 1 | 20 | 0.5108 | 0.5066 | 0.4883 | 0.4691 | 0.5573 | 1.04× [0.56, 1.36] inconclusive | Make 0.96× [0.54, 1.22] inconclusive |
| arithmetic | project_dev | 1 | 20 | 126.9671 | 109.6784 | 48.0638 | 32.5229 | 90.2149 | 2.28× [1.52, 2.71] faster | Make 0.68× [0.45, 0.73] slower |
| arithmetic | unchanged | 1 | 20 | 11.8369 | 11.8655 | 2.7803 | 1.3690 | 11.0084 | 4.27× [2.87, 4.58] faster | Make 0.49× [0.32, 0.57] slower |
| arithmetic | comment | 1 | 20 | 75.1313 | 58.4687 | 2.8140 | 31.9811 | 50.4980 | 20.78× [17.73, 23.09] faster | Make 11.37× [9.61, 12.90] faster |
| arithmetic | private | 1 | 20 | 126.9300 | 110.2342 | 48.0101 | 32.2358 | 53.9765 | 2.30× [1.78, 2.49] faster | Make 0.67× [0.52, 0.70] slower |
| arithmetic | signature | 1 | 20 | 125.4032 | 110.1640 | 48.3690 | 31.8412 | 56.0173 | 2.28× [1.72, 2.60] faster | Make 0.66× [0.50, 0.71] slower |
| modules | run_project_dev | 8 | 4 | 0.4904 | 0.5273 | 0.4583 | 0.4922 | 0.5728 | 1.15× exploratory | Make 1.07× exploratory |
| modules | project_dev | 8 | 4 | 124.6466 | 110.1863 | 48.1970 | 124.1082 | 94.9535 | 2.29× exploratory | Cargo 1.97× exploratory |
| modules | dependency | 8 | 4 | 136.4316 | 110.0156 | 48.4610 | 30.2584 | 53.3957 | 2.27× exploratory | Make 0.62× exploratory |
| modules | relink | 8 | 4 | — | — | — | 18.7643 | — | — | — |
| packages | run_project_dev | 8 | 4 | 0.5075 | 0.4952 | 0.4801 | 0.4922 | 0.5895 | 1.03× exploratory | Make 1.03× exploratory |
| packages | project_dev | 8 | 4 | 124.7705 | 110.4478 | 48.0245 | 185.2480 | 211.5411 | 2.30× exploratory | Make 3.86× exploratory |
| packages | dependency | 8 | 4 | 126.1151 | 112.4529 | 48.2192 | 36.8552 | 66.6269 | 2.33× exploratory | Make 0.76× exploratory |
| packages | relink | 8 | 4 | — | — | — | 18.5508 | — | — | — |
| generics | generic | 256 | 4 | 265.4068 | 229.0664 | 176.6654 | 105.7167 | 70.5404 | 1.30× exploratory | Cargo 0.40× exploratory |
| flow | run_project_release | 1 | 2 | 0.5116 | 0.4702 | 0.4529 | 0.5204 | 0.5391 | 1.04× exploratory | Make 1.15× exploratory |
| flow | project_release | 1 | 2 | 124.0652 | 109.8014 | 54.9297 | 42.7741 | 97.5942 | 2.00× exploratory | Make 0.78× exploratory |
| calc | run_project_release | 256 | 2 | 1.0553 | 0.9340 | 1.3458 | 0.9537 | 0.9950 | 0.69× exploratory | Make 0.71× exploratory |
| calc | project_release | 256 | 2 | 237.2125 | 221.1628 | 182.8338 | 90.9208 | 206.0923 | 1.21× exploratory | Make 0.50× exploratory |
| search | run_project_release | 4096 | 2 | 1.6252 | 1.0733 | 1.0431 | 0.8474 | 1.0544 | 1.03× exploratory | Make 0.81× exploratory |
| search | project_release | 4096 | 2 | 247.8015 | 226.7226 | 189.4195 | 76.5525 | 349.3928 | 1.20× exploratory | Make 0.40× exploratory |
| wordfreq | run_project_release | 2048 | 2 | 1.8690 | 1.7854 | 1.7226 | 1.4167 | 1.1106 | 1.04× exploratory | Cargo 0.64× exploratory |
| wordfreq | project_release | 2048 | 2 | 361.7366 | 347.0615 | 309.4323 | 81.5247 | 390.2856 | 1.12× exploratory | Make 0.26× exploratory |
| parstats | run_project_release | 4096 | 2 | 1.8111 | 1.8153 | 1.7239 | 0.9731 | 0.8619 | 1.05× exploratory | Cargo 0.50× exploratory |
| parstats | project_release | 4096 | 2 | 490.0299 | 467.3792 | 422.7707 | 86.0651 | 668.8374 | 1.11× exploratory | Make 0.20× exploratory |
| jsonfmt | run_project_release | 256 | 2 | 0.9322 | 0.8477 | 0.9937 | 1.0368 | 0.8460 | 0.85× exploratory | Cargo 0.85× exploratory |
| jsonfmt | project_release | 256 | 2 | 449.8863 | 439.6284 | 385.7943 | 62.8372 | 5230.8624 | 1.14× exploratory | Make 0.16× exploratory |
| packages | run_project_dev | 64 | 2 | 0.5211 | 0.4882 | 0.4992 | 0.4736 | 0.5654 | 0.98× exploratory | Make 0.95× exploratory |
| packages | project_dev | 64 | 2 | 138.1614 | 124.1545 | 59.3780 | 1229.9691 | 1072.2045 | 2.09× exploratory | Cargo 18.06× exploratory |
| packages | unchanged | 64 | 2 | 13.3734 | 13.0033 | 4.6712 | 2.8566 | 17.3633 | 2.78× exploratory | Make 0.61× exploratory |
| packages | dependency | 64 | 2 | 138.6696 | 123.4635 | 59.7925 | 44.8576 | 78.1942 | 2.06× exploratory | Make 0.75× exploratory |

## Workers

| Workload | Metric | N | Trials | 1 | 2 | 4 | 8 | auto | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|---|---|---|
| scale | check | 32768 | 20 | 176.0925 | 138.1874 | 121.0536 | 114.5433 | 120.8336 | — | — |

## Overhead

| Workload | Metric | N | Trials | control | instrumented | vs dev.1 | vs fastest external |
|---|---|---|---|---|---|---|---|
| profile | small | 1 | 20 | 3.7236 | 3.7925 | — | — |
| profile | wide | 1 | 20 | 12.4283 | 12.7174 | — | — |
| profile | fresh | 1 | 20 | 45.1895 | 44.7726 | — | — |
| profile | unchanged | 1 | 20 | 2.5195 | 2.5690 | — | — |
| profile | comment | 1 | 20 | 2.4607 | 2.5645 | — | — |
| profile | edit | 1 | 20 | 44.9664 | 45.2752 | — | — |

## Trace and resource observations

The dashboard includes inclusive phase medians, per-session reuse counters, system calls, hardware events and sampled process-tree RSS. Trace and counter runs are separate from the primary timing experiments. A missing event is unavailable. Nested spans and simultaneous resident pages can double-count work or shared memory.
