"""Recheck the seven dev.2 latency targets with the same fixtures and phase API."""
import argparse
from collections import defaultdict
import fcntl
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import shlex
import subprocess as sp
import sys
from tempfile import TemporaryDirectory

SUITE = Path(__file__).resolve().parents[1]
ROOT = SUITE.parents[1]
sys.path[:0] = [str(SUITE / d) for d in ("dev2", "harness", "datasets")]
from competition import observe, project_files, write_sources
from competition_sources import sources
from editor import lsp, repl
from generate import wide
from measure import ORDER, ordered, stats


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def measure(options, tmp):
    os.sched_setaffinity(0, {options.cpu})
    os.environ.update(TEP_HOME=str(tmp / "home"), XDG_CACHE_HOME=str(tmp / "cache"), LC_ALL="C")
    for name in ("TEP_CLANG", "TEP_THREADS", "TEP_PROFILE"):
        os.environ.pop(name, None)
    drivers = {"dev2": options.baseline.resolve(), "dev3": options.candidate.resolve()}
    probes = {"dev2": options.baseline_probe.resolve(), "dev3": options.candidate_probe.resolve()}

    def signatures():
        return {version: dict(compiler=digest(driver), probe=digest(probes[version]))
                for version, driver in drivers.items()}

    before = signatures()
    launcher = tmp / "launch"
    sp.run(["cc", "-std=c17", "-O2", SUITE / "dev2/competition_launch.c", "-o", launcher], check=True)
    records = tmp / "wide.tep"
    records.write_text(wide(1024))
    for tep in drivers.values():
        if sp.check_output([tep, "run", "--release", records], cwd=tmp) != b"523776\n":
            raise ValueError("wrong record checksum")
    document = tmp / "editor/main.tep"
    document.parent.mkdir()
    document.write_text("fn main():\n    let value: i32 = 42\n    print(value)\n")
    rows = defaultdict(lambda: defaultdict(lambda: defaultdict(list)))
    rng = random.Random(ORDER)
    warmup = 2

    def save(metric, **sample):
        if i >= warmup:
            for field, value in sample.items():
                rows[metric][version][field].append(value)

    for i, version in ordered(drivers, options.trials + warmup, rng):
        tep = drivers[version]
        measurements = sp.check_output([probes[version], records, "check", "ownership"], text=True)
        for line in measurements.splitlines():
            name, ns, count = line.split()
            save(name, ns=int(ns) / int(count))
        save("diagnostic", ns=lsp(tep, document))
        save("expression", ns=repl(tep, document.parent))
        for case, edits in [("hello", ("fresh", "unchanged")), ("arithmetic", ("initial", "private"))]:
            path = tmp / f"{case}-{i}-{version}"
            path.mkdir()
            for edit in edits:
                files, answer = sources(case, "tep", 1, (edit,))
                write_sources(path, files)
                write_sources(path, project_files(case, "tep", 1, files, False))
                sample = observe(launcher, [tep, "build", "--offline", "-o", "trial"], path)
                product = path / "trial"
                if sp.check_output([product], cwd=path) != answer:
                    raise ValueError((version, case, edit, "incorrect output"))
                save(edit, binary_bytes=product.stat().st_size, **sample)
        if not options.project_only:
            # The historical 45.88 ms target used a file build, whereas the
            # private edit and unchanged comparisons used manifest projects.
            path = tmp / f"direct-{i}-{version}"
            path.mkdir()
            files, answer = sources("hello", "tep", 1)
            write_sources(path, files)
            sample = observe(launcher, [tep, "build", "src/main.tep", "-o", "trial"], path)
            product = path / "trial"
            if sp.check_output([product], cwd=path) != answer:
                raise ValueError((version, "direct", "incorrect output"))
            save("direct", binary_bytes=product.stat().st_size, **sample)
    helper = None
    if options.helper:
        # Separate workflow timing includes shell launch, a fresh output
        # directory and execution to give the skill helper observable stdout.
        script = tmp / "build-and-run.sh"
        script.write_text('set -eu\noutput=$(mktemp -d "$PWD/work.XXXXXXXX")/hello\n'
                          '"$1" build "$2" -o "$output"\nexec "$output"\n')
        commands = [shlex.join(["bash", str(script), str(driver), str(ROOT / "examples/hello.tep")])
                    for driver in drivers.values()]
        helper = json.loads(sp.check_output([
            sys.executable, options.helper.resolve(), "--baseline", commands[0],
            "--candidate", commands[1], "--warmup", str(warmup), "--runs", str(options.trials),
            "--check-output", "--json"], cwd=tmp))
        if helper["candidate"]["stdout_sha256"] != sha256(b"Hello, world!\n").hexdigest():
            raise ValueError("wrong helper stdout")
        print("Build and run speedup", helper["speedup_median"], helper["speedup_ci95"])
    if before != signatures():
        raise ValueError("driver or phase probe changed during timing")
    expected = {"check", "ownership", "diagnostic", "expression",
                "fresh", "unchanged", "initial", "private"}
    if not options.project_only:
        expected.add("direct")
    if set(rows) != expected:
        raise ValueError("missing result")
    for metric, variants in rows.items():
        for version, row in variants.items():
            if len(row["ns"]) != options.trials:
                raise ValueError("incomplete block")
            row["stats"] = stats(row["ns"])
            print(metric, version, *(round(x / 1e6, 4) for x in [
                row["stats"]["median"], *(row["stats"]["ci99"] or [])]))
    return dict(rows=rows, sha256=before, cpu=options.cpu, warmup=warmup,
                order_seed=ORDER, helper=helper)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--cpu", type=int, default=4)
    cli.add_argument("--baseline", type=Path, default=ROOT / "target/dev3/dev2/tep")
    cli.add_argument("--candidate", type=Path, default=ROOT / "target/release/tep")
    cli.add_argument("--baseline-probe", type=Path, default=ROOT / "target/dev2/probes/target/release/probe")
    cli.add_argument("--candidate-probe", type=Path, default=ROOT / "target/dev3/backend/probe/target/release/probe")
    cli.add_argument("--rebuild-probe", type=Path,
                     help="Build the candidate probe in this dedicated directory before timing")
    cli.add_argument("--helper", type=Path, help="Optional path to optimize/scripts/bench_compare.py")
    cli.add_argument("--project-only", action="store_true", help="Skip the standalone hello build")
    cli.add_argument("--trials", type=int, default=60)
    cli.add_argument("--out", type=Path, required=True)
    args = cli.parse_args()
    if args.out.exists() or args.trials < 1:
        cli.error("choose a fresh output path and a positive number of trials")
    with (ROOT / "target/v09/.timing").open("a") as lock, TemporaryDirectory() as lab:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if args.rebuild_probe:
            from phases import build_probe
            args.candidate_probe = build_probe(ROOT, args.rebuild_probe.resolve())
        results = measure(args, Path(lab))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_bytes(gzip.compress(json.dumps(results).encode(), mtime=0))
