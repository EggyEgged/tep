#!/usr/bin/env python3
"""Profile an unmodified, unstripped, single-threaded Linux binary with SIGPROF."""
import argparse
import bisect
from collections import Counter
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--runs", type=int, default=10)
    p.add_argument("cmd", nargs=argparse.REMAINDER)
    args = p.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        so, trace = Path(tmp) / "sample.so", Path(tmp) / "trace"
        subprocess.run(["clang", "-shared", "-fPIC", "-O2", Path(__file__).with_suffix(".c"),
                        "-o", so], check=True)
        env = dict(os.environ, LD_PRELOAD=str(so), TEP_SAMPLE_FILE=str(trace))
        for _ in range(args.runs):
            subprocess.run(args.cmd, check=True, env=env, stdout=subprocess.DEVNULL)
        data = trace.read_bytes()
    symbols = []
    output = subprocess.check_output(["nm", "-nSC", args.cmd[0]], text=True)
    for line in output.splitlines():
        fields = line.split(maxsplit=3)
        if len(fields) == 4 and fields[2] in "tTwW":
            symbols.append((int(fields[0], 16), int(fields[1], 16), fields[3]))
    offsets = [row[0] for row in symbols]
    hits = Counter()
    for pc, in struct.iter_unpack("Q", data):
        idx = bisect.bisect_right(offsets, pc) - 1
        addr, size, name = symbols[idx]
        if idx < 0 or pc >= addr + size:
            name = "[shared libraries or unsymbolized]"
        hits[name] += 1
    print(json.dumps(dict(command=args.cmd, runs=args.runs, samples=hits.total(),
                          counts=dict(hits.most_common())), indent=2))


if __name__ == "__main__":
    main()
