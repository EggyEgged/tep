#!/usr/bin/env bash
# Prepared drivers and phase probes are described in README.md.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=${1:?choose a fresh directory, e.g. target/dev2/run-01}
cpu=${CPU:-4}
read -ra physical <<<"${PHYSICAL_CPUS:-4 0 2 6 8 9 10 11}"
lab=benchmarks/v09/dev2
mkdir -p target/dev2
mkdir "$out"
exec 9>target/dev2/hardware.lock
flock 9
function competition_block() {
    local label=$1
    shift
    python3 "$lab/competition.py" --out "$out/$label.json" --cpu "$cpu" "$@"
}
python3 -m unittest discover -s "$lab" -p '*_tests.py'
python3 "$lab/competition_oracle.py" --out "$out/oracle.json"
python3 "$lab/compiler.py" history --out "$out/history.json" --trials 20 --cpus "$cpu"
competition_block hello --metrics all --trials 20
competition_block arithmetic --cases arithmetic --metrics project_dev unchanged comment private signature --trials 20
competition_block graphs --cases modules packages --modules 8 --metrics project_dev dependency relink --warmup 1 --trials 4
competition_block larger --cases packages --modules 64 --metrics project_dev unchanged dependency --warmup 1 --trials 2
competition_block types --cases generics --instances 256 --metrics check clean_release generic --warmup 1 --trials 4
competition_block scale --cases scale --lines 10 100 1000 10000 50000 100000 --metrics check --warmup 1 --trials 3
competition_block appsbench --cases flow calc search wordfreq parstats jsonfmt --metrics clean_release --warmup 1 --trials 3
competition_block apppkg --cases flow calc search wordfreq parstats jsonfmt --metrics project_release --warmup 1 --trials 2
python3 "$lab/compiler.py" scaling --out "$out/scaling.json" --cpus "${physical[@]}" --trials 20
python3 "$lab/compiler.py" profile --out "$out/profile.json" --cpus "$cpu" --trials 20
python3 "$lab/session_trace.py" --out "$out/session-trace.json.gz"
PYTHONPATH="$lab" python3 - "$out" "${physical[@]}" <<'PYTRACE'
import json
import os
from pathlib import Path
import subprocess
import sys
from competition_sources import scale
out = Path(sys.argv[1])
os.sched_setaffinity(0, list(map(int, sys.argv[2:])))
path = out / "schedule.tep"
path.write_text(scale("tep", 32768)[0])
samples = {}
for workers in ("1", "8"):
    trace = out / f"schedule{workers}.json"
    env = dict(os.environ, TEP_THREADS=workers, TEP_PROFILE=str(trace))
    subprocess.run(["target/dev2/instrumented", "check", path], env=env, check=True)
    samples[workers] = json.loads(trace.read_text())
(out / "worker-trace.json").write_text(json.dumps(samples))
PYTRACE
python3 "$lab/sessions.py" --out "$out/sessions.json" --cpu "$cpu" --trials 4
python3 "$lab/competition_census.py" --out "$out/census.json" --cpu "$cpu" --trials 3
# The largest inputs can take several GiB. Keep an explicit opt-in.
if [[ ${LARGE:-0} == 1 ]]; then
    competition_block big --cases scale --lines 500000 1000000 --metrics check --warmup 1 --trials 1 \
        --compilers tep1 tep gcc clang rustc
else
    printf '[]\n' > "$out/big.json"
fi
