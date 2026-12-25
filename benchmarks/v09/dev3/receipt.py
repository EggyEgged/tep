"""Separate already-warm project receipt checks from the first post-build invocation."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import subprocess as sp
from tempfile import TemporaryDirectory

from latency import ROOT, SUITE, ORDER, digest, observe, ordered, project_files, sources, stats, write_sources
from competition_census import observe as census


def check(options, tmp):
    os.sched_setaffinity(0, {options.cpu})
    os.environ.update(LC_ALL="C")
    for var in ("TEP_CLANG", "TEP_THREADS", "TEP_PROFILE"):
        os.environ.pop(var, None)
    drivers = {"dev2": options.baseline.resolve(), "dev3": options.candidate.resolve()}
    before = {name: digest(driver) for name, driver in drivers.items()}
    for stem in ("launch", "census"):
        sp.run(["cc", "-std=c17", "-O2", SUITE / f"dev2/competition_{stem}.c",
                "-o", tmp / stem], check=True)
    rows = {}
    for key, driver in drivers.items():
        path = tmp / key
        path.mkdir()
        os.environ.update(TEP_HOME=str(path / "home"), XDG_CACHE_HOME=str(path / "cache"))
        files, answer = sources("hello", "tep", 1)
        write_sources(path, files)
        write_sources(path, project_files("hello", "tep", 1, files, False))
        command = [driver, "build", "--offline", "-o", "trial"]
        sp.run(command, cwd=path, check=True)
        if sp.check_output(["./trial"], cwd=path) != answer:
            raise ValueError("bad executable")
        msg = sp.check_output([*command, "-v"], stderr=sp.STDOUT, cwd=path)
        if b"Fresh " not in msg:
            raise ValueError(f"receipt unavailable for {key}: {msg!r}")
        rows[key] = dict(ns=[], hardware=[], syscalls=[])
    rng = random.Random(ORDER)
    for i, key in ordered(drivers, options.trials + 2, rng):
        path = tmp / key
        os.environ.update(TEP_HOME=str(path / "home"), XDG_CACHE_HOME=str(path / "cache"))
        command = [drivers[key], "build", "--offline", "-o", "trial"]
        data = observe(tmp / "launch", command, path)
        if i >= 2:
            rows[key]["ns"].append(data["ns"])
    # Hardware events and syscall counts come from additional untimed commands.
    for i, key in ordered(drivers, 5, rng):
        path = tmp / key
        command = [drivers[key], "build", "--offline", "-o", "trial"]
        for mode in ("hardware", "syscalls"):
            rows[key][mode].append(census(tmp / "census", options.cpu, mode, command, path))
    for key, row in rows.items():
        if before[key] != digest(drivers[key]):
            raise ValueError("driver changed during timing")
        row["stats"] = stats(row["ns"])
        print(key, row["stats"]["median"], row["stats"]["ci99"])
    return dict(rows=rows, sha256=before, cpu=options.cpu, warmup=2, order_seed=ORDER)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--cpu", type=int, default=4)
    cli.add_argument("--baseline", type=Path, default=ROOT / "target/dev3/dev2/tep")
    cli.add_argument("--candidate", type=Path, default=ROOT / "target/release/tep")
    cli.add_argument("--trials", type=int, default=60)
    cli.add_argument("--out", type=Path, required=True)
    args = cli.parse_args()
    if args.out.exists() or args.trials < 1:
        cli.error("choose a fresh output path and a positive number of trials")
    with (ROOT / "target/v09/.timing").open("a") as lock, TemporaryDirectory() as lab:
        fcntl.flock(lock, fcntl.LOCK_EX)
        results = check(args, Path(lab))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_bytes(gzip.compress(json.dumps(results).encode(), mtime=0))
