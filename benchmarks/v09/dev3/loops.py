"""Run the Linux x86-64 range-loop oracle against two real compilers and a Python model."""
import argparse
from collections import Counter
import fcntl
from hashlib import sha256
import json
from pathlib import Path
import random
import re
import resource
import signal
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MAX = 2**64 - 1
SEED = 90317


class Panic(Exception):
    pass


def cases():
    for mode in range(13):
        for start, stop in [(0, 0), (6, 2), (0, 1), (1, 8), (2, 4),
                            (0, 5), (3, 20), (MAX - 4, MAX), (MAX, MAX)]:
            yield mode, start, stop, max(0, stop - start), 7, 0
        for fail_at in [1, 2, 3]:
            yield mode, 0, 12, 1, 0, fail_at
    # Cross the last representable product, including wrap of an unused update.
    for k in (3, 5, 7):
        for tail in (1, 2):
            yield {3: 0, 5: 3, 7: 11}[k], MAX // k - 3, MAX // k + tail, 10, 0, 0
    yield 0, 0, 5, 5, MAX - 4, 0
    yield 3, 1, 5, 5, MAX, 0
    yield 10, 0, 6, 6, MAX - 3, 0
    yield 12, 0, 1, MAX, 0, 0
    yield 12, 0, 16385, 16385, 0, 0
    rng = random.Random(SEED)
    for _ in range(256):
        start = rng.choice([0, 1, 3, rng.randrange(100), MAX // 3, MAX - 8])
        count = rng.choice([0, 1, 3, 7, 15, 16, 17, 31, 32, 33, rng.randrange(1024)])
        stop = min(MAX, start + count)
        capacity = rng.choice([0, 1, max(0, count - 1), count, count + 1])
        seed = rng.choice([rng.randrange(65536), MAX, MAX - 7, 0])
        yield rng.randrange(13), start, stop, capacity, seed, rng.choice([0, 0, 0, 1, 2, 3])
    # Invariant and mutable discriminators, including failure before the
    # branch, on the chosen arm, and after the join.
    for mode in (13, 14, 15):
        for seed in (0, 1, MAX):
            for start, stop, cap, fail in [
                (0, 0, 0, 0), (3, 2, 0, 0), (0, 9, 9, 0), (2, 9, 0, 0),
                (0, 9, 1, 2), (MAX // 3, MAX // 3 + 2, 2, 0),
                (MAX // 5, MAX // 5 + 1, 1, 0), (MAX - 2, MAX, 2, 0),
            ]:
                yield mode, start, stop, cap, seed, fail
    for start, stop in [(0, 0), (4, 4), (8, 8), (0, 1), (0, 8), (1, 8), (2, 6), (6, 7)]:
        for seed in (0, MAX):
            for cap in (0, 1, 4, 8, 9, MAX):
                for fail_at in (0, 1, 2):
                    yield 16, start, stop, cap, seed, fail_at


def model(mode, start, stop, cap, seed, fail_at):
    events = [start]
    values = []
    requests = 0
    selector = seed

    def allocate(n, fallible=False):
        nonlocal requests
        if n > (2**63 - 1) // 8:
            raise Panic("allocation failed")
        requests += 1
        events.append(f"alloc {n * 8}")
        if requests != fail_at:
            return True
        if fallible:
            return False
        raise Panic("allocation failed")

    def push(x):
        nonlocal cap
        if len(values) == cap:
            new = max(1, 2 * cap)
            if not allocate(new, mode == 9):
                events.append(x)
                return
            cap = new
        values.append(x)

    def append_items():
        nonlocal cap
        if seed:
            push(seed)
        events.extend([len(values), cap])
        source = [17, 0, 3, MAX, 23, 41, 2, 11][start:stop]
        needed = len(values) + len(source)
        if needed > cap:
            cap = max(2 * cap, needed)
            allocate(cap)
        values.extend(source)
        events.extend([len(values), cap])

    def value(i):
        nonlocal selector
        if mode == 0:
            return 3 * i + seed
        if mode == 1:
            return (i & 3) * 3
        if mode == 2:
            return (i >> 1) * 3
        if mode == 3:
            product = (i + seed) * 5
            if product > MAX:
                raise Panic("integer overflow")
            return product & 7
        if mode == 4:
            raise Panic("shift count out of range")
        if mode == 5:
            if not i:
                raise Panic("division by zero")
            return seed // i
        if mode in (6, 7, 8):
            if i >= 4:
                raise Panic("index out of bounds")
            if mode == 6:
                return [0, 11, 22, MAX][i]
            return [0, 2**63 - 1, 0, -(2**63)][i] + (1 if mode == 7 else -1)
        if mode == 10:
            events.append(i)
            return i + seed
        if mode == 11:
            return i * 7
        if mode == 13:
            x = i * 3
            if x > MAX:
                raise Panic("integer overflow")
            if seed:
                events.append(x)
            return x + (seed or 1)
        if mode == 14:
            if selector:
                events.append(i)
            x = i + selector
            selector = 0 if selector else 1
            return x
        if mode == 15:
            if seed == 1:
                return i * 5 + 1
            events.append(i)
        return i

    error = None
    try:
        if cap:
            allocate(cap)
        if mode == 11:
            push(seed)
        if mode == 16:
            append_items()
        else:
            lo, hi = (-(2**63), 2**63 - 1) if mode in (7, 8) else (0, MAX)
            for i in range(start, stop):
                x = value(i)
                if not lo <= x <= hi:
                    raise Panic("integer overflow")
                push(x)
        events.extend(values)
    except Panic as e:
        error = str(e)
    return "".join(f"{x}\n" for x in events).encode(), error


def build(folder, compiler, root, name):
    ir = folder / f"{name}.ll"
    exe = folder / name
    source = HERE / "loops.tep"
    with ir.open("wb") as f:
        subprocess.run([compiler, "build", source, "--lib", "--release", "--emit", "ir"],
                       cwd=folder, stdout=f, check=True)
    subprocess.run(["opt", "-passes=verify", "-disable-output", ir], check=True)
    subprocess.run(["clang", "-O3", "-ffp-contract=off", "-ffunction-sections", "-fdata-sections",
                    "-Wl,--gc-sections,--wrap=malloc,--wrap=realloc", ir, HERE / "loops.c",
                    root / "runtime/host.c", "-pthread", "-ldl", "-lm", "-o", exe], check=True)
    text = ir.read_bytes()
    fast = len(re.findall(rb"^fast[0-9]+:", text, re.MULTILINE))
    bulk = text.count(b"call i32 @tep_rt_append(ptr %a0,")
    return exe, fast, bulk


def observe(exe, case, expected, error):
    result = subprocess.run([exe, *map(str, case)], capture_output=True, check=False, timeout=10)
    valid = (result.returncode == 0 and not result.stderr) if error is None else (
        result.returncode == -signal.SIGABRT and re.fullmatch(
            rb"panic at .*loops\.tep:\d+:\d+: " + error.encode() + rb"\n", result.stderr))
    if not valid or result.stdout != expected:
        raise AssertionError((exe, case, expected[:200], error, result.returncode,
                              result.stdout[:200], result.stderr[:200]))
    return result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshot", default=ROOT / "target/dev3/dev2", type=Path)
    parser.add_argument("--candidate", default=ROOT / "target/release/tep", type=Path)
    args = parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    timing = ROOT / "target/v09/.timing"
    timing.parent.mkdir(parents=True, exist_ok=True)
    base = args.snapshot.resolve()
    candidate = args.candidate.resolve()
    with timing.open("a") as lock, tempfile.TemporaryDirectory() as temp:
        fcntl.flock(lock, fcntl.LOCK_EX)
        before, _, _ = build(Path(temp), base / "tep", base, "base")
        after, fast, bulk = build(Path(temp), candidate, ROOT, "candidate")
        if not fast:
            raise RuntimeError("the candidate did not version any test loops")
        if bulk != 1:
            raise RuntimeError("expected one reserved slice copy")
        counts = Counter()
        copies = Counter()
        for case in cases():
            expected, error = model(*case)
            old = observe(before, case, expected, error)
            new = observe(after, case, expected, error)
            if old != new:
                raise AssertionError(("panic site changed", case, old, new))
            tally = copies if case[0] == 16 else counts
            tally[error or "success"] += 1
        print(json.dumps(dict(seed=SEED, cases=counts.total(), outcomes=counts,
                              versioned_loops=fast,
                              bulk_copy=dict(cases=copies.total(), outcomes=copies, sites=bulk),
                              candidate=sha256(candidate.read_bytes()).hexdigest(),
                              baseline=sha256((base / "tep").read_bytes()).hexdigest()), indent=2))


if __name__ == "__main__":
    main()
