"""Rebuild and measure complete native kernels, including buffer setup and cleanup."""
import hashlib
import json
import os
import platform
import random
import statistics
import subprocess
from pathlib import Path

os.chdir(Path(__file__).resolve().parent)
out = Path("../../target/abstractions")
out.mkdir(exist_ok=True, parents=True)
tep = "../../target/release/tep"
commands = [
    "cargo build --release --locked",
    f"{tep} build kernels.tep --lib --emit obj --release -o {out}/kernels.o",
    f"{tep} build kernels.tep --lib --emit asm --release -o {out}/kernels.s",
    f"rustc --edition=2024 -O --crate-type=lib --emit=obj -Cpanic=abort control.rs -o {out}/control.o",
    f"clang -O3 -Wall -Wextra -Werror harness.c ../../runtime/host.c {out}/kernels.o {out}/control.o "
    f"-Wl,--wrap=malloc,--wrap=realloc,--gc-sections -lm -o {out}/run",
]
for command in commands:
    subprocess.run(command.split(), check=True)
kernels = "direct generic dynamic indirect table empty capture option result box hand grow chain rust c".split()
n = 200000
x = 1
total = 0
for _ in range(n):
    x = (x * 1664525 + 1013904223) % (2**64)
    if x % 2 == 0:
        total += x % 1000
rng = random.Random(24)
samples = {name: [] for name in kernels}
for _ in range(20):
    rng.shuffle(kernels)
    for key in kernels:
        data = subprocess.check_output([out / "run", key, str(n)], text=True)
        ns, result, alloc = map(int, data.split())
        assert result == (total if key in ("hand", "grow", "chain") else x), (key, result)
        samples[key].append(dict(ns=ns, result=result, calls=alloc))

summary = {}
for key, rows in samples.items():
    vals = sorted(row["ns"] / n for row in rows)
    median = statistics.median(vals)
    mad = statistics.median(abs(v - median) for v in vals)
    calls = sorted({row["calls"] for row in rows})
    print(key, round(median, 3), round(mad, 3), calls)
    summary[key] = dict(ns_per_item=median, mad=mad, median_interval=[vals[5],vals[-6]], calls=calls)
tools = {cmd: subprocess.check_output(cmd.split(), text=True).strip()
         for cmd in ["clang --version", "rustc -vV", "ld --version", f"{tep} version --verbose", "ldd --version"]}
files = ["kernels.tep", "control.rs", "harness.c", "run.py", tep, out / "kernels.s"]
hashes = {str(f):hashlib.sha256(Path(f).read_bytes()).hexdigest() for f in files}
cpu = next(s for s in Path("/proc/cpuinfo").read_text().splitlines() if s.startswith("model name"))
Path("linux-x86_64.json").write_text(json.dumps(dict(items=n, commands=commands, tools=tools,
    cpu=cpu, platform=platform.platform(), sha256=hashes, summary=summary, samples=samples), indent=2)+"\n")
