"""Linux x86-64 dev executable check and isolated GlobalDCE process measurements."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "benchmarks/v09/harness"))
from measure import launch, ordered, stats

CC = ["clang", "-target", "x86_64-pc-linux-gnu"]
OBJECT = CC + ["-x", "ir", "-ffunction-sections", "-fdata-sections", "-fPIC", "-O0", "-c"]
OPT = ["opt", "-passes=globaldce", "module.ll", "-o", "live.bc"]
LINK = ["runtime.o", "-pthread", "-lm", "-ldl", "-o"]
TIMED = ("hello", "two", "many", "recursive", "dead")
EXTRA = {
    "two": """fn bump(x: i32) -> i32:
    return x + 1

fn main():
    let value = bump(41)
    print(value)
""",
    "many": """fn zed(x: i32) -> i32:
    return x * 2

fn ab(x: i32) -> i32:
    if x == 0:
        return 1
    return zed(x)

fn main():
    let x = ab(20) + ab(1)
    print(x)
""",
    "recursive": """fn times(a: i32, n: i32) -> i32:
    if n == 0:
        return 0
    return times(a, n - 1) + a

fn main():
    print(times(7, 6))
""",
    "dead": """fn unused() -> i32:
    return 88

fn main():
    print(42)
""",
    "cycle": """fn loopa() -> i32:
    return loopb()

fn loopb() -> i32:
    return loopa()

fn main():
    print(42)
""",
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check(driver, root, name):
    # The CLI omits DWARF from --emit ir. Capture the real dev inputs instead.
    src = root / f"{name}.tep"
    if name in EXTRA:
        src.write_text(EXTRA[name])
    else:
        shutil.copy(ROOT / "examples" / src.name, src)
    env = dict(os.environ, TEP_HOME=str(root / "home"), XDG_CACHE_HOME=str(root / "cache"),
               DCE=str(root), TEP_CLANG=str(root / "clang"), PATH=f"{root}:{os.environ['PATH']}")
    for tool in ("opt", "clang"):
        wrapper = root / tool
        wrapper.write_text('''#!/bin/sh
set -eu
for arg in "$@"; do
  case "$arg" in
    */module.ll|*/runtime.o|*/module.o)
      if test -f "$arg"; then cp "$arg" "$DCE/"; fi ;;
    */live.bc) touch "$DCE/used_opt" ;;
  esac
done
exec "''' + shutil.which(tool) + '''" "$@"
''')
        wrapper.chmod(0o755)
    subprocess.run([driver, "build", src, "-o", "selected"], cwd=root, check=True, env=env)
    direct = not (root / "used_opt").exists()
    if direct != (name not in {"dead", "cycle", "closures", "functions"}):
        raise RuntimeError((name, "unexpected GlobalDCE decision"))
    if b"!llvm.dbg.cu" not in (root / "module.ll").read_bytes():
        raise RuntimeError((name, "missing debug input"))

    def run(args):
        return subprocess.run(args, cwd=root, capture_output=True, check=True, timeout=30)

    run(OPT)
    outputs = {}
    for variant, source in [("pruned", "live.bc"), ("direct", "module.ll")]:
        obj = variant + ".o"
        run(OBJECT + [source, "-o", obj])
        run(CC + ["-Wl,--gc-sections", obj, *LINK, variant])
        proc = run([root / variant])
        outputs[variant] = {"stdout": proc.stdout.decode(), "stderr": proc.stderr.decode()}
    if outputs["pruned"] != outputs["direct"]:
        raise RuntimeError((name, "behavior changed"))
    findings = {}
    for variant in ("pruned", "direct", "selected"):
        for key, path in [("linked", variant), ("obj", "module.o" if variant == "selected"
                                                else variant + ".o")]:
            row = {"bytes": digest(root / path)}
            for label, tool in [("text", ["llvm-objdump", "-d"]),
                                ("lines", ["llvm-dwarfdump", "--debug-line"]),
                                ("info", ["llvm-dwarfdump", "--debug-info"])]:
                body = run(tool + [path]).stdout.lstrip(b"\n").split(b"\n", 1)[1]
                row[label] = hashlib.sha256(body).hexdigest()
            verify = subprocess.run(["llvm-dwarfdump", "--verify", path], cwd=root,
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            row["verified"] = verify.returncode == 0
            if verify.returncode:
                row["errors"] = [s for s in verify.stdout.splitlines() if s.startswith("error:")]
                if variant != "direct" or direct:
                    raise RuntimeError((name, verify.stdout))
            findings.setdefault(variant, {})[key] = row
    if findings["pruned"] != findings["selected"] or direct and findings["pruned"] != findings["direct"]:
        raise RuntimeError((name, "pruned and selected artifacts differ"))
    return dict(used_opt=not direct, hashes=findings, execution=outputs, source_sha256=digest(src))


def measure(root, rng, launcher, count):
    trials = {k: [] for k in ["dce", "pruned", "direct", "combined"]}
    for i, variant in ordered(["pruned", "direct"], count + 2, rng):
        before = variant == "pruned"
        if before:
            dce, r0, _ = launch(launcher, OPT, root)
        source = "live.bc" if before else "module.ll"
        ns, rss, _ = launch(launcher, OBJECT + [source, "-o", "trial.o"], root)
        if digest(root / "trial.o") != digest(root / (variant + ".o")):
            raise RuntimeError((root.name, i, variant, "object changed"))
        if i >= 2:
            if before:
                trials["dce"].append((dce, r0))
                trials["combined"].append((dce + ns, max(r0, rss)))
            trials[variant].append((ns, rss))
    return {k: dict(stats=stats([ns for ns, _ in v]), raw=v) for k, v in trials.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("driver", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("--trials", type=int, default=20)
    parser.add_argument("--cpu", type=int, default=4)
    args = parser.parse_args()
    os.sched_setaffinity(0, {args.cpu})
    rng = random.Random(73595)
    checks, rows = {}, {}
    with TemporaryDirectory() as tmp:
        launcher = Path(tmp) / "launch"
        subprocess.run(["gcc", "-O2", ROOT / "benchmarks/v09/harness/launch.c",
                        "-o", launcher], check=True)
        for name in [*TIMED, "cycle", "add", "checked", "generic", "match_expr", "functions", "closures"]:
            root = Path(tmp) / name
            root.mkdir()
            checks[name] = check(args.driver.resolve(), root, name)
            if name in TIMED:
                rows[name] = measure(root, rng, launcher, args.trials)
                print(name, {k: round(v["stats"]["median"]/1e6, 3) for k, v in rows[name].items()})
    with gzip.open(args.dest, "xt") as fp:
        json.dump(dict(cpu=args.cpu, seed=73595, warmup=2, cc=OBJECT, opt=OPT, link=LINK,
                       driver_sha256=digest(args.driver), checks=checks, rows=rows), fp, indent=2)


if __name__ == "__main__":
    main()
