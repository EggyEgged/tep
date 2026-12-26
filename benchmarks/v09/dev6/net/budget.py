#!/usr/bin/env python3
"""Independent low-load follow-up to the saturated loopback sweep."""
from argparse import ArgumentParser
import fcntl
import gzip
import json
import random
import shutil

from bench import LAB, LANGS, WORK, digest, one

# Predeclared after the primary sweep. Retain all failures and missed offers.
CONFIG = ("sustained", 200, 1000, 1)
SCHEDULE = (("primary",15,612609),("replay",5,612727))


def run(dest, args):
    meta = json.loads((dest/"build.json").read_text())
    assert not (dest/"budget.json").exists(), "use a fresh run ID"
    for lang, build in meta["builds"].items():
        assert digest(dest/lang) == build["sha256"]
    assert args.server_cpu != args.client_cpu
    meta.update(study="lower-load follow-up", server_cpu=args.server_cpu, client_cpu=args.client_cpu,
                p99_budget_us=2000, max_client_cpu_fraction=.85, rows=[])
    with gzip.GzipFile(dest/"budget.ns.gz","wb",compresslevel=3,mtime=0) as samples:
        for phase,count,seed in SCHEDULE:
            rng = random.Random(seed)
            place = dest/"low-load"/phase
            place.mkdir(parents=True,exist_ok=True)
            asset = place/"asset.bin"
            asset.write_bytes(rng.randbytes(16384))
            meta[phase+"_asset"] = digest(asset)
            meta[phase+"_seed"] = seed
            for lang in LANGS:
                shutil.copy2(dest/lang,place/lang)
            for trial in range(count):
                for w in rng.sample(WORK,len(WORK)):
                    for lang in rng.sample(LANGS,len(LANGS)):
                        row = one(dest,place,asset,args,w,lang,trial,CONFIG,samples)
                        meta["rows"].append(row)
                print(phase, trial+1, len(meta["rows"]),flush=True)
                (dest/"budget.json").write_text(json.dumps(meta,indent=2)+"\n")
    meta["latencies_sha256"] = digest(dest/"budget.ns.gz")
    (dest/"budget.json").write_text(json.dumps(meta,indent=2)+"\n")


if __name__=="__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--id", default="loopback")
    parser.add_argument("--server-cpu",type=int,default=4)
    parser.add_argument("--client-cpu",type=int,default=0)
    args = parser.parse_args()
    dest = LAB/"net"/args.id
    assert dest.parent == LAB/"net" and args.id not in (".","..","")
    with (LAB/"measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(dest,args)
