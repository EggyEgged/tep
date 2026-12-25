"""Retain optimizer evidence and separate x86-64/glibc resource diagnostics."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "harness"))
import compute
from build import SUITE
from measure import SEED

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("run", type=Path, help="path containing portable-compute")
p.add_argument("dest", type=Path, help="new directory for diagnostic artifacts")
args = p.parse_args()
work = args.dest.resolve()
work.mkdir(parents=True)
report = {}
src = SUITE / "c/compute.c"
flags = ["-O3", "-ffp-contract=off"]
for lang in ("tep08", "tep", "clang", "gcc", "rust"):
    folder = args.run.resolve() / "portable-compute" / lang
    obj = folder / ("kernel.a" if lang == "rust" else "kernel.o")
    info = report[lang] = dict(footprint={})
    exe = work / lang
    subprocess.run(["clang", "-O2", "-fno-omit-frame-pointer", "-Wall", "-Werror",
                    Path(__file__).with_name("footprint.c"), obj,
                    *([folder / "host.o"] if lang.startswith("tep") else []),
                    "-Wl,--gc-sections", "-lm", "-ldl", "-pthread", "-o", exe], check=True)
    for which in (29, 30):
        name, _, n, _ = compute.CASES[which]
        sizes = info["footprint"][name] = {}
        for size in (n, n*2, n*4):
            check = compute.expected(which, size, SEED)
            command = [exe, *map(str, (which, size, SEED, check))]
            sizes[size] = json.loads(subprocess.check_output(command))
    if lang == "gcc":
        subprocess.run(["gcc", *flags, "-fopt-info-vec-all=gcc.remarks", "-S", src,
                        "-o", "gcc.s"], cwd=work, check=True)
        continue
    if lang == "rust":
        subprocess.run(["rustc", "-O", "--edition=2024", "--crate-type=lib", "-C", "panic=abort",
                        "-C", "codegen-units=1", "--emit=asm,llvm-ir", "--crate-name=compute",
                        SUITE / "rust/compute.rs"], cwd=work, check=True)
        ir = (work / "compute.ll").read_text()
    else:
        source = folder / "kernel.ll" if lang.startswith("tep") else src
        with (work / f"{lang}.remarks").open("w") as log:
            subprocess.run(["clang", *flags, "-Rpass=loop-vectorize", "-Rpass-missed=loop-vectorize",
                            "-Rpass-analysis=loop-vectorize", "-c", source, "-o", f"{lang}.o"],
                           cwd=work, stderr=log, check=True)
        remarks = (work / f"{lang}.remarks").read_text()
        info["vectorized"] = remarks.count("vectorized loop (")
        info["missed"] = remarks.count("loop not vectorized [-Rpass-missed=loop-vectorize]")
        subprocess.run(["clang", *flags, "-S", "-emit-llvm", source, "-o", f"{lang}.ll"],
                       cwd=work, check=True)
        ir = (work / f"{lang}.ll").read_text()
    info["packed_f64_adds"] = ir.count("fadd <2 x double>")
    info["append_sites"] = ir.count("call i32 @tep_rt_append(")
    info["reserve_sites"] = ir.count("call i32 @tep_rt_reserve(")
    info["all_calls"] = ir.count(" call ")
    info["allocas"] = ir.count(" alloca ")
(work / "diagnostics.json").write_text(json.dumps(report, indent=2) + "\n")
