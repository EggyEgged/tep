#!/usr/bin/env python3
"""Linux/glibc only. Serialize via flock target/dev2/hardware.lock. See alloc.md."""
from argparse import ArgumentParser
import csv
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import random
from statistics import median
import subprocess as sp
import sys
from tempfile import TemporaryDirectory

from competition_sources import ROOT, SUITE, scale

sys.path[:0] = [str(SUITE / "datasets"), str(SUITE / "harness")]
from generate import wide
from measure import ordered, stats

DRIVERS = {"tep08": ROOT / "target/v09/baseline/release/tep",
           "tep1": ROOT / "target/dev2/tep1", "tep": ROOT / "target/release/tep"}
LIBRARIES = {"tep08": ROOT / "target/v09/probes/tep08/target/release",
             "tep1": ROOT / "target/v09/probes/tep/target/release", "tep": ROOT / "target/release"}
SEED = 90317
HERE = Path(__file__).resolve().parent


def frontend(folder):
    # Support both old Cargo deps/ and per-unit build/*/*/out/ layouts.
    search = [folder / "deps", *sorted(folder.glob("build/*/*/out"))]
    search = [d for d in search if d.is_dir()]
    library = folder / "libtep_frontend.rlib"
    if not library.is_file():
        matches = [f for d in search for f in d.glob("libtep_frontend-*.rlib")]
        if len(matches) != 1:
            raise ValueError(f"expected a single frontend in {folder}, found {matches}")
        library = matches[0]
    return library, search


def probe(folder, dest):
    library, search = frontend(folder)
    sp.run(["rustc", "--edition=2024", "-Copt-level=3", "-Clto=thin", "--extern",
            f"tep_frontend={library}", *[f"-Ldependency={d}" for d in search],
            HERE / "alloc.rs", "-o", dest], check=True)
    return sha256(library.read_bytes()).hexdigest()


def run(work, argv, census=False):
    env = dict(os.environ, TEP_HOME=str(work / "home"), XDG_CACHE_HOME=str(work / "cache"))
    if census:
        env["LD_PRELOAD"] = str(work / "alloc.so")
    output = sp.run(argv, capture_output=True, cwd=work, env=env, timeout=120)
    err = output.stderr
    if census:
        err, marker, raw = err.rpartition(b"\nTEP_ALLOC ")
        if not marker:
            raise ValueError((argv, output.returncode, err[:500]))
        counts = tuple(map(int, raw.split()))
    if output.returncode or err:
        raise ValueError((argv, output.returncode, err[:500]))
    return (output.stdout, counts) if census else output.stdout


def difference(after, before):
    return [a - b for a, b in zip(after, before, strict=True)]


def counter(work):
    flags = ["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-O2", HERE / "alloc.c"]
    sp.run([*flags, "-fPIC", "-shared", "-o", work / "alloc.so"], check=True)
    sp.run([*flags, "-DSELF_TEST", "-fno-builtin", "-o", work / "test"], check=True)
    _, empty = run(work, ["./test"], True)
    _, known = run(work, ["./test", "allocate"], True)
    if difference(known, empty) != [4, 17 + 3 * 13 + 101 + 200]:
        raise ValueError(f"counter self-test failed: {known}, {empty}")


def lex_allocations(work, binary, source):
    control = run(work, [binary, source, "0"])
    outputs = [run(work, [binary, source, str(i)], True) for i in range(3)]
    if any(out != control for out, _ in outputs):
        raise ValueError("counter or repetition changed token storage")
    empty, once, twice = [counts for _, counts in outputs]
    delta = difference(once, empty)
    if difference(twice, once) != delta:
        raise ValueError(f"inconsistent per-file allocation deltas: {outputs}")
    tokens, shallow, capacity, strings = map(int, control.split())
    requests, requested = delta
    return dict(tokens=tokens, shallow_bytes=shallow, vector_capacity=capacity,
                string_capacity_bytes=strings, lex_requests=requests, lex_requested_bytes=requested,
                requests_per_token=requests / tokens, requested_bytes_per_token=requested / tokens,
                capacity_bytes_per_token=(capacity * shallow + strings) / tokens,
                probe_raw=[empty, once, twice])


def measure(work, args):
    counter(work)
    data = dict(seed=SEED, cpu=args.cpu, warmup=2, trials=args.trials, drivers={}, rows=[],
                libc=os.confstr("CS_GNU_LIBC_VERSION"), platform=platform.platform(),
                rustc=sp.check_output(["rustc", "--version"], text=True).strip())
    probes = {name: work / f"lex-{name}" for name in DRIVERS}
    for name, binary in DRIVERS.items():
        version = run(work, [binary, "--version"]).decode().strip()
        print(f"Linking lex probe for {version}", flush=True)
        digest = probe(getattr(args, name), probes[name])
        data["drivers"][name] = dict(version=version, sha256=sha256(binary.read_bytes()).hexdigest(),
                                     frontend_sha256=digest, probe_sha256=sha256(probes[name].read_bytes()).hexdigest())
    os.sched_setaffinity(0, [args.cpu])
    rng = random.Random(SEED)
    for case, text in [("hello", (ROOT / "examples/hello.tep").read_text()),
                       ("wide1024", wide(1024)), ("scale10000", scale("tep", 10000)[0])]:
        print(f"Checking {case}", flush=True)
        source = work / f"{case}.tep"
        source.write_text(text)
        size = source.stat().st_size
        common = dict(workload=case, source_bytes=size, source_sha256=sha256(source.read_bytes()).hexdigest())
        rows = {}
        witness = None
        for name, binary in probes.items():
            tokens = run(work, [binary, source, "dump"])
            if witness is None:
                witness = tokens
            elif witness != tokens:
                raise ValueError(f"{case}: token, decoding or span mismatch for {name}")
            if run(work, [DRIVERS[name], "check", source]) != b"":
                raise ValueError(f"unexpected output checking {case}")
            rows[name] = dict(**common, compiler=name, tokens_sha256=sha256(tokens).hexdigest(),
                              **lex_allocations(work, binary, source), check_raw=[], lex_raw=[])
        for _, name in ordered(DRIVERS, 3, rng):
            output, counts = run(work, [DRIVERS[name], "check", source], True)
            if output != b"":
                raise ValueError(f"instrumentation affected check for {case}")
            rows[name]["check_raw"].append(counts)
        for i, name in ordered(DRIVERS, args.trials + 2, rng):
            elapsed, reps = map(int, run(work, [probes[name], source, "time"]).split())
            if i >= 2:
                rows[name]["lex_raw"].append([elapsed, reps])
        for row in rows.values():
            ns = stats([t / reps for t, reps in row["lex_raw"]])
            row.update(lex_ns=ns["median"], lex_low_ns=ns["ci99"][0] if ns["ci99"] else None,
                       lex_high_ns=ns["ci99"][1] if ns["ci99"] else None,
                       bytes_s=size * 1e9 / ns["median"], tokens_s=row["tokens"] * 1e9 / ns["median"],
                       check_requests=median(x for x, _ in row["check_raw"]),
                       check_requested_bytes=median(y for _, y in row["check_raw"]))
            data["rows"].append(row)
    for name, binary in DRIVERS.items():
        if sha256(binary.read_bytes()).hexdigest() != data["drivers"][name]["sha256"]:
            raise ValueError(f"driver changed during collection: {name}")
    return data


def main():
    p = ArgumentParser(description=__doc__)
    p.add_argument("--cpu", type=int, default=4)
    p.add_argument("--trials", type=int, default=20)
    p.add_argument("--out", type=Path, required=True)
    for name, folder in LIBRARIES.items():
        p.add_argument("--" + name, type=Path, default=folder, help="Cargo release artifact directory")
    args = p.parse_args()
    raw, csv_path = args.out / "alloc.json.gz", args.out / "alloc.csv"
    if raw.exists() or csv_path.exists() or args.trials < 1:
        p.error("choose a fresh output directory and a positive number of trials")
    if os.environ.get("LD_PRELOAD") or platform.system() != "Linux" or platform.libc_ver()[0] != "glibc":
        p.error("use Linux/glibc without other preloaded libraries")
    work = ROOT / "target/dev2/alloc"
    work.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(dir=work) as folder:
        data = measure(Path(folder), args)
    args.out.mkdir(exist_ok=True, parents=True)
    with gzip.open(raw, "xt") as out:
        json.dump(data, out, indent=2)
    with csv_path.open("x", newline="") as out:
        fields = [name for name in data["rows"][0] if not name.endswith("_raw")]
        writer = csv.DictWriter(out, fieldnames=fields, extrasaction="ignore", lineterminator="\n")
        writer.writeheader()
        writer.writerows(data["rows"])
    print(csv_path)


if __name__ == "__main__":
    main()
