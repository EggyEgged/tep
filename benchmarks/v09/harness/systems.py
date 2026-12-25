"""Linux systems and concurrency workloads. Values are exact, including ordering."""

CASES = [
    ("thread_spawn_join", 0, 2, "A"),
    ("mutex", 1, 2048, "A"),
    ("rwlock", 2, 1024, "A"),
    ("atomic_two_threads", 3, 4096, "A"),
    ("bounded_channel", 4, 512, "A"),
    ("thread_pool", 5, 64, "A"),
    ("parallel_sum_1", 6, 65536, "A"),
    ("parallel_sum_2", 7, 65536, "A"),
    ("parallel_sum_4", 8, 65536, "A"),
    ("parallel_sort_2", 9, 2048, "A"),
    ("async_spawn_yield", 10, 128, "A"),
    ("cancel_child", 11, 512, "A"),
    ("buffered_lines", 12, 512, "A"),
    ("file_roundtrip", 13, 32768, "A"),
    ("directory_roundtrip", 14, 4, "A"),
    ("tcp_echo", 15, 8, "A"),
    ("udp_echo", 16, 16, "A"),
    ("sqlite_insert_sum", 17, 64, "B"),
    ("process_status", 18, 1, "A"),
    ("http_parse", 19, 32, "A"),
    ("future_poll", 20, 512, "A"),
    ("mutex_two_threads", 21, 1024, "A"),
]


def expected(which, n, seed):
    values = range(seed, seed + n)
    if which in (0, 1, 2, 10, 11, 17, 18, 20):
        return sum(values)
    if which in (3, 21):
        return 2 * sum(values)
    if which == 4:
        return sum(i * x for i, x in enumerate(values, 1))
    if which == 5:
        return sum(x * x for x in values)
    if 6 <= which <= 9:
        data = ((x * 37) % 1009 for x in values)
        if which == 9:
            return sum(i * x for i, x in enumerate(sorted(data), 1))
        return sum(x * x for x in data)
    if which == 12:
        return n * (15 + seed)
    if which in (13, 15, 16):
        return sum(x % 256 for x in values)
    if which == 14:
        return sum(len(f"{seed}-{i}") for i in range(n))
    if which == 19:
        return sum(len(f"/items/{x}?a=2") + len("localhost") + len("close") for x in values)
    raise ValueError(which)
