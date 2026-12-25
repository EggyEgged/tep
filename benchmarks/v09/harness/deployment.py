"""Cold executable startup and in-process WebAssembly calls on Linux x86-64."""

import json
import os
from pathlib import Path
import re
import shutil
import subprocess

from build import HERE, ROOT, digest, sizes
from measure import SEED, compare, finish, launch, ordered

SOURCES = {
    "empty": "fn main() -> i32:\n    return 0\n",
    "args": """import std.env

fn main():
    let args = env.args().expect("arguments")
    var total: usize = 0
    for arg in &args:
        total += arg.len()
    print(total)
""",
}


def wasm_rust():
    """Use an installed rust-std or a matching unpacked sysroot. Never download one."""
    for target in ("wasm32-unknown-unknown", "wasm32-wasip1"):
        lib = subprocess.check_output(["rustc", "--target", target, "--print", "target-libdir"],
                                      text=True).strip()
        if any(Path(lib).glob("libcore-*.rlib")):
            return ["--target", target]
    version = subprocess.check_output(["rustc", "--version"], text=True).split()[1]
    local = ROOT / f"target/v08/rust-std-{version}-wasm32-wasip1/rust-std-wasm32-wasip1"
    sysroot = Path(os.environ.get("TEP_WASM_SYSROOT", local)).resolve()
    if any((sysroot / "lib/rustlib/wasm32-wasip1/lib").glob("libcore-*.rlib")):
        return ["--target", "wasm32-wasip1", "--sysroot", sysroot]
    return None


def build_artifacts(path, compilers, reference):
    """Return one directory per toolchain, with independent project and output files."""
    path.mkdir()
    commands = {}
    rust_target = wasm_rust()
    for lang in (*compilers, "clang", "gcc", "rust"):
        work = path / lang
        work.mkdir()
        commands[lang] = []

        def run(*args):
            commands[lang].append(list(map(str, args)))
            subprocess.run(args, cwd=work, check=True, capture_output=True, timeout=120)

        if lang in compilers:
            root = reference if lang == "tep08" else ROOT
            compiler = compilers[lang]
            for name, src in SOURCES.items():
                (work / f"{name}.tep").write_text(src)
                run(compiler, "build", f"{name}.tep", "--release", "--reproducible", "-o", name)
            shutil.copytree(root / "examples/freestanding", work / "trace",
                            ignore=shutil.ignore_patterns("build"))
            run(compiler, "build", "--manifest-path", "trace/tep.toml", "--frozen",
                "--release", "--reproducible", "--out-dir", work)
            run(compiler, "build", root / "examples/portable/browser/src/lib.tep",
                "--target", "wasm32-unknown-unknown", "--release", "--reproducible", "--out-dir", work)
        else:
            for mode in ("empty", "args", "trace", "browser"):
                obj = mode in ("trace", "browser")
                output = mode + ".o" if obj else mode
                if lang == "rust":
                    if mode == "browser" and rust_target is None:
                        continue
                    extra = ["--crate-type=lib", "--emit=obj"] if obj else []
                    if mode == "browser":
                        extra += rust_target
                    run("rustc", "--edition=2024", "--cfg", mode, "-O", "-C", "panic=abort",
                        *extra, HERE / "deployment.rs", "-o", output)
                else:
                    extra = ["-ffreestanding", "-c"] if obj else []
                    if mode == "browser":
                        if lang == "gcc":
                            continue
                        extra += ["--target=wasm32-unknown-unknown"]
                    run(lang, "-O3", "-ffp-contract=off", "-D" + mode.upper(), *extra,
                        HERE / "deployment.c", "-o", output)
            run("llvm-ar", "rcs", "switch_trace.a", "trace.o")
            if (work / "browser.o").exists():
                run("wasm-ld", "--no-entry", "--allow-undefined", "--export=add",
                    "--export=count", "--export=escape", "browser.o", "-o", "lib.wasm")
        run("clang", "-nostdlib", "-static", "-Wl,--gc-sections", "-o", "image",
            ROOT / "examples/freestanding/start.S", "switch_trace.a")
        if subprocess.check_output(["nm", "-u", work / "image"]):
            raise RuntimeError(f"unresolved freestanding import from {lang}")
        if b"INTERP" in subprocess.check_output(["readelf", "-l", work / "image"]):
            raise RuntimeError(f"unexpected dynamic loader in {lang} image")
    return commands


def expected(name, n):
    if name == "wasm_count":
        return sum(((i * 1103515245 + SEED * 12345) >> 11) % 256 == SEED % 256
                   for i in range(n))
    total = 0
    for i in range(n):
        x = ((37 * i + SEED) % 1024 - 512) / 256
        y = ((19 * i + SEED) % 1024 - 512) / 256
        k = 0
        while k < 96 and x * x + y * y <= 4:
            x, y = x*x - y*y - 0.8, 2*x*y + 0.156
            k += 1
        total += (i + 1) * k
    return total


def executable_info(path):
    dynamic = subprocess.check_output(["readelf", "-d", path], text=True)
    info = dict(ns=[], peak_kib=[], needed=re.findall(r"\(NEEDED\).*?\[(.*?)\]", dynamic),
                **sizes(path))
    if path.name == "image":
        archive = path.parent / "switch_trace.a"
        info.update(staticlib_bytes=archive.stat().st_size, staticlib_sha256=digest(archive))
    return info


def wasm_info(file):
    stripped = file.with_suffix(".stripped.wasm")
    subprocess.run(["llvm-strip", file, "-o", stripped], check=True)
    return dict(binary_bytes=file.stat().st_size, stripped_bytes=stripped.stat().st_size,
                sha256=digest(file), ns=[], cold_ns=[], setup_ns=[], wall_ns=[], peak_kib=[],
                batch_reps=[])


def run_deployment(launcher, path, compilers, rng, args, data):
    commands = build_artifacts(path, compilers, Path(args.reference).resolve())
    data["metadata"]["deployment_commands"] = commands
    deploy = dict(group="deployment", category="E", profile="portable")
    for name, cmd, stdout in (
        ("startup_empty", ["./empty"], b""),
        ("startup_args", ["./args", "one", "two", "three"], b"17\n"),
        ("freestanding_trace", ["./image"], b""),
    ):
        results = {lang: executable_info(path / lang / cmd[0]) for lang in commands}
        for i, lang in ordered(results, args.trials + 2, rng):
            ns, peak, _ = launch(launcher, cmd, path / lang, expected=stdout)
            if i >= 2:
                results[lang]["ns"].append(ns)
                results[lang]["peak_kib"].append(peak)
        data["rows"].append(finish(dict(**deploy, name=name, n=1, results=results)))

    modules = {lang: path / lang / "lib.wasm" for lang in commands
               if (path / lang / "lib.wasm").exists()}
    unavailable = {"gcc": "no GCC wasm32 backend on this host"}
    if "rust" not in modules:
        unavailable["rust"] = "no wasm32 Rust sysroot"
    for name, base in (("wasm_count", 16384), ("wasm_escape", 256)):
        for scale in args.sizes:
            n = base * scale
            want = expected(name, n)
            results = {lang: wasm_info(file) for lang, file in modules.items()}
            for i, lang in ordered(results, args.trials + 2, rng):
                cmd = ["node", HERE / "deployment.mjs", modules[lang], name, n, SEED,
                       args.batch_ms, want]
                wall, peak, out = launch(launcher, cmd, path / lang, expected=None)
                if i >= 2:
                    sample = json.loads(out)
                    result = results[lang]
                    result["ns"].append(sample["elapsed"] / sample["reps"])
                    result["cold_ns"].append(sample["first"])
                    result["setup_ns"].append(sample["setup"])
                    result["batch_reps"].append(sample["reps"])
                    result["wall_ns"].append(wall)
                    result["peak_kib"].append(peak)
            row = finish(dict(**deploy, name=name, n=n, checksum=want, seed=SEED,
                              results=results, unavailable=unavailable))
            row["comparisons"]["C"] = compare(results, ["clang"])
            row["comparisons"]["best"] = compare(results, [x for x in results if x not in compilers])
            data["rows"].append(row)
