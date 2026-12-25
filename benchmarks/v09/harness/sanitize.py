#!/usr/bin/env python3
"""Validate the v09 kernel corpus with ASan, LeakSanitizer and C UBSan."""
import argparse
import importlib
import os
from pathlib import Path
import subprocess
import tempfile

from build import HERE, ROOT, SUITE, WRAP
from measure import SEED, verify


GROUPS = ("compute", "library", "systems")
CLANG = ["clang", "-pthread", "-O1", "-g", "-ffp-contract=off", "-fno-omit-frame-pointer",
         "-fsanitize=address,undefined", "-fno-sanitize-recover=all"]


def instrument(tep, group, dest):
    # Clang cannot retroactively insert frontend UBSan checks into LLVM IR.
    # Mark every tep definition for the ASan pass, including cleanup helpers.
    source = SUITE / "tep" / f"{group}.tep"
    ir = subprocess.check_output([tep, "build", source, "--lib", "--release", "--emit", "ir"],
                                 text=True, timeout=120)
    lines = ir.splitlines()
    marked = 0
    for index, line in enumerate(lines):
        if line.startswith("define "):
            if not line.endswith(" {"):
                raise ValueError(f"unrecognized definition in {source}: {line}")
            lines[index] = line[:-1] + "sanitize_address {"
            marked += 1
    if not marked:
        raise ValueError(f"no functions found in {source}")
    dest.write_text("\n".join(lines) + "\n")
    subprocess.run(["opt", "-passes=verify", "-disable-output", dest], check=True)


def headline_inputs(module, bins):
    # The randomized checks vary seeds. Also exercise every timed dataset
    # exactly under instrumentation, including the large headline cases.
    checked = 0
    for _, which, base, _ in module.CASES:
        for n in (base, base * 2, base * 4):
            args = [which, n, SEED, module.expected(which, n, SEED), 1]
            for folder in bins.values():
                subprocess.run([folder / "alloc", *map(str, args)], cwd=folder, check=True,
                               timeout=30, stdout=subprocess.DEVNULL)
                checked += 1
    return checked


def run(args, work):
    host = work / "host.o"
    subprocess.run([*CLANG, "-c", args.runtime / "host.c", "-o", host], check=True)
    total = 0
    for group in dict.fromkeys(args.groups):
        module = importlib.import_module(group)
        ir = work / f"{group}.ll"
        instrument(args.tep, group, ir)
        libs = ["-ldl", "-lm"]
        if group == "systems":
            libs.append("-lsqlite3")
        # The census binary invokes the kernel exactly once and checks its result
        # outside any timer. Reuse the same seeds and oracle as the comparison run.
        bins = {}
        for lang, sources in [("tep", [ir, host]), ("clang", [SUITE / "c" / f"{group}.c"])]:
            folder = work / group / lang
            folder.mkdir(parents=True)
            subprocess.run([*CLANG, "-DALLOCATIONS", f"-DKERNEL={group}", HERE / "driver.c",
                            *sources, WRAP, *libs, "-o", folder / "alloc"], check=True)
            bins[lang] = folder
        n = verify(module, module.CASES, bins, args.fuzz)
        n += headline_inputs(module, bins)
        total += n
        print(f"{group} passed {n} oracle checks across tep and Clang C", flush=True)
    print(f"{total} total checks passed with ASan, leak checks and C UBSan")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tep", type=Path, default=ROOT / "target/release/tep")
    parser.add_argument("--runtime", type=Path, default=ROOT / "runtime",
                        help="directory of the matching runtime/host.c")
    parser.add_argument("--groups", nargs="+", choices=GROUPS, default=GROUPS)
    parser.add_argument("--fuzz", type=int, default=4, help="extra random inputs per case")
    args = parser.parse_args()
    if args.fuzz < 0:
        parser.error("fuzz count must be nonnegative")
    os.environ.update(ASAN_OPTIONS="detect_leaks=1:halt_on_error=1",
                      UBSAN_OPTIONS="halt_on_error=1:print_stacktrace=1")
    with tempfile.TemporaryDirectory(prefix="v09-sanitize-") as tmp:
        os.environ["TMPDIR"] = tmp
        run(args, Path(tmp))


if __name__ == "__main__":
    main()
