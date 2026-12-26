"""Response-body cache churn, with either uniform updates or a hot subset."""
CASES = [('cache_uniform', 0, 2048, 'B'), ('cache_hotset', 1, 2048, 'B')]


def expected(skew, n, seed):
    cache = {}
    x = seed
    for _ in range(n):
        x = (x * 1664525 + 1013904223) % 2**32
        slot = x >> 22
        if skew and x % 8:
            slot %= 64
        cache[slot] = 1 + (x >> 6) % 65536
    return sum(size * ((size - 1 + seed) % 256) for size in cache.values())
