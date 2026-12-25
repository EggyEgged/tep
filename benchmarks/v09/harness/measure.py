"""Trial scheduling, correctness checks and distribution-free median intervals."""
from contextlib import nullcontext
from math import comb
import random
import statistics as st
import subprocess

SEED = 913
ORDER = 90317


def stats(values):
    xs = sorted(values)
    count = len(xs)
    med = st.median(xs)

    def percentile(p):
        i = p * (count - 1)
        lo = int(i)
        return xs[lo] + (i - lo) * (xs[min(lo + 1, count - 1)] - xs[lo])

    # Two-sided sign interval, >=99% marginal coverage so a family of five
    # implementation medians is covered at >=95% by the union bound.
    tail, k = 0, 0
    while 200 * (tail + comb(count, k)) <= 2 ** count:
        tail += comb(count, k)
        k += 1
    ci = [xs[k - 1], xs[-k]] if k else None
    return dict(median=med, mean=st.mean(xs), min=xs[0], max=xs[-1],
                sd=st.stdev(xs) if count > 1 else None,
                mad=st.median(abs(x - med) for x in xs),
                iqr=percentile(.75) - percentile(.25), ci99=ci, p50=med,
                p95=percentile(.95), p99=percentile(.99), calls_s=1e9 / med if med else None)


def compare(results, others):
    if not (set(others) <= results.keys() and "tep" in results):
        return {"decision": "unavailable"}
    current = results["tep"]
    fastest = min(others, key=lambda lang: results[lang]["stats"]["median"])
    ratio = results[fastest]["stats"]["median"] / current["stats"]["median"]
    result = dict(fastest=fastest, ratio=ratio, decision="inconclusive")
    if any(len(results[x]["ns"]) < 20 for x in ["tep", *others]):
        return result
    low, high = current["stats"]["ci99"]
    # Bound the minimum of the competing population medians, including the
    # uncertainty in *which* compiler is faster. Do not select the best trial.
    lo = min(results[x]["stats"]["ci99"][0] for x in others) / high
    hi = min(results[x]["stats"]["ci99"][1] for x in others) / low
    result["interval"] = [lo, hi]
    if lo > 1:
        result["decision"] = "tep"
    elif hi < 1:
        result["decision"] = {"gcc": "C", "clang": "C", "rust": "Rust"}.get(fastest, fastest)
    return result


def finish(row):
    for value in row["results"].values():
        value["stats"] = stats(value["ns"])
    row["comparisons"] = {name: compare(row["results"], group) for name, group in
                          [("C", ["gcc", "clang"]), ("Rust", ["rust"]),
                           ("best", ["gcc", "clang", "rust"]), ("previous", ["tep08"])]}
    return row


def launch(launcher, cmd, cwd, stdin=None, expected=b""):
    with (stdin.open("rb") if stdin else nullcontext(subprocess.DEVNULL)) as f:
        proc = subprocess.run([launcher, *map(str, cmd)], cwd=cwd, stdin=f, capture_output=True,
                              timeout=120)
    if proc.returncode or expected is not None and proc.stdout != expected:
        raise RuntimeError((cmd, proc.returncode, proc.stdout[:300], proc.stderr[:1000]))
    ns, peak = map(int, proc.stderr.split())
    return ns, peak, proc.stdout


def ordered(languages, trials, rng):
    for index in range(trials):
        order = list(languages)
        rng.shuffle(order)
        for lang in order:
            yield index, lang


def verify(group, cases, bins, count):
    rng = random.Random(ORDER)
    for name, which, base, _ in cases:
        inputs = [(n, rng.randint(1, 65535)) for n in (0, 1, 2, 7, 31, base, base*2, base*4)]
        inputs += [(rng.randint(0, base*4), rng.randint(1, 65535)) for _ in range(count)]
        for n, seed in inputs:
            args = [which, n, seed, group.expected(which, n, seed), 1]
            for path in bins.values():
                subprocess.run([path / "alloc", *map(str, args)], cwd=path, check=True,
                               timeout=30, stdout=subprocess.DEVNULL)
    return len(cases) * (count + 8) * len(bins)


def kernel(launcher, group, case, n, profile, bins, rng, trials, batch_ms):
    name, which, _, category = case
    args = [which, n, SEED, group.expected(which, n, SEED)]
    results = {}
    for lang, path in bins.items():
        calls, size = map(int, subprocess.check_output(
            [path / "alloc", *map(str, args), "1"], cwd=path, timeout=30).split())
        # Independent calibration, outside the headline samples.
        pilot = [int(subprocess.check_output(
            [path / "bench", *map(str, args), "3"], cwd=path, timeout=30).split()[0])
                 for _ in range(2)]
        reps = min(5_000_000, max(1, round(3e6 * batch_ms / max(1, min(pilot)))))
        results[lang] = dict(reps=reps, allocations=calls, allocated_bytes=size,
                             ns=[], cold_ns=[], peak_kib=[], wall_ns=[], counters=[])
    for _, lang in ordered(bins, trials, rng):
        r = results[lang]
        reps = r["reps"]
        path = bins[lang]
        wall, peak, output = launch(launcher, [path / "bench", *args, reps], path, expected=None)
        ns, first, *events = map(int, output.split())
        r["ns"].append(ns / reps)
        r["cold_ns"].append(first)
        r["wall_ns"].append(wall)
        r["peak_kib"].append(peak)
        if len(events) == 4:
            r["counters"].append([x / reps for x in events])
        else:
            r["perf_status"] = events[0]
    return finish(dict(group=group.__name__, category=category, name=name, n=n,
                       profile=profile, seed=SEED, checksum=args[-1], results=results))
