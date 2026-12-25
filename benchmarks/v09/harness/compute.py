"""Numeric, algorithmic and storage contracts for the 64-bit kernel driver."""

from collections import Counter, deque
import heapq
import struct

# (name, exported workload ID, base size, comparison class).
# Validated domain: 0 <= n <= 4 * base_size, 1 <= seed <= 65535.
CASES = [
    ("integer_mix", 0, 8192, "B"),
    ("float_recurrence", 1, 4096, "B"),
    ("vector_add", 2, 4096, "B"),
    ("dot_product", 3, 4096, "B"),
    ("matrix_multiply", 4, 16, "B"),
    ("integer_reduction", 5, 32768, "B"),
    ("midpoint_integral", 6, 8192, "B"),
    ("polynomial", 7, 8192, "B"),
    ("mandelbrot", 8, 16, "B"),
    ("harmonic_oscillator", 9, 4096, "B"),
    ("simd_u32x4", 10, 4096, "C"),
    ("heapsort", 11, 1024, "B"),
    ("binary_search", 12, 4096, "B"),
    ("linear_search", 13, 1024, "B"),
    ("breadth_first", 14, 2048, "B"),
    ("shortest_path_dag", 15, 4096, "B"),
    ("tree_depth_first", 16, 4096, "B"),
    ("substring_scan", 17, 8192, "B"),
    ("levenshtein", 18, 64, "B"),
    ("stable_filter", 19, 8192, "A"),
    ("allocate_32b", 20, 1024, "A"),
    ("allocate_256kib", 21, 512, "A"),
    ("byte_reallocation", 22, 16384, "A"),
    ("arena_slots", 23, 1024, "A"),
    ("memory_copy", 24, 65536, "A"),
    ("memory_fill", 25, 65536, "A"),
    ("sequential_read", 26, 4096, "B"),
    ("random_read", 27, 4096, "B"),
    ("pointer_chase", 28, 2048, "B"),
    ("stack_histogram", 29, 16384, "B"),
    ("heap_churn", 30, 512, "A"),
    ("linear_search_miss", 31, 1024, "B"),
    ("matrix_transposed", 32, 16, "C"),
]

MASK = (1 << 64) - 1


def sample(i, seed):
    return ((i * 1103515245 + seed * 12345) >> 11) & 65535


def bits(x):
    return int.from_bytes(struct.pack("<d", x), "little")


def weighted(xs):
    return sum(i * x for i, x in enumerate(xs, 1))


def escape(cx, cy):
    x = y = 0.0
    for i in range(48):
        if x * x + y * y > 4.0:
            return i
        x, y = x * x - y * y + cx, 2 * x * y + cy
    return 48


def breadth_first(n, seed):
    if n == 0:
        return 0
    queue = deque([0])
    distance = {0: 0}
    while queue:
        u = queue.popleft()
        for v in ((u + 1) % n, sample(u, seed) % n):
            if v not in distance:
                queue.append(v)
                distance[v] = distance[u] + 1
    return weighted(distance[i] for i in range(n))


def shortest(n, seed):
    # Independent Dijkstra reference for the topologically ordered solver.
    pending = [(0, 0)]
    seen = set()
    while pending:
        cost, v = heapq.heappop(pending)
        if v == n:
            return cost
        if v not in seen:
            seen.add(v)
            for target, salt, width in ((v + 1, seed, 11), (v + 5, seed + 1, 23)):
                if target <= n:
                    weight = sample(target, salt) % width + 1
                    heapq.heappush(pending, (cost + weight, target))
    raise AssertionError("target is always reachable")


def access(which, n, seed):
    if n == 0:
        return 0
    links = list(range(n))
    state = seed
    for end in reversed(range(1, n)):
        state = (state * 6364136223846793005 + 1442695040888963407) & MASK
        j = state % end
        links[end], links[j] = links[j], links[end]
    if which == 26:
        scan = links
    elif which == 27:
        scan = [links[i] for i in links]
    else:
        start = seed % n
        scan = [links[start]]
        while scan[-1] != start:
            scan.append(links[scan[-1]])
        assert len(scan) == n
    return (16 * weighted(scan) + sum(range(16)) * n * sum(scan)) & MASK


def expected(which, n, seed):
    if which == 0:
        x = seed
        for _ in range(n):
            x = (x * 6364136223846793005 + 1442695040888963407) & MASK
            x ^= x >> 27
        return x
    if which == 1:
        x = seed / 65536
        for _ in range(n):
            x = 3.875 * x * (1 - x)
        return bits(x)
    if which in (2, 3):
        pairs = ((sample(i, seed), sample(i, seed + 1)) for i in range(n))
        return bits(sum(x + y if which == 2 else x * y for x, y in pairs))
    if which in (4, 32):
        # Each value and every partial sum are exact binary64 integers for
        # n <= 64. Summing the columns and rows independently is equivalent.
        return bits(sum(
            sum(sample(i * n + k, seed) for i in range(n))
            * sum(sample(k * n + j, seed + 1) for j in range(n))
            for k in range(n)
        ))
    if which == 5:
        return sum(sample(i, seed) for i in range(n))
    if which == 6:
        area = 0.0
        dx = (1 + seed / 65536) / n if n else 0
        for i in range(n):
            x = (i + 0.5) * dx
            area += 4 / (1 + x * x)
        return bits(area * dx)
    if which == 7:
        total = 0.0
        for i in range(n):
            x = sample(i, seed) / 65536
            total += (((x - 2) * x + 3) * x - 4) * x + 5
        return bits(total)
    if which == 8:
        return sum(escape((i + seed / 65536) * 3 / n - 2, j * 2.5 / n - 1.25)
                   for j in range(n) for i in range(n))
    if which == 9:
        x, v = seed / 65536, 0.0
        for _ in range(n):
            v -= x * 0.001
            x += v * 0.001
        return bits(x) ^ bits(v)
    if which == 10:
        v = [seed, 13, 31, 47]
        for _ in range(n):
            v = [(x * x + y) % (1 << 32) for x, y in zip(v, v[1:] + v[:1])]
        return sum(v) % (1 << 32)
    if which == 11:
        return weighted(sorted(sample(i, seed) for i in range(n)))
    if which in (12, 13, 31):
        values = {2 * i: i + 1 for i in range(n)}
        keys = (sample(q, seed) % (2 * n + 1) for q in range(64))
        return sum(values.get(key | (which == 31), 0) for key in keys)
    if which == 14:
        return breadth_first(n, seed)
    if which == 15:
        return shortest(n, seed)
    if which == 16:
        return sum((i + 1).bit_length() * sample(i, seed) for i in range(n))
    if which in (17, 18):
        def text(salt):
            return bytes(97 + sample(i * i, salt) % 4 for i in range(n))

        a = text(seed)
        if which == 17:
            return a.count(b"abcd")  # No suffix of the needle is a prefix.
        b = text(seed + 113)
        # A complete DP table, independent of the in-place rolling buffer.
        d = [[i + j for j in range(n + 1)] for i in range(n + 1)]
        for i, x in enumerate(a, 1):
            for j, y in enumerate(b, 1):
                d[i][j] = min(d[i - 1][j - 1] + (x != y),
                              d[i - 1][j] + 1, d[i][j - 1] + 1)
        return d[n][n]
    if which == 19:
        return weighted(x for x in (sample(i, seed) for i in range(n)) if x < 32768)
    if 20 <= which <= 23:
        return sum(sample(i, seed) % 256 for i in range(n))
    if which in (24, 25):
        return sum((seed + i * (which == 25)) % 256 for i in range(8)) if n else 0
    if which in (26, 27, 28):
        return access(which, n, seed)
    if which == 29:
        counts = Counter(sample(i, seed) % 256 for i in range(n))
        return weighted(counts[j] % 256 for j in range(256))
    if which == 30:
        return sum(sample(i, seed + (i % 2 == 0)) % 256 for i in range(n))
    raise ValueError(which)
