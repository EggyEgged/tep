"""Separate the optimizer boundary from the observer, timer and allocation census."""
from hashlib import sha256
from pathlib import Path
import subprocess
import time

HERE = Path(__file__).resolve().parent
SUITE = HERE.parent
ROOT = SUITE.parents[1]
BASE = "783eb311e9629bcf88ccd798e3b5080610a0f8c3"
WRAP = "-Wl,--wrap=malloc,--wrap=realloc,--wrap=calloc,--wrap=posix_memalign"


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def sizes(path):
    copy = path.with_suffix(".stripped")
    subprocess.run(["strip", "-o", copy, path], check=True)
    return dict(binary_bytes=path.stat().st_size, stripped_bytes=copy.stat().st_size,
                sha256=digest(path))


def build(work, group, lang, compiler, source_root, profile, training=()):
    work.mkdir(parents=True, exist_ok=True)
    commands = []

    def run(*args, output=None, env=None):
        commands.append([str(a) for a in args])
        with (work / "build.log").open("ab") as log:
            subprocess.run(args, cwd=work, check=True, stdout=output or log, stderr=log, env=env)

    # The timer is compiled without LTO, including during a whole-kernel LTO test.
    for suffix, flags in [("driver", []), ("count", ["-DALLOCATIONS"])]:
        run("clang", "-O3", "-Wall", "-Wextra", "-Werror", f"-DKERNEL={group}",
            *flags, "-c", HERE / "driver.c", "-o", suffix + ".o")

    native = profile == "native"
    lto = profile == "lto"
    opt = "2" if profile == "o2" else "3"
    cflags = ["-O" + opt, "-ffp-contract=off", "-ffunction-sections", "-fdata-sections",
              "-pthread", *(["-march=native"] if native else []), *(["-flto"] if lto else [])]
    cc = "gcc" if lang == "gcc" else "clang"
    link = [cc, "-Wl,--gc-sections"]
    if lto:
        link += ["-flto"] + (["-fuse-ld=lld"] if cc == "clang" else [])
    if profile == "static":
        link.append("-static")
    libs = ["-lsqlite3"] if group == "systems" else []
    libs += ["-pthread", "-ldl", "-lm"]
    objects = ["kernel.a" if lang == "rust" else "kernel.o"]
    if compiler:
        objects.append("host.o")

    def compile_objects(mode):
        extra, rust_extra = [], []
        if mode:
            directory = work / "profile"
            directory.mkdir(exist_ok=True)
            path = directory if mode == "generate" or cc == "gcc" else work / "data.prof"
            extra = [f"-fprofile-{mode}={path}"]
            rust_extra = ["-C", f"profile-{mode}={path}"]
        if compiler:
            with (work / "kernel.ll").open("wb") as out:
                run(compiler, "build", SUITE / "tep" / (group + ".tep"), "--lib",
                    "--release", "--emit", "ir", output=out)
            run("opt", "-passes=verify", "-disable-output", "kernel.ll")
            run(cc, *cflags, *extra, "-c", "kernel.ll", "-o", "kernel.o")
            run(cc, *cflags, *extra, "-c", source_root / "runtime/host.c", "-o", "host.o")
        elif lang == "rust":
            run("rustc", "--edition=2024", "--crate-type=staticlib", "-C", "opt-level=" + opt,
                "-C", "codegen-units=1", "-C", "panic=abort", *rust_extra,
                *(["-C", "target-cpu=native"] if native else []),
                *(["-C", "lto=fat"] if lto else []),
                SUITE / "rust" / (group + ".rs"), "-o", "kernel.a")
        else:
            run(cc, *cflags, *extra, "-c", SUITE / "c" / (group + ".c"), "-o", "kernel.o")
        run(*link, *(extra if mode == "generate" else []),
            "driver.o", *objects, *libs, "-o", "bench")

    if profile == "pgo":
        import os
        compile_objects("generate")
        for args in training:
            run("./bench", *map(str, args), env=dict(os.environ,
                LLVM_PROFILE_FILE=str(work / "profile/%m.profraw")))
        if cc == "clang":
            run("llvm-profdata", "merge", "-o", "data.prof", "profile")
    start = time.perf_counter_ns()
    compile_objects("use" if profile == "pgo" else None)
    elapsed = time.perf_counter_ns() - start
    run(*link, "count.o", *objects, WRAP, *libs, "-o", "alloc")
    with (work / "bench.s").open("wb") as out:
        run("objdump", "-dC", "-M", "intel", "bench", output=out)
    return dict(commands=commands, build_ns=elapsed, **sizes(work / "bench"))
