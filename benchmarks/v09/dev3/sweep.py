"""Run all seven implementations in randomized rounds, keeping every trial."""
import argparse
import json
import math
import os
from pathlib import Path
import random
import subprocess
import time

from prepare import (CONTROLS, GROUPS, HERE, PROFILES, RUNS, compile_checked,
                     inputs, start, systems)
from build import ROOT, digest
from disasm import capture
from measure import ORDER, SEED, ordered, verify
from run import metadata, version


def runtime_inputs():
    return {str(path.relative_to(ROOT)): digest(path)
            for path in (ROOT / "runtime").rglob("*") if path.is_file()}


def read_value(path):
    try:
        return int(path.read_text())
    except (OSError, ValueError):
        return None


def pilots(path, parameters, batch_ms):
    def execute(exe, reps):
        return list(map(int, subprocess.check_output([path / exe, *parameters, str(reps)],
                                                    cwd=path, timeout=30).split()))

    calls, size = execute("alloc", 1)
    elapsed = [execute("bench", 3)[0] for _ in range(2)]
    reps = min(5_000_000, max(1, round(3e6 * batch_ms / max(1, min(elapsed)))))
    return dict(reps=reps, allocations=calls, allocated_bytes=size, pilot_ns=elapsed,
                ns=[], cold_ns=[], peak_kib=[], wall_ns=[], counters=[])


def schedule(bins, trials, rng):
    langs = list(bins)
    return "".join(str(langs.index(lang)) for _, lang in ordered(langs, trials, rng))


def kernel(launcher, module, case, n, profile, bins, rng, args):
    name, which, _, category = case
    checksum = module.expected(which, n, SEED)
    parameters = list(map(str, (which, n, SEED, checksum)))
    results = {lang: pilots(path, parameters, args.batch_ms) for lang, path in bins.items()}
    langs = list(bins)
    order = schedule(bins, args.trials, rng)
    command = [launcher, order, *parameters]
    for lang, path in bins.items():
        command.extend([path, str(results[lang]["reps"])])
    lines = subprocess.check_output(command, stdin=subprocess.DEVNULL, timeout=300).splitlines()
    for index, output, usage in zip(order, lines[::2], lines[1::2], strict=True):
        sample = results[langs[int(index)]]
        elapsed, cold, *events = map(int, output.split())
        wall, peak = map(int, usage.split())
        sample["ns"].append(elapsed / sample["reps"])
        sample["cold_ns"].append(cold)
        sample["wall_ns"].append(wall)
        sample["peak_kib"].append(peak)
        if len(events) == 4:
            sample["counters"].append([x / sample["reps"] for x in events])
        elif len(events) == 1:
            sample["perf_status"] = events[0]
        else:
            raise ValueError(f"malformed counters for {name}")
    return dict(group=module.__name__, category=category, name=name, n=n, profile=profile,
                seed=SEED, checksum=checksum, order=order, results=results)


def reusable(data, source, jobs):
    """Only carry forward whole groups when all fourteen linked images match."""
    earlier = json.loads(source.read_text())
    # Normalize tuple/list and integer/string dictionary keys across JSON.
    new, old = json.loads(json.dumps(data["metadata"])), earlier["metadata"]
    if (earlier.get("reuse") or earlier["controls"] != data["controls"]
            or any(old[k] != new[k] for k in ("tools", "host", "libc", "governors", "order_seed", "seed"))
            or any(old["args"][k] != new["args"][k]
                   for k in ("cpus", "trials", "batch_ms", "controls", "cases"))
            or old["sources"]["benchmarks/v09/dev3/launch.c"] != new["sources"]["benchmarks/v09/dev3/launch.c"]):
        raise ValueError("reuse requires a complete first run with matching controls, launcher and settings")
    groups, rows = [], {}
    for profile, module, bins, cases in jobs:
        key = f"{profile}/{module.__name__}"
        if any(earlier["builds"][f"{key}/{lang}"][field] != data["builds"][f"{key}/{lang}"][field]
               for lang in bins for field in ("sha256", "alloc_sha256")):
            continue
        group_rows = [r for r in earlier["rows"] if f"{r['profile']}/{r['group']}" == key]
        if len(group_rows) != len(cases)*3:
            raise ValueError(f"missing previous measurements for {key}")
        groups.append(key)
        for row in group_rows:
            rows[profile, row["name"], row["n"]] = row
    data["reuse"] = dict(metadata=old, groups=groups, builds=earlier["builds"], checks=earlier["checks"])
    print("identical executable groups", groups, flush=True)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--id", required=True)
    parser.add_argument("--controls", required=True)
    parser.add_argument("--reuse", help="earlier first-run ID for byte-identical linked groups")
    parser.add_argument("--tep", default="target/release/tep")
    parser.add_argument("--trials", type=int, default=60)
    parser.add_argument("--batch-ms", type=float, default=.5)
    parser.add_argument("--cpus", nargs="+", type=int, default=sorted(os.sched_getaffinity(0)))
    parser.add_argument("--cases", nargs="+")
    args = parser.parse_args()
    if args.trials < 1 or not 0 < args.batch_ms or not math.isfinite(args.batch_ms):
        parser.error("use positive trials and batch duration")
    if args.cases and set(args.cases) - {c[0] for m in GROUPS for c in m.CASES}:
        parser.error("unknown workload")
    lock, dest = start(args)
    controls = RUNS / args.controls
    data = json.loads((controls / "controls.json").read_text())
    compiler = Path(args.tep).resolve()
    if version(compiler, "--version") != "tep 0.9.0-dev.3":
        parser.error("expected tep 0.9.0-dev.3")
    meta = metadata(dict(tep=compiler), args)
    meta["runtime_sources"] = runtime_inputs()
    prior = data["metadata"]
    if prior["inputs"] != inputs() or meta["tools"] != prior["tools"]:
        raise ValueError("kernel inputs or tools changed since preparation")
    data.update(metadata=meta, controls=prior, rows=[], machine={})
    launcher = dest / "launch"
    subprocess.run(["clang", "-O2", "-Wall", "-Wextra", "-Werror",
                    HERE / "launch.c", "-o", launcher], check=True)
    rng = random.Random(ORDER)
    started = time.monotonic()
    jobs = []
    for profile in PROFILES:
        for module in GROUPS:
            group = module.__name__
            cases = [c for c in module.CASES if not args.cases or c[0] in args.cases]
            if not cases:
                continue
            os.sched_setaffinity(0, args.cpus if module is systems else args.cpus[:1])
            key = f"{profile}/{group}"
            folder = f"{profile}-{group}"
            bins = {"tep": dest / folder / "tep"}
            for lang in CONTROLS:
                path = controls / folder / lang
                info = data["builds"][f"{key}/{lang}"]
                if digest(path / "bench") != info["sha256"] or digest(path / "alloc") != info["alloc_sha256"]:
                    raise ValueError(f"control modified in {path}")
                bins[lang] = path
            print("build and verify", key, flush=True)
            data["builds"][f"{key}/tep"] = compile_checked(dest, group, "tep", compiler, ROOT, profile)
            data["checks"][folder + "-candidate"] = verify(module, cases, {"tep": bins["tep"]}, 4)
            if group == "compute":
                for lang, path in bins.items():
                    data["machine"][f"{profile}/{lang}"] = capture(path / "bench")
            jobs.append((profile, module, bins, cases))
    # The compiler and embedded library are frozen in the executable. Only
    # changes to the runtime and shared benchmark inputs can affect this build.
    if (digest(compiler) != meta["compilers"]["tep"]["sha256"] or inputs() != prior["inputs"]
            or runtime_inputs() != meta["runtime_sources"]):
        raise RuntimeError("compiler or inputs changed during build")
    saved = reusable(data, RUNS / args.reuse / "raw.json", jobs) if args.reuse else {}
    print("candidate verified, beginning timing", flush=True)
    freq = Path(f"/sys/devices/system/cpu/cpu{args.cpus[0]}/cpufreq/scaling_cur_freq")
    temperatures = [path.parent / "temp" for path in Path("/sys/class/thermal").glob("thermal_zone*/type")
                    if path.read_text().strip() == "x86_pkg_temp"]
    for profile, module, bins, cases in jobs:
        os.sched_setaffinity(0, args.cpus if module is systems else args.cpus[:1])
        for case in cases:
            for scale in (1, 2, 4):
                n = case[2]*scale
                row = saved.get((profile, case[0], n))
                if row:
                    # Preserve the shuffled order of later rows for replay.
                    order = schedule(bins, args.trials, rng)
                    if row["order"] != order:
                        raise ValueError("prior run used a different trial schedule")
                    row["source_run"] = args.reuse
                else:
                    row = kernel(launcher, module, case, n, profile, bins, rng, args)
                    row.update(cpu_khz=read_value(freq), package_millic=[read_value(p) for p in temperatures],
                               load_1m=os.getloadavg()[0], elapsed_s=time.monotonic() - started)
                data["rows"].append(row)
                with (dest / "partial.jsonl").open("a") as file:
                    print(json.dumps(row, separators=(",", ":")), file=file)
            print(round(time.monotonic() - started, 1), len(data["rows"]), profile, case[0], flush=True)
    (dest / "raw.json").write_text(json.dumps(data, separators=(",", ":")))
    print(dest, data["checks"])


if __name__ == "__main__":
    main()
