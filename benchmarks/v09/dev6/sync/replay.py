"""Second executable layout, independent seeds, then an untimed allocation census."""
import fcntl
import gzip
import hashlib
import json
import os
import random
import subprocess as sp
import run

HEAP = ("allocations bytes peak_live retained_live peak_usable slack reallocations "
        "moved_payload copy_bytes sampled_stack unknown_frees arena retained_arena "
        "mmap non_top_free").split()
WRAPS = ("-Wl,--wrap=main,--wrap=malloc,--wrap=realloc,--wrap=calloc,--wrap=posix_memalign,"
         "--wrap=free,--wrap=memcpy,--wrap=memmove")
SRC = run.WORK
DIR = SRC / "relocated"
LAYOUT = 457
SEED = 395169
OUTPUT = SRC / "replay.json.gz"


def build():
    DIR.mkdir(exist_ok=True)
    sp.run(["clang", "-O3", "-c", run.HERE / "heap.c", "-o", DIR / "heap.o"], check=True)
    hashes = {}
    for impl in run.IMPL:
        for width in (1, 64):
            name = f"{impl}-{width}"
            files = [SRC / f"{name}.o"]
            if impl in ("dev5", "dev6"):
                files += [SRC / f"{impl}-host.o"]
            if impl == "rust":
                files = [SRC / "rust/release/libsync_control.a"]
            cc = "gcc" if impl == "gcc" else "clang"
            common = [cc, "-Wl,--gc-sections", SRC / "probe.o", *files, "-pthread", "-lm", "-ldl"]
            for file, flags in [(name, ["-fuse-ld=lld", f"-Wl,--shuffle-sections=.text.*={LAYOUT}"]),
                                ("heap-" + name, [DIR / "heap.o", WRAPS])]:
                sp.run([*common, *flags, "-o", DIR / file], check=True)
                hashes[file] = hashlib.sha256((DIR / file).read_bytes()).hexdigest()
    return hashes


def census(row):
    os.sched_setaffinity(0, row["affinity"])
    params = row["params"]
    heaps = {}
    for impl in run.IMPL:
        cmd = [DIR / f"heap-{impl}-{params[-1]}", *map(str, params)]
        reports = []
        for trial in range(3):
            lines = sp.check_output([*cmd, str(SEED + trial)], timeout=30).splitlines()
            assert len(lines) == 2
            assert int(lines[0].split()[0]) == row["samples"][impl][trial][0]
            reports.append(dict(zip(HEAP, map(int, lines[1].split()), strict=True)))
        heaps[impl] = reports
    return heaps


def main():
    if OUTPUT.exists():
        raise ValueError("supply a fresh workspace")
    with (run.LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        metadata = dict(seed=SEED, layout=LAYOUT, sha256=build(),
                        linker=sp.check_output(["ld.lld", "--version"], text=True).strip(),
                        rounds=run.ROUNDS, cpu=run.topology())
        ordered = list(run.cases())
        rng = random.Random(SEED)
        rng.shuffle(ordered)
        rows = []
        for case in ordered:
            row = run.run(case, rng, SEED, directory=DIR)
            rows.append(row)
            print(row["name"], row["n"], row["workers"], flush=True)
        snapshot = SRC / "relocated-time.json.gz"
        snapshot.write_bytes(gzip.compress(json.dumps(dict(metadata=metadata, rows=rows)).encode(), mtime=0))
        for row in rows:
            row["heap"] = census(row)
        OUTPUT.write_bytes(gzip.compress(json.dumps(dict(metadata=metadata, rows=rows)).encode(),
                                         mtime=0))


if __name__ == "__main__":
    main()
