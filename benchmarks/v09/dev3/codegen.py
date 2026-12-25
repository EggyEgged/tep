"""Separate optimizer diagnostics, retired branches and adverse layout checks."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import random
import re
from statistics import median
import subprocess as sp

from placements import ROOT, ORDER, compute, ordered, relocate
from build import HERE, SUITE
from disasm import capture
import library


def inspect(work, src, name):
    work.mkdir()
    ir, asm = work / "opt.ll", work / "kernel.s"
    c = SUITE / "c/compute.c"
    flags = ["-O3", "-ffp-contract=off", "-ffunction-sections", "-fdata-sections", "-pthread"]
    obj = src / "bench"
    with (work / "remarks").open("w") as remarks:
        if name == "gcc":
            sp.run(["gcc", *flags, "-S", "-fopt-info-vec-all", c, "-o", asm],
                   check=True, stderr=remarks)
            return {}
        if name == "rust":
            sp.run(["rustc", "--edition=2024", "--crate-type=staticlib", "-O", "-Cpanic=abort",
                    "-Ccodegen-units=1", "-Cremark=loop-vectorize",
                    f"--emit=llvm-ir={ir},asm={asm}", SUITE / "rust/compute.rs"],
                   check=True, stderr=remarks)
        else:
            source = c if name == "clang" else src / "kernel.ll"
            sp.run(["clang", *flags, "-S", "-Rpass=loop-vectorize", "-Rpass-missed=loop-vectorize",
                    "-Rpass-analysis=loop-vectorize", source, "-o", asm], check=True, stderr=remarks)
            sp.run(["clang", *flags, "-S", "-emit-llvm", source, "-o", ir], check=True)
    text = ir.read_text()
    notes = (work / "remarks").read_text()
    record = dict(vectorized=notes.count("vectorized loop ("),
                  missed=notes.count("loop not vectorized [-Rpass-missed=loop-vectorize]"),
                  calls=text.count(" call "), overflow=len(re.findall(r"call .*?@llvm\.\w+\.with\.overflow", text)),
                  allocas=text.count(" alloca "), append=text.count("call i32 @tep_rt_append("),
                  reserve=text.count("call i32 @tep_rt_reserve("), spills=asm.read_text().count("Spill"))
    if name != "rust":
        sp.run(["opt", "-passes=verify", "-disable-output", ir], check=True)
    loop = capture(obj).get("construction")
    if loop:
        # Feed straight-line hot instructions only. llvm-mca is a scheduler model.
        lines = [line.split(None, 1)[1] for line in loop["code"].splitlines()]
        lines = [s for s in lines if not s.startswith("j")]
        lines = [s.split("#")[0].replace("nop    DWORD PTR [rax+rax*1+0x0]", "nop") for s in lines]
        model = ".intel_syntax noprefix\n" + "\n".join(lines) + "\n"
        (work / "loop.s").write_text(model)
        out = sp.run(["llvm-mca", "-mcpu=alderlake", "-iterations=100"], text=True,
                     input=model, capture_output=True, check=True)
        (work / "estimate").write_text(out.stdout + out.stderr)
        record["mca_cycles_per_block"] = float(re.search(r"Block RThroughput:\s*([.\d]+)", out.stdout)[1])
        record["excerpt"] = loop
    return record


def branch_counts(work, bins):
    # Same observer, new diagnostic group. Do not mix this run with primary counters.
    driver = (HERE / "driver.c").read_text().replace("PERF_COUNT_HW_CACHE_MISSES",
                                                     "PERF_COUNT_HW_BRANCH_INSTRUCTIONS")
    sp.run(["clang", "-O3", "-DKERNEL=compute", "-x", "c", "-c", "-", "-o", work / "branch.o"],
           check=True, text=True, input=driver)
    results = {name: [] for name in bins}
    for name, src in bins.items():
        objects = ["kernel.a" if name == "rust" else "kernel.o"]
        if name in ("dev2", "tep"):
            objects.append("host.o")
        sp.run(["gcc" if name == "gcc" else "clang", "-Wl,--gc-sections", work / "branch.o",
                *objects, "-pthread", "-ldl", "-lm", "-o", work / name / "branch"], cwd=src, check=True)
    check = str(compute.expected(2, 4096, 913))
    for _, lang in ordered(bins, 20, random.Random(ORDER)):
        _, _, *events = map(int, sp.check_output(
            [work / lang / "branch", "2", "4096", "913", check, "300"]).split())
        if len(events) == 4:
            results[lang].append([x / 300 for x in events])
    return results


def stored(work, paths):
    rng = random.Random(ORDER)
    results = {}
    for profile in ("portable", "native"):
        binaries = {}
        for name, path in paths.items():
            for pad in [0, 64, 144, 256, 512]:
                src = path / f"{profile}-library" / name
                label = f"{profile}-{name}-{pad}"
                binaries[label] = relocate(src, name, work, pad)
                symbols = sp.check_output(["nm", "-nS", binaries[label]], text=True)
                results[label] = dict(ns=[], address=[int(row.split()[0], 16) for row in symbols.splitlines()
                                                       if row.endswith(" tep.stored")])
        for _, label in ordered(binaries, 60, rng):
            check = str(library.expected(17, 8192, 913))
            elapsed = int(sp.check_output([binaries[label], "17", "8192", "913", check, "80"]).split()[0])
            results[label]["ns"].append(elapsed / 80)
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path)
    parser.add_argument("main", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--cpu", type=int, default=4)
    args = parser.parse_args()
    with (ROOT / "target/v09/.timing").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.sched_setaffinity(0, [args.cpu])
        dest = args.work.resolve()
        dest.mkdir(parents=True)
        paths = dict(dev2=args.controls.resolve(), tep=args.main.resolve())
        bins = {lang: paths.get(lang, paths["dev2"]) / "portable-compute" / lang
                for lang in [*paths, "gcc", "clang", "rust"]}
        evidence = dict(static={lang: inspect(dest / lang, path, lang) for lang, path in bins.items()},
                        counters=branch_counts(dest, bins), stored=stored(dest, paths))
        for label, result in evidence["stored"].items():
            print(label, result["address"], median(result["ns"]))
        (dest / "codegen.json.gz").write_bytes(gzip.compress(json.dumps(evidence).encode(), mtime=0))
