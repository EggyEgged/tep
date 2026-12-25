#!/usr/bin/env python3
"""Repeat the unification block, with an identical copy of dev.1 inference on dev.2."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import shutil
import subprocess as sp
from tempfile import TemporaryDirectory

from compiler import LAB, ORDER, ROOT, fixture, ordered, PROBES
from measure import stats


def repeat(args, tmp):
    probe = LAB / "probes/semantics"
    for name in ["probe.rs", "Cargo.toml", "Cargo.lock"]:
        shutil.copyfile(probe / name, tmp / name)
    shutil.copyfile(LAB / "reference/compiler/tep_compiler/src/infer.rs", tmp / "infer.rs")
    # A separate target avoids replacing a reference probe. No edits to any compiler tree.
    sp.run(["cargo", "build", "--offline", "--release", "--locked"], cwd=tmp, check=True)
    tools = {k: PROBES[k] / "semantic" for k in ["tep1", "tep"]}
    tools["old_infer"] = tmp / "target/release/semantic"
    os.sched_setaffinity(0, [args.cpu])
    src = tmp / "fixture.tep"
    src.write_text(fixture(32))
    result = dict(seed=ORDER, cpu=args.cpu, warmups=2, data={})
    for name, binary in tools.items():
        symbols = sp.check_output(["nm", "-C", "-S", binary], text=True)
        sizes = {s.split("::")[-1]: int(s.split()[1], 16) for s in symbols.splitlines()
                 if " t <semantic::infer::Inference>::" in s and s.split("::")[-1].isalpha()}
        result["data"][name] = dict(sha256=sha256(binary.read_bytes()).hexdigest(),
                                    symbol_bytes=sizes, ns=[])
    for i, name in ordered(tools, args.trials + 2, random.Random(ORDER)):
        lines = sp.check_output([tools[name], src, "32"], text=True)
        label, total, reps = lines.splitlines()[0].split()
        if label != "unification":
            raise ValueError(lines)
        if i >= 2:
            result["data"][name]["ns"].append(int(total) / int(reps))
    for name, row in result["data"].items():
        row["stats"] = stats(row["ns"])
        print(name, row["stats"]["median"], row["stats"]["ci99"], row["symbol_bytes"])
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--out", type=Path, required=True)
    cli.add_argument("--cpu", type=int, required=True)
    cli.add_argument("--trials", type=int, default=40)
    opts = cli.parse_args()
    if opts.trials < 1 or opts.out.exists():
        cli.error("use a fresh output file and a positive number of trials")
    with TemporaryDirectory(dir=LAB) as directory:
        block = repeat(opts, Path(directory))
    with opts.out.open("x") as stream:
        json.dump(block, stream)
