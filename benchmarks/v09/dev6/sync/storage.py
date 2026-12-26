"""Measure the lifetime of a bounded batch of ordinary persistent ThreadPool tasks."""
import fcntl
import json
import os
from pathlib import Path
import random
import subprocess as sp

HERE = Path(__file__).resolve().parent
LAB = HERE.parents[3] / "target/dev6"
WORK = LAB / "sync"
LANGS = ["dev5", "dev6"]
out = WORK / "storage.json"
if out.exists():
    raise ValueError("use a fresh output")
data = dict(layout={}, trials=[], seed=7251, batch=1024, rounds=1024, semaphore_pairs=500000,
            layout_keys="semaphore thread task pool channel oneshot deque par_pool par_task mutex rwlock thread_stack par_stack",
            trial_keys="sum create_ns batch_ns idle_cpu_ns shutdown_ns semaphore_ns base empty sampled_peak first mid end dropped voluntary involuntary")
for lang in LANGS:
    root = LAB / "base" if lang == "dev5" else HERE.parents[3]
    cmd = ["clang", "-O3", "-march=native", "-pthread", "-I", root / "runtime"]
    sp.run([*cmd, HERE/"layout.c", "-lm", "-ldl", "-o", WORK/f"{lang}-layout"], check=True)
    sp.run([*cmd, *(["-DDEV6"] if lang == "dev6" else []), HERE/"storage.c",
            WORK/f"{lang}-host.o", "-lm", "-ldl", "-o", WORK/f"{lang}-storage"], check=True)
with (LAB/"measure.lock").open("a") as f:
    fcntl.flock(f, fcntl.LOCK_EX)
    os.sched_setaffinity(0, [0, 2, 4, 6])
    rng = random.Random(data["seed"])
    for lang in LANGS:
        data["layout"][lang] = list(map(int, sp.check_output([WORK/f"{lang}-layout"]).split()))
    for i in range(9):
        trial = {}
        for lang in rng.sample(LANGS, 2):
            args = [WORK/f"{lang}-storage", str(data["rounds"]), str(data["batch"])]
            trial[lang] = list(map(int, sp.check_output(args, timeout=30).split()))
        assert trial["dev5"][0] == trial["dev6"][0]
        print(i, trial["dev5"][2], trial["dev6"][2], flush=True)
        data["trials"].append(trial)
    out.write_text(json.dumps(data, indent=2)+"\n")
