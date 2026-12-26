#!/bin/bash
# Use a new target/dev6 subdirectory for each series.
set -euo pipefail
p=benchmarks/v09/dev6/apps
d=target/dev6
id=${1:-application-run}
[[ $id != */* && $id != . && $id != .. ]]
out=$d/$id
mkdir "$out"
test "$(target/release/tep version)" = 'tep 0.9.0-dev.6'
export CARGO_NET_OFFLINE=true
(
    flock 9
    bash "$p/build.sh" "$out/work"
    bash "$p/tasks.sh" "$out/taskapi"
) 9>"$d/measure.lock"
python3 "$p/run.py" --dir "$out/work" --out "$out/workers.json.gz"
python3 "$p/run.py" --dir "$out/work" --seed 482864 --scales 2 --out "$out/heldout.json.gz"
python3 "$p/tasks.py" --dir "$out/taskapi" --out "$out/taskapi.json.gz"
python3 "$p/tasks.py" --dir "$out/taskapi" --native-client --pairs 192 --out "$out/taskapi-native.json.gz"
python3 "$p/encode.py"
cp "$d"/encode/{tep,dev5}.json "$out"
helper=${TEP_BENCH_COMPARE:-$HOME/.codex/skills/optimize/scripts/bench_compare.py}
if [[ -r "$helper" ]]; then
    flock "$d/measure.lock" taskset -c 4 python3 "$helper" \
      --baseline "$d/encode/dev5/test 150000" --candidate "$d/encode/tep/test 150000" \
      --warmup 2 --runs 9 --check-output --json > "$out/encode.json"
fi
python3 "$p/census.py" --apps "$id"
python3 "$p/census.py" --apps "$id" --reuse --repeat
