#!/usr/bin/env bash
# Whole-process ordinary Tep path. The --prepared option reuses both executables.
set -euo pipefail
s=benchmarks/v09/dev6/sync
d=target/dev6/sync
mkdir -p "$d"
exec 9>target/dev6/measure.lock
flock 9
if [[ "${1-}" != --prepared ]]; then
    target/dev6/base/target/release/tep build --release "$s/ordinary.tep" -o "$d/dev5-ordinary"
    target/release/tep build --release "$s/ordinary.tep" -o "$d/dev6-ordinary"
fi
bench="${BENCH_COMPARE:-$HOME/.codex/skills/optimize/scripts/bench_compare.py}"
for args in "8192 16 0" "65536 4 1" "8192 32 2" "65536 4 3"; do
    out="$d/ordinary-${args##* }.json"
    test ! -e "$out"
    taskset -c "${SYNC_CPU:-0,2,4,6}" python3 "$bench" \
        --baseline "$d/dev5-ordinary $args" --candidate "$d/dev6-ordinary $args" \
        --warmup 2 --runs 15 --check-output --timeout 30 --json > "$out"
done
