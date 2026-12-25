#!/usr/bin/env python3
"""Linux-only, untimed census. Never feed these observer runs to competition.py."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import subprocess as sp
import sys
from tempfile import TemporaryDirectory, TemporaryFile
from time import monotonic, sleep

from competition_sources import ROOT, SUITE

sys.path.insert(0, str(SUITE / "datasets"))
from generate import wide

PAGE_KIB = os.sysconf("SC_PAGESIZE") // 1024
SEED = 90317


def snapshot(observer):
    """Follow children of every thread. Count process address spaces only once."""
    pending, seen, sample = [observer], set(), []
    while pending:
        pid = pending.pop()
        if pid in seen:
            continue
        seen.add(pid)
        process = Path(f"/proc/{pid}")
        try:
            if pid != observer:
                name = (process / "comm").read_text().strip()
                kib = int((process / "statm").read_text().split()[1]) * PAGE_KIB
                if name != "observer" and kib:
                    sample.append((name, kib))
            for task in (process / "task").iterdir():
                pending.extend(map(int, (task / "children").read_text().split()))
        except (FileNotFoundError, ProcessLookupError, IndexError):
            pass  # a process exited between samples
    return sample


def observe(helper, cpu, mode, command, cwd):
    env = dict(os.environ, XDG_CACHE_HOME=str(cwd / "cache"), TEP_HOME=str(cwd / "home"))
    with TemporaryFile() as log, sp.Popen(
            ["taskset", "-c", str(cpu), helper, mode, *command],
            cwd=cwd, env=env, stdout=sp.PIPE, stderr=log) as proc:
        peak, count, top = 0, 0, []
        end = monotonic() + 120
        try:
            while mode == "hardware" and proc.poll() is None:
                sample = snapshot(proc.pid)
                total = sum(kib for _, kib in sample)
                count += int(bool(sample))
                if total > peak:
                    peak, top = total, sample
                if monotonic() > end:
                    raise TimeoutError(command)
                sleep(.0001)
            stdout = proc.communicate(timeout=120)[0]
        finally:
            if proc.poll() is None:
                proc.kill()
        if proc.returncode == 77 and mode == "syscalls":
            return None
        if proc.returncode:
            log.seek(0)
            raise RuntimeError((mode, command, proc.returncode, log.read(1500)))
    result = json.loads(stdout)
    if mode == "hardware":
        result.update(tree_peak_kib=peak or None, processes_at_peak=top, samples=count)
    return result


def sequence(helper, cpu, mode, tool, cwd, release):
    hello = cwd / "hello.tep"
    hello.write_bytes((ROOT / "examples/hello.tep").read_bytes())
    (cwd / "wide.tep").write_text(wide(1024))
    build = [tool, "build", "hello.tep", *(["--release"] if release else [])]
    rows = {}
    for metric, command in [
            ("check", [tool, "check", "hello.tep"]), ("check1024", [tool, "check", "wide.tep"]),
            ("fresh", build), ("unchanged", build), ("edit", build)]:
        if metric == "edit":
            hello.write_text(hello.read_text().replace("world", "edit"))
        result = observe(helper, cpu, mode, command, cwd)
        if result is None:
            return None
        if command == build:
            answer = b"Hello, edit!\n" if metric == "edit" else b"Hello, world!\n"
            if sp.check_output([cwd / "hello"], cwd=cwd, timeout=10) != answer:
                raise ValueError(f"wrong executable output on {metric}")
        rows[metric] = result
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--trials", type=int, default=3)
    p.add_argument("--cpu", type=int, default=4)
    p.add_argument("--release", action="store_true")
    p.add_argument("--tep", type=Path, default=ROOT / "target/release/tep")
    p.add_argument("--tep1", type=Path, default=ROOT / "target/dev2/tep1")
    options = p.parse_args()
    if options.out.exists() or options.trials < 1:
        p.error("use a fresh output path and positive trial count")
    rows, rng = [], random.Random(SEED)
    tools = {"tep": options.tep.resolve(), "tep1": options.tep1.resolve()}
    with TemporaryDirectory() as lab:
        helper = Path(lab) / "observer"
        sp.run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-std=c17",
                Path(__file__).with_suffix(".c"), "-o", helper], check=True)
        for trial in range(options.trials):
            order = list(tools)
            rng.shuffle(order)
            for compiler in order:
                row = dict(compiler=compiler, trial=trial)
                for mode in ("hardware", "syscalls"):
                    with TemporaryDirectory(dir=lab) as path:
                        row[mode] = sequence(helper, options.cpu, mode, tools[compiler],
                                             Path(path), options.release)
                rows.append(row)
    data = dict(cpu=options.cpu, seed=SEED, release=options.release, observations=rows,
                tools={name: sha256(tool.read_bytes()).hexdigest() for name, tool in tools.items()})
    options.out.parent.mkdir(parents=True, exist_ok=True)
    with options.out.open("x") as output:
        json.dump(data, output, indent=2)
        output.write("\n")
    print(f"Wrote {len(rows)} untimed census runs")


if __name__ == "__main__":
    main()
