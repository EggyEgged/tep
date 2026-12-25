"""Isolated dev.1 vs ownership-only changes. See ownership.md for build commands."""
from argparse import ArgumentParser
from contextlib import contextmanager
import csv
import fcntl
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
SUITE = ROOT / "benchmarks/v09"
sys.path[:0] = [str(SUITE / "harness"), str(SUITE / "datasets")]
from generate import wide
from measure import launch, stats

SEED = 926115
MOVE = """struct Val:
    n: i32
struct Pair:
    left: Val
    right: Val
"""


def fixtures():
    for n in [256, 512, 1024]:
        yield f"records{n}", wide(n)
    loan = "    let a = 1\n    let r = &a\n    var total"
    yield "records1024_loan", wide(1024).replace("    var total", loan) + "    print(*r)\n"
    yield "live64", ("fn main():\n"
                     + "".join(f"    var x{i} = {i}\n    let a{i} = &mut x{i}\n" for i in range(64))
                     + "".join(f"    *a{i} += 1\n" for i in range(64)))
    yield "reborrow128", "fn main():\n" + "".join(
        f"    var x{i} = {i}\n    let a{i} = &mut x{i}\n    let b{i} = &mut *a{i}\n"
        f"    *b{i} += 1\n    print(*a{i})\n" for i in range(128))
    yield "partial64", MOVE + "fn main():\n" + "".join(
        f"    var x{i} = Pair(left=Val(n=1), right=Val(n=2))\n"
        f"    drop(x{i}.left)\n    x{i}.left = Val(n=3)\n    print(x{i}.right.n)\n" for i in range(64))
    yield "cfg128", ("fn main():\n    var x = 3\n"
                     + "    if x > 1:\n        x += 1\n    else:\n        x -= 1\n" * 128)
    yield "scopes16", ("fn main():\n    var x = 3\n"
                       + "".join("    " * i + "if x > 1:\n" for i in range(1, 17))
                       + "    " * 17 + "x += 1\n    print(x)\n")
    yield "loop", """fn main():
    var x = 1
    var n = 0
    while n < 10:
        n += 1
        let a = &mut x
        while *a < 20:
            *a += 1
            if *a % 3 == 0:
                continue
            if *a > n:
                break
        print(*a)
"""
    for case in ["borrowed_generics", "nested_regions", "async_basic"]:
        yield case, (ROOT / f"examples/{case}.tep").read_text()
    yield "cleanup512", """struct Log:
    id: i32
impl Drop for Log:
    fn drop(&mut self):
        print(self.id)
fn main():
""" + "".join(f"    let item{i} = Log(id={i})\n" for i in range(512))
    yield "reject_loop", """fn main():
    var n = 1
    let view = &n
    while n < 3:
        print(*view)
        n += 1
"""


def fuzz_cases(count):
    rng = random.Random(SEED)
    for _ in range(count):
        n = rng.choice((1, 2, 9, 31, 64))
        moved = rng.randrange(n)
        read = rng.choice((moved, rng.randrange(n)))
        field = rng.choice(("left", "right"))
        repair = rng.choice((True, False))
        if rng.choice((True, False)):
            src = MOVE + "fn run(flag: bool):\n" + "".join(
                f"    var x{i} = Pair(left=Val(n={i}), right=Val(n={i+1}))\n" for i in range(n))
            part = rng.choice(("", "." + field))
            src += f"    if flag:\n        drop(x{moved}{part})\n"
            if repair:
                src += f"        x{moved}.{field} = Val(n=7)\n"
            src += f"    print(x{read}.{field}.n)\nfn main():\n    run(true)\n"
            expected = "E0401" if read == moved and not repair else None
        else:
            src = "fn main():\n" + "".join(f"    var x{i} = {i}\n" for i in range(n))
            src += f"    let a = &mut x{moved}\n    let b = &mut *a\n"
            use, mutate = "    *b += 1\n", f"    x{read} += 1\n"
            src += use + mutate if repair else mutate + use
            expected = "E0410" if read == moved and not repair else None
        yield src, expected


@contextmanager
def exclusive(lock):
    with lock.open("a") as file:
        fcntl.flock(file, fcntl.LOCK_EX)
        yield


def oracle(args, compilers, path, expected):
    with exclusive(args.lock):
        old, new = [subprocess.check_output([exe, "0", path], timeout=120)
                    for exe in compilers.values()]
    if old != new or (expected and f'code: "{expected}"'.encode() not in old
                      or not expected and not old.startswith(b"{")):
        raise ValueError((path.read_text()[:800], expected, old[:500], new[:500]))
    return sha256(old).hexdigest()


def run(args, work):
    compilers = {"before": args.before.resolve(), "after": args.after.resolve()}
    rng = random.Random(SEED)
    result = dict(seed=SEED, trials=args.trials, cpu=sorted(os.sched_getaffinity(0)),
                  binaries={k: sha256(p.read_bytes()).hexdigest() for k, p in compilers.items()},
                  checks=[], observations=[])
    cases = []
    for name, source in fixtures():
        path = work / (name + ".tep")
        path.write_text(source)
        expected = "E0410" if name == "reject_loop" else None
        digest = oracle(args, compilers, path, expected)
        result["checks"].append(dict(case=name, digest=digest, error=expected))
        cases.append((name, path))
    fuzz = work / "fuzz.tep"
    for i, (src, expected) in enumerate(fuzz_cases(args.fuzz)):
        fuzz.write_text(src)
        digest = oracle(args, compilers, fuzz, expected)
        result["checks"].append(dict(case=f"fuzz{i}", digest=digest, error=expected))
    print(len(result["checks"]), "equal MIR, warning or rejection records", flush=True)
    for trial in range(args.trials):
        rng.shuffle(cases)
        for name, path in cases:
            order = list(compilers)
            rng.shuffle(order)
            mode = {"cleanup512": ["--cleanup"], "reject_loop": ["--reject"]}.get(name, [])
            with exclusive(args.lock):
                for k in order:
                    wall, rss, out = launch(args.launcher, [compilers[k], *mode, "1", path],
                                            ROOT, expected=None)
                    header, ns = out.decode().splitlines()
                    _, locals_, blocks, stmts, width = header.rsplit(" ", 4)
                    result["observations"].append(
                        dict(case=name, trial=trial, version=k, ns=int(ns), peak_kib=rss,
                             process_ns=wall, locals=int(locals_), blocks=int(blocks),
                             statements=int(stmts), instruction_bytes=int(width)))
        print("trial", trial + 1, flush=True)
    return result


def export(args, result):
    args.out.mkdir(exist_ok=True, parents=True)
    trials = result["observations"]
    with gzip.open(args.out / "ownership.json.gz", "xt") as file:
        json.dump(result, file)
    with (args.out / "ownership.csv").open("x") as file:
        csvfile = csv.writer(file, lineterminator="\n")
        csvfile.writerow(["case", "trials", "before_ns", "after_ns", "ratio", "ratio_low",
                          "ratio_high", "before_peak_kib", "after_peak_kib"])
        for name, _ in fixtures():
            times, peaks = [], []
            for k in ("before", "after"):
                rows = [x for x in trials if x["case"] == name and x["version"] == k]
                times.append(stats([x["ns"] for x in rows]))
                peaks.append(statistics.median(x["peak_kib"] for x in rows))
            a, b = times
            interval = ["", ""]
            if a["ci99"] and b["ci99"]:
                interval = [a["ci99"][0] / b["ci99"][1], a["ci99"][1] / b["ci99"][0]]
            csvfile.writerow([name, args.trials, a["median"], b["median"],
                              a["median"] / b["median"], *interval, *peaks])


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--launcher", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--trials", type=int, default=20)
    parser.add_argument("--fuzz", type=int, default=64)
    parser.add_argument("--lock", type=Path, default=ROOT / "target/dev2/hardware.lock")
    options = parser.parse_args()
    if options.trials < 1 or options.fuzz < 0:
        parser.error("Expected at least one trial and a nonnegative fuzz count")
    options.lock.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as temp:
        export(options, run(options, Path(temp)))
