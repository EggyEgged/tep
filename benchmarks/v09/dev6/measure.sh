#!/bin/bash
# From the repository root after controls are verified. All time and
# memory stages acquire the same advisory lock, including the replay.
set -euo pipefail
p=benchmarks/v09/dev6
id=${1:-main}
d=target/dev6/$id
test -f "$d/controls.json"
if [[ ! -f "$d/timing.json" ]]; then
    python3 "$p/matrix.py" time --id "$id" --trials 30 --batch-ms .5 >"$d/time.log" 2>&1
fi
if [[ ! -f "$d/raw.json.gz" ]]; then
    python3 "$p/matrix.py" memory --id "$id" >"$d/memory.log" 2>&1
fi
for study in layout diagnose replay; do
    case "$study" in
        layout) output=layouts ;;
        diagnose) output=diagnostics ;;
        replay) output=replay ;;
    esac
    if [[ ! -f "$d/$output.json.gz" ]]; then
        python3 "$p/$study.py" --id "$id" >"$d/$study.log" 2>&1
    fi
done
if [[ ! -f "$d/retention.json.gz" ]]; then
    python3 "$p/retention.py" --id "$id" >"$d/retention.log" 2>&1
fi
