"""Linux native application-library workloads and end-to-end compiler costs."""
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import tempfile
import time

here = Path(__file__).resolve().parent
root = here.parents[1]
out = root / "target/library-bench"
out.mkdir(exist_ok=True, parents=True)
tep = root / "target/release/tep"
subprocess.run(["cargo", "build", "--release", "--locked"], check=True, cwd=root)


def measure(args):
    start = time.perf_counter_ns()
    with subprocess.Popen(args, stdout=subprocess.DEVNULL) as child:
        _, code, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(code)
        if child.returncode:
            raise RuntimeError(args)
    return time.perf_counter_ns() - start, usage.ru_maxrss


def summarize(rows, fields):
    result = {"raw": rows}
    for column, name in enumerate(fields):
        values = [r[column] for r in rows]
        center = statistics.median(values)
        result[name] = {"median": center, "mad": statistics.median(abs(x - center) for x in values)}
    return result


sizes = [4096, 4096, 4096, 16384, 512, 4096, 512, 512, 8192, 8192]
names = ["hash_map", "hash_set", "tree_map", "grow", "sort", "text", "parse", "format", "read", "buffered"]
line = b"0123456789abcdef\n"
with tempfile.TemporaryDirectory(dir=out) as tmp:
    os.chdir(tmp)
    build = [tep, "build", here / "work.tep", "--lib", "--release", "--emit", "obj", "-o"]
    subprocess.run([*build, "work.o"], check=True)
    subprocess.run(["clang", "-O3", "-Wall", "-Wextra", "-Werror", here / "harness.c",
                    root / "runtime/host.c", "work.o", "-lm", "-Wl,--wrap=malloc,--wrap=realloc",
                    "-o", "bench"], check=True)
    data = line * sizes[8]
    Path("input").write_bytes(data)
    expected = [sum(range(sizes[0])), sizes[1], sum(range(sizes[2])),
                sum((i+1)*(sizes[3]-i) for i in range(sizes[3])),
                sum(i*i for i in range(1, sizes[4]+1)), 2*sizes[5], 4*sizes[6],
                len('[1,true,null,"λ"]'.encode())*sizes[7], sum(data), 16*sizes[9]]
    rows = {k: [] for k in names}
    order = list(range(len(names)))
    rng = random.Random(42)
    for _ in range(20):
        rng.shuffle(order)
        for i in order:
            sample = subprocess.check_output(["./bench", str(i), str(sizes[i]), str(expected[i])])
            rows[names[i]].append(list(map(int, sample.split())))
            if i == 9 and Path("output").read_bytes() != data.replace(b"\n", b""):
                raise RuntimeError("buffered copy differs")
    report = {"host": platform.platform(), "compiler": subprocess.check_output(
        [tep, "version", "--verbose"], text=True), "harness_bytes": Path("bench").stat().st_size,
        "object_bytes": Path("work.o").stat().st_size, "workloads": {}, "cli": {}}
    for name, n in zip(names, sizes):
        result = summarize(rows[name], ["ns", "allocations"])
        report["workloads"][name] = dict(result, n=n)
        print(name, result["ns"], result["allocations"])
    jobs = {"startup": [], "fresh_output": [], "cached_output": []}
    for i in range(12):
        jobs["startup"].append(measure([tep, "version"]))
        command = [*build, f"sample{i}.o"]
        jobs["fresh_output"].append(measure(command))
        jobs["cached_output"].append(measure(command))
    for name, rows in jobs.items():
        result = summarize(rows, ["ns", "peak_kib"])
        report["cli"][name] = result
        print(name, result["ns"], result["peak_kib"])
    (out / "results.json").write_text(json.dumps(report, indent=2) + "\n")
