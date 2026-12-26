"""Independent scalar checks, including the ordinary language-level path."""
import fcntl
import json
import os
import random
import subprocess as sp
import run

MASK = (1 << 64) - 1


def expected(n, seed, reps, rounds):
    total = 0
    for i in range(n):
        x = seed + i
        for _ in range(reps + 1):
            x = (x + 7) & MASK
            for _ in range(rounds):
                x = ((x ^ (x >> 11)) * 0xd6e8feb86659fd93) & MASK
        total += (i + 1) * x
    return total & MASK


def ordinary(n, reps, mode):
    total = 0
    for r in range(reps):
        if mode == 0:
            data = [i + r + 1 for i in range(n)]
        elif mode == 1:
            total += n * r + n * (n - 1) // 2
            continue
        elif mode == 2:
            data = sorted((i * 37 + r) % 1009 for i in range(n))
        else:
            data = sorted(((i * 76543 + r) ^ (i * 363287)) % 40000000 for i in range(n))
        total += sum(i * x for i, x in enumerate(data, 1))
    return total & MASK


def main():
    rng = random.Random(377813)
    counts = dict(ordinary=0, channels=0, dispatch=0)
    with (run.LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.sched_setaffinity(0, run.topology()[:4])
        sizes = [0, 1, 2, 7, 31, 32, 255, 512, 1009, 2047, 32767, 32768, 32769, 65536]
        for n in sizes + [rng.randrange(5000) for _ in range(18)]:
            reps = rng.randint(1, 3)
            for mode in range(4):
                value = ordinary(n, reps, mode)
                for impl in ("dev5", "dev6"):
                    cmd = [run.WORK/f"{impl}-ordinary", *map(str, (n, reps, mode))]
                    assert value == int(sp.check_output(cmd, timeout=15))
                counts["ordinary"] += 1

        def check(args, want):
            for impl in run.IMPL:
                cmd = [run.WORK/f"{impl}-{args[-2]}", *map(str, args)]
                assert want == int(sp.check_output(cmd, timeout=10).split()[0]), cmd

        for n in sizes[:10] + [rng.randint(0, 1024) for _ in range(24)]:
            p, c = rng.randint(1, 4), rng.randint(1, 4)
            seed = rng.randrange(10**6)
            # Keep reader partitions identical, even when the random sizes vary.
            size = n - n % c
            for w in (1, 64):
                cap = rng.choice([-1, 0, 1, 3, 16, 63, 64])
                skew = int(p > 1 and rng.getrandbits(1))
                check(("channel", size, p, c, cap, skew, w, seed),
                      size * seed + size * (size - 1) // 2)
                counts["channels"] += 1
            if n:
                reps, rounds = rng.randrange(1, 5), rng.choice([0, 1, 3, 16])
                check(("compute", n, p, rng.randint(1, 65), rounds, reps, 1, seed),
                      expected(n, seed, reps, rounds))
                counts["dispatch"] += 1
    print(json.dumps(counts))


if __name__ == "__main__":
    main()
