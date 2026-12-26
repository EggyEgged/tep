"""Deterministic process-level worker applications. Keep preparation outside the clock."""
import argparse
from collections import Counter
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "harness"))
from build import ROOT, digest, sizes
from measure import ordered, stats

MASK = (1 << 64) - 1
CASES = ("file_search", "mixed_io", "parallel_json", "parallel_csv",
         "word_frequency", "diffusion", "shared_kv", "bounded_pipeline")
LAB = ROOT/"target/dev6"
LANGS = ("tep", "dev5", "gcc", "clang", "rust")


def rolling(data):
    x = 0
    for b in data:
        x = (257*x + b) & MASK
    return x


def fixture(directory, mode, n, lanes, seed):
    rng = random.Random(seed)
    total = 0
    all_words = Counter()
    for lane in range(lanes):
        path = directory/f"shard-{lane}"
        if mode in (0, 1):
            # Variable record lengths, split CR/LF and an unterminated final line.
            rows = [("needle " if rng.randrange(8) == 0 else "δ ") +
                    str(rng.randrange(1000000)) + "x" * rng.randrange(1, 92) for _ in range(n)]
            path.write_bytes("\r\n".join(rows).encode())
            part = (sum(i for i, s in enumerate(rows, 1) if "needle" in s) if mode == 0 else
                    sum(rolling(s.encode()) ^ i for i, s in enumerate(rows, 1)))
        elif mode in (2, 3):
            values = [rng.randrange(100000) for _ in range(n)]
            if mode == 2:
                path.write_text(json.dumps(values, separators=(',', ':')))
                part = sum((i+1)*x for i, x in enumerate(values))
            else:
                assert n % 4 == 0
                path.write_text("".join(",".join(map(str, values[i:i+4]))+"\n" for i in range(0,n,4)))
                part = sum((i%4+1)*x for i, x in enumerate(values))
        elif mode == 4:
            tokens = [rng.choice(["W", "w"]) + str(rng.randrange(4001)) for _ in range(n)]
            path.write_text(" ".join(tokens))
            all_words.update(x.lower() for x in tokens)
            continue
        elif mode == 5:
            v = [(i*73+lane) % 1009 for i in range(n)]
            for _ in range(16):
                v = v[:2] + [(v[i-2]+v[i-1]+v[i]*4+v[i+1]+v[i+2])//8
                             for i in range(2,n-2)] + v[-2:]
            part = sum((i+1)*x for i,x in enumerate(v))
        elif mode == 6:
            all_words.update((i*37+lane)%4093 for i in range(n))
            continue
        else:
            return sum((i+1)*(i*37%1009) for i in range(n))
        total += (lane+1)*part
    for key, count in all_words.items():
        weight = rolling(key.encode()) if mode == 4 else key+1
        total += weight*count**2
    return total & MASK


def run(args):
    work = args.dir.resolve()
    launcher = work/"launch"
    subprocess.run(["clang", "-O2", HERE/"launch.c", "-o", launcher], check=True)
    langs = LANGS[1:] if args.controls else LANGS
    rng = random.Random(args.seed)
    cpus = sorted(os.sched_getaffinity(0))[::2][:4]
    os.sched_setaffinity(0, cpus)
    data = dict(seed=args.seed, cpus=cpus, trials=args.trials, warmups=2, rows=[],
                builds={k: sizes(work/k) for k in langs},
                units="wall_ns, peak_kib, user_us, system_us, voluntary_switches, preemptions")
    for mode, name in enumerate(CASES):
        for factor in args.scales:
            n = (4096,4096,8192,8192,8192,16384,2048,8192)[mode]*factor
            lanes = 1 if mode == 7 else 4
            want = fixture(work,mode,n,lanes,args.seed + mode*1000 + factor)
            row = dict(name=name,n=n,lanes=lanes,checksum=want,order=[],results={})
            if mode < 5:
                row['inputs'] = [digest(work/f'shard-{i}') for i in range(lanes)]
            for r,k in ordered(langs,args.trials+2,rng):
                p = subprocess.run([launcher,work/k,str(mode),str(lanes),str(n)],cwd=work,
                                   capture_output=True,check=True,timeout=30)
                if p.stdout != f"{want}\n".encode():
                    raise ValueError((k,name,n,p.stdout,want))
                if r >= 2:
                    row['order'].append(k)
                    row['results'].setdefault(k,[]).append(list(map(int,p.stderr.split())))
            data['rows'].append(row)
            print(name,n,{k: round(statistics.median(x[0] for x in row['results'][k])/1e6,3)
                          for k in langs},flush=True)
    args.out.write_bytes(gzip.compress(json.dumps(data).encode(),mtime=0))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--seed",type=int,default=611073)
    p.add_argument("--dir",type=Path,default=LAB/"apps")
    p.add_argument("--out",type=Path,default=LAB/"workers.json.gz")
    p.add_argument("--trials",type=int,default=20)
    p.add_argument("--scales",nargs="+",type=int,default=[1,4])
    p.add_argument("--controls",action="store_true")
    args = p.parse_args()
    with (LAB/"measure.lock").open("a") as f:
        fcntl.flock(f,fcntl.LOCK_EX)
        run(args)
