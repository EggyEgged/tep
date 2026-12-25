#!/usr/bin/env python3
"""Run native concurrency examples and regression tests after cargo build --locked.

Pass --tsan on hosts with a working Clang ThreadSanitizer runtime.
All targets have process deadlines so a deadlock fails the suite.
"""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TEP = ROOT / "target/debug/tep"
SOURCES = [
    *sorted((ROOT / "tests/concurrency").glob("*.tep")),
    ROOT / "examples/async_basic.tep",
    *sorted((ROOT / "examples/concurrency").glob("*.tep")),
]
NO_ASYNC = [
    ROOT / "examples/hello.tep",
    ROOT / "examples/concurrency/threads.tep",
    ROOT / "examples/concurrency/par_iter.tep",
]
# These examples illustrate operations by printing their results. Check the
# computation in every build mode, including when assertions are absent.
EXPECTED = {
    "par_fork_join": "36 2 108 2 12",
    "par_iter": "30 18 5 2 10 true true 5 1 5 15 15 10 40 63",
    "par_sort": "1 256 512 512 1",
    "scoped_threads": "36 72 2 16",
    "threads": "42 worker-1 worker-1 7 true false hello, tep 4 30",
    "tls": "15 11 30 tls-worker 15 tls-main",
}
ENV = dict(os.environ, ASAN_OPTIONS="detect_leaks=1:halt_on_error=1",
           UBSAN_OPTIONS="halt_on_error=1", TSAN_OPTIONS="halt_on_error=1:second_deadlock_stack=1")


def run(*args, capture=False, timeout=90):
    return subprocess.run(args, check=True, timeout=timeout, env=ENV,
                          stdout=subprocess.PIPE if capture else subprocess.DEVNULL,
                          text=True).stdout


def compile_runtime(work, sanitizer):
    flags = ["clang", "-pthread", "-O1", "-g", "-fno-omit-frame-pointer",
             f"-fsanitize={sanitizer}"]
    obj = work / f"{sanitizer}.o"
    run(*flags, "-c", ROOT / "runtime/host.c", "-o", obj)
    return flags, obj


def instrument(ir, attribute):
    # Clang does not add sanitizer attributes to pre-existing LLVM IR.
    lines = ir.splitlines()
    for i, line in enumerate(lines):
        if line.startswith("define "):
            if not line.endswith(" {"):
                raise ValueError(f"unrecognized function definition: {line}")
            lines[i] = f"{line[:-1]}sanitize_{attribute} {{"
    return "\n".join(lines) + "\n"


def execute(binary, source):
    output = run(binary, capture=True, timeout=20).split()
    expected = EXPECTED.get(source.stem)
    if source.stem == "thread_pool":
        # Active and queued counts are snapshots taken during worker teardown.
        workers, total, active, queued, rejected = output
        if (workers, total, rejected) != ("4", "140", "true") or not (
            0 <= int(active) <= 4 and 0 <= int(queued) <= 12
        ):
            raise RuntimeError((binary, output))
    elif expected is not None and output != expected.split():
        raise RuntimeError((binary, output, expected))


def check(work, source, runtimes):
    binary = work / source.stem
    for profile in ([], ["--release"]):
        run(TEP, "build", source, *profile, "-o", binary)
        execute(binary, source)
    ir = run(TEP, "build", source, "--emit", "ir", capture=True)
    llvm = work / "test.ll"
    llvm.write_text(ir)
    run("opt", "-passes=verify", "-disable-output", llvm)
    for attribute, (flags, obj) in runtimes.items():
        llvm.write_text(instrument(ir, attribute))
        instrumented = work / f"{source.stem}.{attribute}"
        run(*flags, llvm, obj, "-lm", "-o", instrumented)
        execute(instrumented, source)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tsan", action="store_true", help="also run with ThreadSanitizer")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        runtimes = {"address": compile_runtime(work, "address,undefined")}
        if args.tsan:
            runtimes["thread"] = compile_runtime(work, "thread")
        for source in SOURCES:
            print(f"checking {source.relative_to(ROOT)}", flush=True)
            check(work, source, runtimes)
        for source in NO_ASYNC:
            binary = work / f"{source.stem}.link"
            run(TEP, "build", source, "-o", binary)
            if "tep_rt_async_" in run("nm", binary, capture=True):
                raise RuntimeError(f"{source.name} unexpectedly links the async runtime")
        modes = "dev, release, LLVM verification, ASan/UBSan" + (", TSan" if args.tsan else "")
        print(f"{len(SOURCES)} programs passed ({modes}), {len(NO_ASYNC)} link checks passed")


if __name__ == "__main__":
    main()
