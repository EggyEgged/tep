#!/usr/bin/env python3
"""Re-run the immutable phase, edit and interaction contracts for all three tep versions."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess as sp
import sys
from tempfile import TemporaryDirectory

from competition_sources import ROOT, SUITE, scale
from competition import TEP
sys.path.insert(0, str(SUITE / "datasets"))
import editor
from generate import wide
from measure import launch, ordered, ORDER
from semantics import fixture

LAB = ROOT / "target/dev2"
PROBES = {"tep08": ROOT / "target/v09/probes/tep08/target/release",
          "tep1": LAB, "tep": LAB / "probes/target/release"}


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def measure(args, tmp):
    launcher = tmp / "launch"
    sp.run(["cc", "-O2", SUITE / "harness/launch.c", "-o", launcher], check=True)
    os.environ.update(TEP_HOME=str(tmp / "home"), XDG_CACHE_HOME=str(tmp / "cache"))
    for key in ("TEP_THREADS", "TEP_PROFILE"):
        os.environ.pop(key, None)
    os.sched_setaffinity(0, args.cpus[:1])
    drivers = TEP if args.suite == "history" else (
        {k: LAB / k for k in ("control", "instrumented")} if args.suite == "profile"
        else {"tep": TEP["tep"]})
    rows, traces = {}, {}
    hashes = {k: digest(path) for k, path in drivers.items()}
    rng = random.Random(ORDER)
    warmup = 2

    def trials(group):
        for i, lang in ordered(group, warmup + args.trials, rng):
            yield i - warmup, lang

    def save(boundary, case, metric, n, lang, ns, rss=None, size=None):
        if i < 0:
            return
        row = rows.setdefault((case, metric, n, lang), dict(
            workload=case, metric=metric, boundary=boundary, n=n, compiler=lang, ns=[]))
        row["ns"].append(ns)
        if rss is not None:
            row.setdefault("peak_kib", []).append(rss)
        if size is not None:
            row.setdefault("binary_bytes", []).append(size)

    if args.suite == "history":
        for n in (256, 512, 1024, 32):
            source = tmp / "fixture.tep"
            specialized = n == 32
            source.write_text(fixture(n) if specialized else wide(n))
            want = n * (n+1) * 7 // 2 if specialized else n * (n-1) // 2
            probe = "semantic" if specialized else "probe"
            phases = [str(n)] if specialized else ["lex", "parse", "resolve", "check", "ownership", "llvm"]
            for lang, tep in drivers.items():
                if sp.check_output([tep, "run", source, "--release"], cwd=tmp) != f"{want}\n".encode():
                    raise RuntimeError(f"wrong checksum {lang} n={n}")
            for i, lang in trials(drivers):
                cmd = [PROBES[lang] / probe, source, *phases]
                for line in sp.check_output(cmd, text=True, timeout=60).splitlines():
                    label, elapsed, reps = line.split()
                    count = n * 32 if label in ("unification", "trait_queries") else n
                    save("phase", "instances" if specialized else "records", label, count,
                         lang, int(elapsed) / int(reps))
            print("Phases", n, flush=True)
        for i, lang in trials(drivers):
            directory = tmp / f"{lang}-{i}"
            directory.mkdir()
            src, out = directory / "hello.tep", directory / "hello"
            src.write_bytes((ROOT / "examples/hello.tep").read_bytes())
            for label in ("fresh", "unchanged", "edit"):
                if label == "edit":
                    src.write_text(src.read_text().replace("world", "edit"))
                ns, rss, _ = launch(launcher, [drivers[lang], "build", src, "--release", "-o", out], directory)
                want = b"Hello, edit!\n" if label == "edit" else b"Hello, world!\n"
                if sp.check_output([out]) != want:
                    raise RuntimeError("incorrect executable")
                save("release file", "hello.tep", label, 1, lang, ns, rss, out.stat().st_size)
        source = tmp / "docs/main.tep"
        source.parent.mkdir()
        for n in (0, 512, 8192):
            prefix = scale("tep", n)[0].split("fn main():")[0]
            source.write_text(prefix + "fn main():\n    let value: i32 = 42\n    print(value)\n")
            for i, lang in trials(drivers):
                save("session", "editor", "diagnostic", n, lang, editor.lsp(drivers[lang], source))
                if not n:
                    save("session", "repl", "expression", 1, lang, editor.repl(drivers[lang], source.parent))
            print("Sessions", n, flush=True)
    elif args.suite == "scaling":
        if len(args.cpus) != len(set(args.cpus)):
            raise ValueError("duplicate CPU")
        path = tmp / "parallel.tep"
        path.write_text(scale("tep", args.steps)[0])
        os.sched_setaffinity(0, args.cpus)
        # Same allowed CPUs for every setting. Only the body scheduler changes.
        settings = sorted({1, 2, 4, 8, len(args.cpus)}) + ["auto"]
        for i, workers in trials(settings):
            if workers == "auto":
                os.environ.pop("TEP_THREADS", None)
            else:
                os.environ["TEP_THREADS"] = str(workers)
            ns, rss, _ = launch(launcher, [drivers["tep"], "check", path], tmp)
            save("workers", "scale", "check", args.steps, str(workers), ns, rss)
    elif args.suite == "profile":
        trace = tmp / "profile.json"
        os.environ["TEP_PROFILE"] = str(trace)
        main = tmp / "main.tep"
        main.write_text("fn main():\n    let value: i32 = 42\n    print(value)\n")
        records = tmp / "wide.tep"
        records.write_text(wide(1024))
        for i, lang in trials(drivers):
            src, dest = tmp / f"{lang}{i}.tep", tmp / f"{lang}{i}"
            src.write_bytes((ROOT / "examples/hello.tep").read_bytes())
            for action in ("small", "wide", "fresh", "unchanged", "comment", "edit"):
                if action == "comment":
                    src.write_text(src.read_text() + "# note\n")
                if action == "edit":
                    src.write_text(src.read_text().replace("world", "edit"))
                if action in ("small", "wide"):
                    command = ["check", src if action == "small" else records]
                else:
                    command = ["build", src, "-o", dest]
                trace.unlink(missing_ok=True)
                ns, rss, _ = launch(launcher, [drivers[lang], *command], tmp)
                if command[0] == "build":
                    expected = b"Hello, edit!\n" if action == "edit" else b"Hello, world!\n"
                    if sp.check_output([dest]) != expected:
                        raise RuntimeError("incorrect profile output")
                save("overhead", "profile", action, 1, lang, ns, rss)
                if lang == "instrumented" and i >= 0:
                    sample = json.loads(trace.read_text())
                    sample["external_ns"] = ns
                    traces.setdefault(action, []).append(sample)
        for name, fn, arg in [("editor", editor.lsp, main), ("repl", editor.repl, tmp)]:
            for _ in range(5):
                trace.unlink(missing_ok=True)
                fn(drivers["instrumented"], arg)
                traces.setdefault(name, []).append(json.loads(trace.read_text()))
    for k, path in drivers.items():
        if hashes[k] != digest(path):
            raise ValueError(f"changed tool {path}")
    for (case, metric, n, lang), row in rows.items():
        if len(row["ns"]) != args.trials:
            raise ValueError("incomplete sample")
        print(case, metric, n, lang, round(median(row["ns"]) * 1e-6, 4))
    return dict(rows=list(rows.values()), profiles=traces, sha256=hashes, cpus=args.cpus,
                order_seed=ORDER, warmups=warmup)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("suite", choices=("history", "scaling", "profile"))
    cli.add_argument("--trials", type=int, default=20)
    cli.add_argument("--cpus", type=int, nargs="+", required=True)
    cli.add_argument("--steps", type=int, default=32768)
    cli.add_argument("--out", type=Path, required=True)
    opts = cli.parse_args()
    if opts.trials < 1 or opts.out.exists():
        cli.error("choose at least one trial and a fresh file")
    with TemporaryDirectory() as tmp:
        data = measure(opts, Path(tmp))
    with opts.out.open("x") as stream:
        json.dump(data, stream)
