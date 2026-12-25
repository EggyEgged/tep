#!/usr/bin/env python3
"""Reproduce target checks independently. No downloads, registration or native fallback."""
import argparse
import json
import os
from pathlib import Path
import shlex
import subprocess as sp
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TEP = Path(os.environ.get("TEP", ROOT / "target/release/tep")).resolve()
DEMO = ROOT / "examples/portable"


def run(*cmd, stdin="", cwd=ROOT):
    result = sp.run(cmd, cwd=cwd, text=True, input=stdin, stdout=sp.PIPE, timeout=180)
    if result.returncode:
        raise RuntimeError(f"{cmd} returned {result.returncode}: {result.stdout}")
    return result.stdout


def objects(work):
    expected = {"x86_64": "x86_64", "i686": "i386", "armv7": "arm",
                "thumbv7m": "thumb", "riscv64imac": "riscv64", "aarch64": "aarch64"}
    for line in run(TEP, "target", "list").splitlines():
        triple = line.split()[0]
        dest = work / triple
        build = [TEP, "build", "tests/ffi/count.tep", "--lib", "--target", triple, "--out-dir", dest]
        run(*build, "--emit", "ir")
        run("opt", "-passes=verify", "-disable-output", dest / "count.ll")
        run(*build, "--emit", "obj")
        info = run("llvm-readobj", "--file-headers", dest / "count.o")
        arch = triple.split("-")[0]
        names = {expected.get(arch, arch)}
        if arch == "thumbv7m":
            names.add("arm")
        if arch == "aarch64":
            names.add("arm64")
        if not any(f"Arch: {name}\n" in info for name in names):
            raise RuntimeError(f"wrong architecture for {triple}: {info[:200]}")
        if "tep_count_byte" not in run("llvm-nm", dest / "count.o"):
            raise RuntimeError(f"missing C export for {triple}")
        palette = [TEP, "build", "examples/metaprogramming/wasm.tep", "--lib",
                   "--target", triple, "--out-dir", dest]
        run(*palette, "--emit", "ir")
        run("opt", "-passes=verify", "-disable-output", dest / "wasm.ll")
        run(*palette, "--emit", "obj")
        if "quantize" not in run("llvm-nm", dest / "wasm.o"):
            raise RuntimeError(f"missing constant palette export for {triple}")
        print(triple, "verified IR and object for C and constant palette exports", flush=True)


def browser(work):
    meta = ROOT / "examples/metaprogramming"
    run(TEP, "build", meta / "wasm.tep", "--target", "wasm32-unknown-unknown",
        "--release", "--out-dir", work)
    print(run("node", meta / "wasm.mjs", work / "wasm.wasm").strip())
    folder = DEMO / "browser"
    run(TEP, "build", "--frozen", "--release", cwd=folder)
    print(run("node", folder / "test.mjs").strip())
    run(TEP, "build", DEMO / "tone.tep", "--release", "--target", "wasm32-unknown-unknown",
        "--target-cpu", "simd128", "--out-dir", work)
    print(run("node", "-e", """
        const bytes = require("node:fs").readFileSync(process.argv[1]);
        const {tone} = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports;
        for (let boost = 0; boost < 256; ++boost) {
            for (let lane = 0; lane < 16; ++lane) {
                if (tone(boost, lane) !== Math.min(255, 17 * lane + boost))
                    throw Error("incorrect saturation at " + [boost, lane]);
            }
        }
        console.log("Wasm SIMD passed all 4096 lane and brightness combinations");
    """, work / "tone.wasm").strip())


def hosted(t, work, runner, cc, simd_cpu):
    common = ["--target", t, "--release"]
    if runner:
        common += ["--runner", runner]
    if t == "wasm32-wasip1" and not runner:
        common += ["--runner", "node scripts/wasi.mjs --dir examples/scores"]
    if simd_cpu:
        for arg in ("x", "x" * 45, "x" * 255):
            output = run(TEP, "run", DEMO / "tone.tep", *common, "--target-cpu", simd_cpu, "--", arg)
            expected = [min(255, 17 * i + len(arg)) for i in range(16)]
            assert list(map(int, output.splitlines())) == expected, output
        print(t, simd_cpu, "saturating add passed", flush=True)
    bits = int(next(line.split()[-1] for line in run(TEP, "target", "info", t).splitlines()
                    if line.startswith("pointer width ")))
    output = run(TEP, "run", DEMO / "ownership.tep", *common)
    assert output.strip() == str(bits // 8 * len("café".encode())), output
    filename = "scores.txt" if t == "wasm32-wasip1" else "examples/scores/scores.txt"
    output = run(TEP, "run", DEMO / "files.tep", *common, "--", filename)
    assert output.strip() == "4 lines, 10 bytes, longest line 2 bytes", output
    apps = ["--manifest-path", ROOT / "examples/apps/tep.toml", "--frozen", *common]
    calc = run(TEP, "run", *apps, "-p", "calc", stdin="3.5*(2+4)\nquit\n")
    assert calc.strip() == "> 21\n>", calc
    data = {"answer": 42, "name": "λ"}
    output = run(TEP, "run", *apps, "-p", "jsonfmt", stdin=json.dumps(data))
    assert json.loads(output) == data, output
    print(t, "ownership, file I/O, calc and jsonfmt passed", flush=True)
    if t == "wasm32-wasip1":
        return
    run(TEP, "run", "tests/runtime/dynamic.tep", *common)
    if "-linux-" in t:
        for name in ("threads", "sync_atomics", "par_sort", "async_channels"):
            source = f"examples/concurrency/{name}.tep"
            actual = run(TEP, "run", source, *common)
            assert actual == run(TEP, "run", source, "--release"), (t, name, actual)
        print(t, "thread, atomic, parallel and async outputs match native execution", flush=True)
        for name in ("tree", "matrix", "buffer", "evaluator", "json"):
            source = f"examples/metaprogramming/{name}.tep"
            actual = run(TEP, "run", source, *common)
            assert actual == run(TEP, "interpret", source), (t, name, actual)
        print(t, "five metaprogramming examples match the interpreter", flush=True)
    if cc:
        run(TEP, "build", DEMO / "shared/stats.tep", "--emit", "cdylib", "--out-dir", work, *common)
        suffix = "dll" if "windows" in t else "dylib" if "apple" in t else "so"
        binary = work / ("client.exe" if suffix == "dll" else "client")
        flags = [] if suffix == "dll" else [f"-Wl,-rpath,{work}"]
        run(*shlex.split(cc), "-std=c11", "-I", work, DEMO / "shared/client.c",
            work / f"stats.{suffix}", *flags, "-o", binary)
        output = run(*shlex.split(runner or ""), binary)
        assert output.strip() == "C ABI passed", output
        print(t, "C shared library callback and layout passed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--objects", action="store_true")
    parser.add_argument("--browser", action="store_true")
    parser.add_argument("--hosted", metavar="TRIPLE")
    parser.add_argument("--simd-cpu", help="also run the saturation example with this hosted CPU")
    parser.add_argument("--runner", help="runner and fixed arguments for the hosted target")
    parser.add_argument("--cc", help="also compile an independent shared-library client with this driver")
    args = parser.parse_args()
    if args.simd_cpu and not args.hosted:
        parser.error("--simd-cpu requires --hosted")
    if not (args.objects or args.browser or args.hosted):
        parser.error("choose --objects, --browser or --hosted TRIPLE")
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        if args.objects:
            objects(work)
        if args.browser:
            browser(work)
        if args.hosted:
            hosted(args.hosted, work, args.runner, args.cc, args.simd_cpu)


if __name__ == "__main__":
    main()
