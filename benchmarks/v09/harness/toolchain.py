"""Measuring library phases and complete commands separately avoids subtracting medians."""
import os
import shutil
import subprocess
import sys
from build import ROOT, SUITE
from measure import finish, launch, ordered
from phases import build_probe

sys.path.insert(0, str(SUITE / "datasets"))
from generate import wide


def run_compiler(launcher, path, compilers, reference, rng, args, data):
    path.mkdir()
    os.sched_setaffinity(0, args.cpus)
    probes = {}
    for lang in compilers:
        (path / lang).mkdir()
        probes[lang] = build_probe(reference if lang == "tep08" else ROOT,
                                   ROOT / "target/v09/probes" / lang)
    os.sched_setaffinity(0, args.cpus[:1])

    def record(name, n, results):
        row = finish(dict(group="compiler", category="F", profile="portable", name=name,
                          n=n, results=results))
        data["rows"].append(row)
        print(name, n, [round(v["stats"]["median"]) for v in results.values()], flush=True)

    def empty():
        return {lang: dict(ns=[], peak_kib=[]) for lang in compilers}

    for multiplier in args.sizes:
        n = 256 * multiplier
        src = path / f"wide{n}.tep"
        src.write_text(wide(n))
        for compiler in compilers.values():
            if subprocess.check_output([compiler, "run", src, "--release"]) != f"{n*(n-1)//2}\n".encode():
                raise ValueError("incorrect wide program")
        phases = ["lex", "parse", "resolve", "check", "ownership", "llvm"]
        phase_data = {phase: {lang: dict(ns=[]) for lang in compilers} for phase in phases}
        for _, lang in ordered(probes, args.trials, rng):
            output = subprocess.check_output([probes[lang], src, *phases], text=True, timeout=60)
            for line in output.splitlines():
                phase, elapsed, reps = line.split()
                phase_data[phase][lang]["ns"].append(int(elapsed) / int(reps))
        for phase in phases:
            record(phase, n, phase_data[phase])

    for name, src in [("macro_expand", "testing"), ("traits_and_generics", "matrix"),
                      ("constant_evaluation", "wasm")]:
        results = empty()
        source = ROOT / f"examples/metaprogramming/{src}.tep"
        for i, lang in ordered(compilers, args.trials + 2, rng):
            if name == "macro_expand":
                out = subprocess.check_output([probes[lang], source, "expand"], text=True)
                _, ns, count = out.split()
                if i >= 2:
                    results[lang]["ns"].append(int(ns) / int(count))
                    results[lang].pop("peak_kib", None)
            else:
                cmd = [compilers[lang], "check", source]
                if src == "wasm":
                    cmd += ["--lib"]
                ns, peak, _ = launch(launcher, cmd, path)
                if i >= 2:
                    results[lang]["ns"].append(ns)
                    results[lang]["peak_kib"].append(peak)
        record(name, 1, results)

    clean, cached, edited = empty(), empty(), empty()
    for i, lang in ordered(compilers, args.trials + 2, rng):
        # Private copies never delete receipts or change an existing package.
        directory = path / lang / f"sample{i}"
        directory.mkdir()
        src = directory / "hello.tep"
        shutil.copyfile(ROOT / "examples/hello.tep", src)
        dest = directory / "hello"
        for result, answer in [(clean, b"Hello, world!\n"), (cached, b"Hello, world!\n"),
                               (edited, b"Hello, edit!\n")]:
            if result is edited:
                src.write_text(src.read_text().replace("world", "edit"))
            cmd = [compilers[lang], "build", src, "--release", "-o", dest]
            ns, peak, _ = launch(launcher, cmd, directory)
            if subprocess.check_output([dest]) != answer:
                raise ValueError("stale or incorrect native build")
            if i >= 2:
                result[lang]["ns"].append(ns)
                result[lang]["peak_kib"].append(peak)
    for name, result in [("clean_build", clean), ("unchanged_build", cached),
                         ("private_edit", edited)]:
        record(name, 1, result)

    for lang, tep in compilers.items():
        folder = path / lang
        with (folder / "hello.ll").open("wb") as out:
            subprocess.run([tep, "build", ROOT / "examples/hello.tep", "--emit", "ir",
                            "--release"], stdout=out, check=True)
        tree = reference if lang == "tep08" else ROOT
        subprocess.run(["clang", "-O2", "-ffunction-sections", "-fdata-sections",
                        "-c", tree / "runtime/host.c", "-o", folder / "host.o"], check=True)
    for name, cmd in [
            ("native_object", ["clang", "-O3", "-c", "hello.ll", "-o", "hello.o"]),
            ("link", ["clang", "-Wl,--gc-sections", "hello.o", "host.o", "-lm", "-pthread",
                      "-o", "hello"])]:
        results = empty()
        for i, lang in ordered(compilers, args.trials + 2, rng):
            directory = path / lang
            ns, peak, _ = launch(launcher, cmd, directory)
            if name == "link" and subprocess.check_output([directory / "hello"]) != b"Hello, world!\n":
                raise ValueError("invalid link")
            if i >= 2:
                results[lang]["ns"].append(ns)
                results[lang]["peak_kib"].append(peak)
        record(name, 1, results)
