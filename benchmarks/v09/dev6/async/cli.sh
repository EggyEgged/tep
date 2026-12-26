#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
d=benchmarks/v09/dev6/async
p=target/dev6/async
for v in dev5 dev6; do
    clang -O3 -Wl,--gc-sections "$d/cli.c" "$p/app-$v/kernel.o" "$p/app-$v/host.o" \
        -ldl -lm -pthread -o "$p/app-$v/cli"
done
exec 9>target/dev6/measure.lock
flock 9
for args in '256002 4096 17' '128003 512 71'; do
    taskset -c 4 python3 "${BENCH_COMPARE:-$HOME/.codex/skills/optimize/scripts/bench_compare.py}" \
        --baseline "$p/app-dev5/cli $args" --candidate "$p/app-dev6/cli $args" \
        --warmup 2 --runs 9 --check-output
done
