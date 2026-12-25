"""Build and verify the six controls once before measuring a candidate."""
import argparse
import fcntl
import os
from pathlib import Path
import subprocess
import sys
import json

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "harness"))
import compute
import library
import systems
from build import BASE, ROOT, SUITE, build, digest
from measure import verify
from run import metadata, version

DEV1 = "dc2dc0ab5a8f0ffa6a28225b235168853105e698"
GROUPS = (compute, library, systems)
PROFILES = ("portable", "native")
RUNS = ROOT / "target/v09/runs"
CONTROLS = ("tep08", "dev1", "dev2", "clang", "gcc", "rust")


def start(args):
    RUNS.mkdir(parents=True, exist_ok=True)
    lock = (RUNS.parent / ".timing").open("a")
    fcntl.flock(lock, fcntl.LOCK_EX)
    if not args.id or Path(args.id).name != args.id:
        raise ValueError("Use a fresh directory name as the run ID")
    dest = RUNS / args.id
    dest.mkdir()
    os.environ.update(XDG_CACHE_HOME=str(dest / "cache"), TEP_HOME=str(dest / "home"))
    return lock, dest


def inputs():
    # The exact same kernels, observer, oracles and flags must be used by both stages.
    files = [SUITE / "harness" / f for f in ("build.py", "measure.py", "driver.c")]
    for module in GROUPS:
        files.append(Path(module.__file__))
        for lang, ext in (("c", "c"), ("tep", "tep"), ("rust", "rs")):
            files.append(SUITE / lang / f"{module.__name__}.{ext}")
    return {str(path.relative_to(ROOT)): digest(path) for path in files}


def check_tree(root, revision):
    entries = version("git", "-C", ROOT, "ls-tree", "-r", revision,
                      "compiler", "tools/tep", "library", "runtime").splitlines()
    paths = [line.split("\t", 1)[1] for line in entries]
    hashes = subprocess.check_output(["git", "hash-object", "--stdin-paths"], cwd=root,
                                     input="\n".join(str(root / name) for name in paths) + "\n", text=True).splitlines()
    for name, actual, line in zip(paths, hashes, entries, strict=True):
        if actual != line.split()[2]:
            raise ValueError(f"reference mismatch at {revision} {name}")


def compile_checked(dest, group, lang, compiler, root, profile):
    work = dest / f"{profile}-{group}" / lang
    info = build(work, group, lang, compiler, root, profile)
    info["alloc_sha256"] = digest(work / "alloc")
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--id", required=True)
    parser.add_argument("--cpus", nargs="+", type=int, default=sorted(os.sched_getaffinity(0)))
    parser.add_argument("--baseline", default="target/v09/baseline/release/tep")
    parser.add_argument("--dev1", default="target/dev2/tep1")
    parser.add_argument("--snapshot", default="target/dev3/dev2")
    args = parser.parse_args()
    lock, dest = start(args)
    roots = dict(tep08=ROOT / "target/v09/reference", dev1=ROOT / "target/dev2/reference",
                 dev2=Path(args.snapshot).resolve())
    check_tree(roots["tep08"], BASE)
    check_tree(roots["dev1"], DEV1)
    manifest = roots["dev2"].with_suffix(".sha256")
    subprocess.run(["sha256sum", "--check", "--quiet", manifest], cwd=roots["dev2"], check=True)
    compilers = dict(tep08=Path(args.baseline).resolve(), dev1=Path(args.dev1).resolve(),
                     dev2=roots["dev2"] / "tep")
    for path, tag in zip(compilers.values(), ("0.8.0-dev.1", "0.9.0-dev.1", "0.9.0-dev.2"), strict=True):
        if version(path, "--version") != f"tep {tag}":
            raise ValueError(f"expected tep {tag} in {path}")
    meta = metadata(compilers, args)
    # The active tree may change during control builds. Only the archived compiler
    # binaries, their matching runtimes and shared kernel inputs are relevant.
    del meta["product_sources_sha256"], meta["sources"]
    meta.update(dev1=DEV1, dev2_manifest=digest(manifest), inputs=inputs())
    data = dict(metadata=meta, builds={}, checks={})
    for profile in PROFILES:
        for module in GROUPS:
            group = module.__name__
            os.sched_setaffinity(0, args.cpus if module is systems else args.cpus[:1])
            for lang in CONTROLS:
                key = f"{profile}/{group}/{lang}"
                print(key, flush=True)
                data["builds"][key] = compile_checked(dest, group, lang, compilers.get(lang),
                                                       roots.get(lang), profile)
            bins = {lang: dest / f"{profile}-{group}" / lang for lang in CONTROLS}
            data["checks"][f"{profile}-{group}"] = verify(module, module.CASES, bins, 4)
    if inputs() != meta["inputs"]:
        raise RuntimeError("kernel inputs changed during control preparation")
    (dest / "controls.json").write_text(json.dumps(data, indent=2))
    print(dest, data["checks"])


if __name__ == "__main__":
    main()
