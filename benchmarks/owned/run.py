"""Linux native non-Copy traversal. Pass a second compiler via TEP_BASELINE."""
import json
import os
import platform
import random
import statistics
import subprocess
from pathlib import Path

os.chdir(Path(__file__).resolve().parent)
out = Path("../../target/owned")
out.mkdir(exist_ok=True, parents=True)
subprocess.run(["cargo", "build", "--locked", "--release"], check=True)
tools = {"current": "../../target/release/tep"}
if old := os.getenv("TEP_BASELINE"):
    tools["previous"] = old
versions = {}
samples = {}
for name, tep in tools.items():
    versions[name] = subprocess.check_output([tep, "version"], text=True).strip()
    for kind, ext in (("obj", "o"), ("asm", "s")):
        subprocess.run([tep, "build", "owned.tep", "--lib", "--release", "--emit", kind,
                        "-o", out / f"{name}.{ext}"], check=True)
    subprocess.run(["clang", "-O3", "-Wall", "-Wextra", "-Werror", "harness.c",
                    "../../runtime/host.c", out / f"{name}.o", "-lm",
                    "-Wl,--wrap=realloc,--wrap=malloc,--gc-sections", "-o", out / name], check=True)
    for n in [8192, 16384, 32768]:
        for limit in [1, n]:
            samples[name, n, limit] = []

order = list(samples)
rng = random.Random(33)
for _ in range(20):
    rng.shuffle(order)
    for key in order:
        name, n, limit = key
        ns, calls = map(int, subprocess.check_output([out / name, str(n), str(limit)]).split())
        samples[key].append(ns)
rows = []
for (name, n, limit), values in samples.items():
    median = statistics.median(values)
    mad = statistics.median(abs(x - median) for x in values)
    print(name, n, limit, median, mad)
    rows.append(dict(name=name, size=n, consumed=limit, ns=values, median=median, mad=mad,
                     allocations=1, executable_bytes=(out / name).stat().st_size))
report = dict(compilers=versions, system=platform.platform(), measurements=rows,
              clang=subprocess.check_output(["clang", "--version"], text=True))
(out / "results.json").write_text(json.dumps(report, indent=2) + "\n")
