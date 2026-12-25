#!/usr/bin/env python3
"""Run the tep performance matrix on Linux. Results are immutable per run ID."""
import argparse
from datetime import datetime, timezone
import fcntl
from hashlib import sha256
import importlib
import json
import os
from pathlib import Path
import platform
import random
import subprocess
import sys

from build import BASE, HERE, SUITE, ROOT, build, digest, sizes
from measure import SEED, ORDER, finish, kernel, launch, ordered, verify


def version(*cmd):
    return subprocess.check_output(cmd, text=True).strip()


def metadata(compilers, args):
    cpu = Path("/proc/cpuinfo").read_text().split("\n\n")[0]
    files = [p for p in SUITE.rglob("*") if p.suffix in (".py", ".rs", ".c", ".tep", ".mjs")]
    product = sha256()
    for directory in ("compiler", "tools/tep", "library", "runtime", "examples/apps"):
        for name in sorted(subprocess.check_output(
                ["git", "-C", ROOT, "ls-files", "--cached", "--others", "--exclude-standard",
                 directory], text=True).splitlines()):
            path = ROOT / name
            if path.is_file() and path.suffix in (".tep", ".rs", ".c", ".h", ".inc", ".toml"):
                product.update(f"{name} {digest(path)}\n".encode())
    governors = {}
    for index in args.cpus:
        path = Path(f"/sys/devices/system/cpu/cpu{index}/cpufreq/scaling_governor")
        governors[index] = path.read_text().strip() if path.exists() else None
    return dict(product_sources_sha256=product.hexdigest(), governors=governors,
                topology=version("lscpu", "-e=CPU,CORE,SOCKET,MAXMHZ"),
                utc=datetime.now(timezone.utc).isoformat(), host=platform.platform(),
                python=sys.version, libc=platform.libc_ver(), cpu=cpu, baseline=BASE,
                head=version("git", "-C", ROOT, "rev-parse", "HEAD"),
                sources={str(p.relative_to(ROOT)): digest(p) for p in sorted(files)},
                tools={name: version(name, "--version").splitlines()[0]
                       for name in ("clang", "gcc", "rustc", "ld", "opt", "node")},
                compilers={k: dict(version=version(v, "version", "--verbose"), sha256=digest(v))
                           for k, v in compilers.items()}, args=vars(args), order_seed=ORDER,
                flags="CLOCK_MONOTONIC, 2 warmups, separate allocation census", seed=SEED)


def applications(launcher, path, compilers, profile, rng, args, data):
    import apps
    if profile not in ("portable", "native"):
        raise ValueError("application profiles are portable or native")
    path.mkdir()
    context = dict(sizes=args.sizes, source_roots={"tep": ROOT, "tep08": Path(args.reference).resolve()})
    for name, n, programs, expected in apps.prepare(ROOT, path, compilers, profile == "native", **context):
        results = {}
        for lang, (cmd, cwd, *stdin) in programs.items():
            results[lang] = dict(ns=[], peak_kib=[], **sizes(Path(cmd[0])))
        for i, lang in ordered(programs, args.trials + 2, rng):
            cmd, cwd, *stdin = programs[lang]
            ns, peak, _ = launch(launcher, cmd, cwd, *stdin, expected=expected)
            if i >= 2:
                results[lang]["ns"].append(ns)
                results[lang]["peak_kib"].append(peak)
        data["rows"].append(finish(dict(group="apps", category="D", name=name, n=n,
                                        profile=profile, results=results)))

    for name, n, results in apps.services(ROOT, path, compilers, profile == "native",
                                          args.trials, rng, **context):
        data["rows"].append(finish(dict(group="apps", category="D", name=name, n=n,
                                        profile=profile, results=results)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--id", required=True)
    parser.add_argument("--baseline", default="target/v09/baseline/release/tep")
    parser.add_argument("--reference", default="target/v09/reference")
    parser.add_argument("--tep", default="target/release/tep")
    parser.add_argument("--groups", nargs="+", default=["compute", "library", "systems"],
                        choices=["compute", "library", "systems", "apps", "compiler", "editor", "deployment", "semantics"])
    parser.add_argument("--profiles", nargs="+", default=["portable"],
                        choices=["portable", "native", "o2", "lto", "static", "pgo"])
    parser.add_argument("--cases", nargs="+")
    parser.add_argument("--sizes", nargs="+", type=int, choices=[1, 2, 4], default=[1, 2, 4])
    parser.add_argument("--cpus", nargs="+", type=int, default=sorted(os.sched_getaffinity(0)))
    parser.add_argument("--trials", type=int, default=20)
    parser.add_argument("--batch-ms", type=float, default=5)
    parser.add_argument("--fuzz", type=int, default=4)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    if (not args.id or Path(args.id).name != args.id or args.trials < 1 or
            args.batch_ms <= 0 or args.fuzz < 0):
        parser.error("invalid run name, trials, batch or fuzz count")
    if (set(args.groups) & {"compiler", "editor", "deployment", "semantics"} and args.profiles != ["portable"]) or (
            set(args.groups) & {"compiler", "apps", "editor", "deployment", "semantics"} and (args.cases or args.verify_only)):
        parser.error("use compiler with portable, and subset or verify-only with kernels")
    if args.cases:
        known = {row[0] for g in args.groups for row in importlib.import_module(g).CASES}
        if set(args.cases) - known:
            parser.error(f"unknown cases: {sorted(set(args.cases) - known)}")
    base = ROOT / "target/v09"
    base.mkdir(exist_ok=True, parents=True)
    lock = (base / ".timing").open("w")
    fcntl.flock(lock, fcntl.LOCK_EX)
    dest = base / "runs" / args.id
    dest.mkdir(parents=True)
    compilers = dict(tep=Path(args.tep).resolve(), tep08=Path(args.baseline).resolve())
    reference = Path(args.reference).resolve()
    if not version(compilers["tep08"], "version").startswith("tep 0.8.0-dev.1"):
        parser.error("baseline must be tep 0.8.0-dev.1")
    for name in version("git", "-C", ROOT, "ls-tree", "-r", "--name-only", BASE,
                        "runtime", "library", "compiler").splitlines():
        if (reference / name).read_bytes() != subprocess.check_output(
                ["git", "-C", ROOT, "show", f"{BASE}:{name}"]):
            parser.error(f"reference mismatch: {name}")
    os.environ["XDG_CACHE_HOME"] = str(dest / "cache")
    launcher = dest / "launch"
    subprocess.run(["clang", "-O2", HERE / "launch.c", "-o", launcher], check=True)
    rng = random.Random(ORDER)
    data = dict(metadata=metadata(compilers, args), builds={}, checks={}, rows=[])
    for profile in args.profiles:
        for group in args.groups:
            path = dest / f"{profile}-{group}"
            print(profile, group, flush=True)
            os.sched_setaffinity(0, args.cpus if group in ("systems", "apps") else args.cpus[:1])
            if group == "semantics":
                from semantics import run_semantics
                run_semantics(path, compilers, reference, rng, args, data)
            elif group == "compiler":
                from toolchain import run_compiler
                run_compiler(launcher, path, compilers, reference, rng, args, data)
            elif group == "editor":
                from editor import run_editor
                run_editor(launcher, path, compilers, rng, args, data)
            elif group == "deployment":
                from deployment import run_deployment
                run_deployment(launcher, path, compilers, rng, args, data)
            elif group == "apps":
                applications(launcher, path, compilers, profile, rng, args, data)
            else:
                module = importlib.import_module(group)
                cases = [case for case in module.CASES if not args.cases or case[0] in args.cases]
                if not cases:
                    continue
                training = [(i, n, 211, module.expected(i, n, 211), 5) for _, i, n, _ in cases]
                bins = {lang: path / lang for lang in [*compilers, "clang", "gcc", "rust"]}
                for lang, work in bins.items():
                    key = f"{profile}/{group}/{lang}"
                    data["builds"][key] = build(work, group, lang, compilers.get(lang),
                                                reference if lang == "tep08" else ROOT,
                                                profile, training)
                data["checks"][path.name] = verify(module, cases, bins, args.fuzz)
                if args.verify_only:
                    continue
                for case in cases:
                    for scale in args.sizes:
                        row = kernel(launcher, module, case, case[2]*scale, profile, bins,
                                     rng, args.trials, args.batch_ms)
                        data["rows"].append(row)
                        if scale == args.sizes[-1]:
                            (dest / "partial.json").write_text(json.dumps(data))
                        print(row["name"], row["n"], row["comparisons"]["best"]["decision"],
                              flush=True)
            (dest / "partial.json").write_text(json.dumps(data))
    result = dest / "raw.json"
    result.write_text(json.dumps(data, separators=(",", ":")) + "\n")
    print(result, data["checks"], flush=True)


if __name__ == "__main__":
    main()
