"""Run from any directory. Raw observations go to target/count/results.json."""
from hashlib import sha256
from pathlib import Path
from statistics import median
from time import perf_counter_ns
import json
import os
import platform
import random
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
os.chdir(ROOT)
OUT = ROOT / "target/count"
OUT.mkdir(parents=True, exist_ok=True)
SAMPLES = 20
SIZES = [32, 32768, 8388608]
HARNESS = "benchmarks/count/harness.c"
COMMANDS = {
    "tep": ["target/release/tep", "build", "tests/ffi/count.tep", "--lib",
            "--emit", "obj", "--release", "-o", "{obj}"],
    "C": ["clang", "-O3", "-fPIC", "-c", "benchmarks/count/count.c", "-o", "{obj}"],
    "Rust": ["rustc", "--edition=2024", "--crate-type=lib", "--emit=obj", "-O",
             "-Cpanic=abort", "-Cincremental={cache}", "-Coverflow-checks=yes",
             "benchmarks/count/count.rs", "-o", "{obj}"],
}
LINK = ["clang", "-O3", "-Wall", "-Wextra", "-Werror", HARNESS, "{obj}",
        "-Wl,--wrap=malloc,--wrap=calloc,--wrap=realloc,--gc-sections", "-o", "{exe}"]


def invoke(args):
    start = perf_counter_ns()
    output = subprocess.check_output(args, text=True)
    return perf_counter_ns() - start, output.strip()


def summary(values):
    # Exact central interval for a median using ordered samples, n=20.
    ordered = sorted(values)
    center = median(values)
    return {"median": center, "mad": median(abs(v - center) for v in values),
            "median_interval": [ordered[5], ordered[-6]]}


def run():
    subprocess.run(["cargo", "build", "--release", "--locked"], check=True)
    rng = random.Random(37)
    languages = list(COMMANDS)
    observations = {name: [] for name in languages}
    with tempfile.TemporaryDirectory(dir=OUT) as temp:
        for sample in range(SAMPLES):
            rng.shuffle(languages)
            for name in languages:
                base = Path(temp) / f"{name}{sample}"
                base.mkdir()
                exe = base / "count"
                paths = dict(obj=base / "count.o", cache=base / "cache", exe=exe)
                compile_cmd = [s.format(**paths) for s in COMMANDS[name]]
                clean, _ = invoke(compile_cmd)
                repeated, _ = invoke(compile_cmd)
                link, _ = invoke([s.format(**paths) for s in LINK])
                startup, _ = invoke([exe])
                row = {"clean_object_ns": clean, "repeat_object_ns": repeated, "link_ns": link,
                       "launch_and_exit_ns": startup, "file_bytes": exe.stat().st_size}
                for size in SIZES:
                    _, result = invoke([exe, str(size)])
                    elapsed, total, rounds, alloc, peak = map(int, result.split())
                    row[f"scan_{size}_ns"] = elapsed
                    row[f"peak_{size}_kib"] = peak
                    row[f"alloc_{size}"] = alloc
                    row[f"sum_{size}"] = total
                    assert rounds * size == max(SIZES)
                observations[name].append(row)
    for size in SIZES:
        assert len({row[f"sum_{size}"] for rows in observations.values() for row in rows}) == 1
    stats = {name: {field: summary([r[field] for r in rows]) for field in rows[0]}
             for name, rows in observations.items()}
    files = ["tests/ffi/count.tep", HARNESS, "benchmarks/count/count.rs",
             "benchmarks/count/count.c", "benchmarks/count/run.py", "target/release/tep"]
    cpu = Path("/proc/cpuinfo").read_text().split("\n\n")[0].splitlines()
    data = {"samples": observations, "summary": stats, "commands": COMMANDS, "link": LINK,
            "platform": platform.platform(), "cpu": [s for s in cpu if s.startswith(("model name", "flags"))],
            "tools": {cmd: invoke(cmd.split())[1] for cmd in ("rustc -vV", "clang --version", "ld --version",
                      "target/release/tep version --verbose", "ldd --version")},
            "sha256": {f: sha256(Path(f).read_bytes()).hexdigest() for f in files}}
    (OUT / "results.json").write_text(json.dumps(data, indent=2) + "\n")
    for name, fields in stats.items():
        print(name, {k: v["median"] for k,v in fields.items()})


if __name__ == "__main__":
    run()
