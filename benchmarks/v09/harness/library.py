"""Independent oracles for the owned collections, call and text workloads."""

import csv
import io
import json
from decimal import Decimal

CASES = [
    ("vec_growth", 0, 8192, "A"),
    ("vec_borrowed", 1, 8192, "B"),
    ("vec_owned", 2, 8192, "B"),
    ("hashmap_lookup", 3, 1024, "A"),
    ("hashmap_remove", 4, 1024, "A"),
    ("hashset", 5, 1024, "A"),
    ("treemap", 6, 512, "A"),
    ("treeset", 7, 512, "A"),
    ("deque", 8, 2048, "A"),
    ("binary_heap", 9, 1024, "A"),
    ("sort_dedup", 10, 1024, "A"),
    ("direct_call", 11, 32768, "B"),
    ("indirect_call", 12, 32768, "B"),
    ("generic_trait", 13, 32768, "B"),
    ("dynamic_trait", 14, 32768, "A"),
    ("closure", 15, 32768, "B"),
    ("iterator_fused", 16, 8192, "A"),
    ("iterator_stored", 17, 8192, "A"),
    ("enum_match", 18, 8192, "B"),
    ("option_result", 19, 8192, "A"),
    ("box_drop", 20, 1024, "A"),
    ("string_build", 21, 1024, "A"),
    ("string_find", 22, 1024, "A"),
    ("string_split", 23, 1024, "A"),
    ("string_replace", 24, 1024, "A"),
    ("utf8_validate", 25, 1024, "A"),
    ("format_interpolate", 26, 256, "A"),
    ("integer_parse", 27, 2048, "A"),
    ("float_parse", 28, 256, "A"),
    ("json_roundtrip", 29, 128, "A"),
    ("csv_roundtrip", 30, 128, "A"),
]

INTS = [0, 852, 19, 12345, 78281, 99, 651, 96]
FLOATS = "0.125 8.25e2 19.5 12345.0 78.25 99.5 651.25 96.75".split()


def weighted(values):
    return sum(i * x for i, x in enumerate(values, 1))


def expected(which, n, seed):
    if 11 <= which <= 15:
        delta = {
            11: 17, 12: 17 if seed % 2 else 31, 13: seed,
            14: seed if seed % 2 else seed * 2, 15: seed,
        }[which]
        x = seed
        for _ in range(n):
            x = ((x ^ (x >> 14)) * 33 + delta) % (1 << 64)
        return x

    if 21 <= which <= 25:
        data = "".join(("abλ,", "xy🐍,")[(i + seed) % 2] for i in range(n)).encode()
        if which == 22:
            return (data + b"::").index(b"::")
        if which == 23:
            return weighted(len(part) + 1 for part in data.split(b","))
        if which == 24:
            data = data.replace(b",", b"||")
        return weighted(data)

    if which == 26:
        return sum(weighted(f"{i}:{seed};".encode()) for i in range(n))
    if which == 30:
        rows = [["a", "b,b", "é"], ["α", 'a"x', "9"]]
        buf = io.StringIO()
        csv.writer(buf, quoting=csv.QUOTE_ALL).writerows(rows[(seed + i) % 2] for i in range(n))
        return weighted(buf.getvalue().encode())

    values = [((i + seed) * 48271) % 65521 for i in range(n)]
    if which in (0, 1, 2, 3, 4, 6, 20):
        return sum(values)
    if which in (5, 7):
        return n
    if which == 8:
        return weighted(values[::2][::-1] + values[1::2])
    if which == 9:
        return weighted(sorted(values, reverse=True))
    if which == 10:
        return weighted(sorted({x % 503 + 1 for x in values}))
    if which in (16, 17):
        return sum(x * 3 + 1 for x in values if x % 2 == 0)
    if which == 18:
        return sum((x, x * (x % 11), 0)[x % 3] for x in values)
    if which == 19:
        return sum(x * 2 if x % 7 else 3 for x in values)
    if which == 27:
        return sum(INTS[x % 8] for x in values)
    if which == 28:
        return sum(int(Decimal(FLOATS[x % 8]) * 8) for x in values)
    if which == 29:
        return weighted(json.dumps([INTS[x % 8] for x in values], separators=(",", ":")).encode())
    raise ValueError(which)
