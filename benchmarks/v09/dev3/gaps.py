"""Tie each kernel's next experiment to the committed main-grid measurements."""
import argparse
import csv
from pathlib import Path


# Every suggestion is a testable hypothesis. The name describes an existing
# workload in the report, never input to the compiler or its code generator.
EXPERIMENTS = {
    "integer_mix": "Count cycles on the modular recurrence. Try independent streams only as a separate workload.",
    "float_recurrence harmonic_oscillator": "Check scalar dependence latency, register moves and rounding at each update.",
    "vector_add dot_product": "Separate input conversion, packed arithmetic and ordered accumulation. Recheck tails.",
    "matrix_multiply matrix_transposed": "Vary matrix shape. Split guard, transpose and multiply costs without reordering the sum.",
    "integer_reduction": "Compare a prebuilt input with generated values. Inspect recurrence and widening costs separately.",
    "midpoint_integral polynomial": "Audit conversions and invariant factors before the ordered sum.",
    "mandelbrot": "Measure the distribution of escape iterations and divergent branches across pixels.",
    "simd_u32x4": "Compare lane operations and the final horizontal reduction to an intrinsic-only loop.",
    "heapsort binary_heap": "Check sift branch misses at equal addresses and audit surviving child bounds checks.",
    "binary_search": "Time already constructed keys. The complete result includes initialization and queries.",
    "linear_search linear_search_miss substring_scan": "Separate early exits from full scans. Test a bounded vector search with exact first-match order.",
    "breadth_first shortest_path_dag tree_depth_first": "Split graph construction from traversal. Trace frontier storage, index checks and recursion.",
    "levenshtein": "Compare rolling row allocation and dependence across adjacent cells.",
    "stable_filter": "Trace predicate branches, retained writes and cleanup at different selectivities.",
    "allocate_32b allocate_256kib heap_churn": "Separate allocator latency, touched pages and checksums. Control placement and allocator reuse.",
    "byte_reallocation vec_growth": "Trace growth requests, copied bytes and initialization separately.",
    "arena_slots": "Check per-slot validation and per-byte initialized reads against a proven initialized region.",
    "memory_copy memory_fill": "Compare the surviving bulk intrinsic with the linked libc routine across sizes and alignments.",
    "sequential_read random_read": "Compare indirect bounds, checked offsets and dispatch. A single-arm unswitch regressed random reads.",
    "pointer_chase": "Separate shuffle setup. Measure dependent load latency as the working set crosses caches.",
    "stack_histogram": "Check repeated-bin dependencies and initialization cost before adding private partial histograms.",
    "vec_borrowed vec_owned": "Separate vector construction from consuming traversal and live suffix drop handling.",
    "hashmap_lookup hashmap_remove hashset": "Vary hash input, code location and batch length. Record probe lengths and branch misses.",
    "treemap treeset": "Inspect node layout, comparisons and allocation visibility. libc node allocations can escape wrapping.",
    "deque": "Check wrap arithmetic, growth and split slices at the ring boundary.",
    "sort_dedup": "Separate sorting from adjacent duplicate checks. Vary pivots, layout and duplicate density.",
    "direct_call generic_trait closure": "Compare the dependency chain and final add selection after inlining.",
    "indirect_call dynamic_trait": "Keep both runtime choices live and compare indirect branch costs to the direct recurrence.",
    "iterator_fused iterator_stored": "Check residual state, allocation and unrolling. Relink before attributing a timing difference.",
    "enum_match option_result": "Compare tag loads, conditional branches and arithmetic with equivalent discriminant distributions.",
    "box_drop": "Trace surviving allocation and destructor calls. Preserve observable allocation failure.",
    "string_build string_find": "Split variable-length append and growth from search. Preserve the suffix and UTF-8 boundaries.",
    "string_split string_replace": "Measure delimiter search, output allocation and copying separately.",
    "utf8_validate": "Time validation of a prepared buffer separately from fragment extension and checksum.",
    "format_interpolate": "Trace conversion, temporary buffer allocation and final append.",
    "integer_parse float_parse": "Separate tokenization, range validation and conversion. Retain malformed and rounding edge cases.",
    "json_roundtrip csv_roundtrip": "Separate owned field construction, validation and serialization. Compare a borrowed view.",
    "thread_spawn_join": "Separate thread startup and join from result transfer. Count the worker outside caller counters.",
    "mutex rwlock": "Compare uncontended guard acquisition, poisoning bookkeeping and release.",
    "mutex_two_threads atomic_two_threads": "Control worker overlap, placement and cache-line sharing. Preserve ordering.",
    "bounded_channel": "Count wakeups, waits and handoff copies at fixed queue capacity.",
    "thread_pool": "Compare per-job closures and joins with batch claims. Include startup and shutdown.",
    "parallel_sum_1 parallel_sum_2 parallel_sum_4 parallel_sort_2": "Normalize worker participation and split spawn, computation, merge and teardown.",
    "async_spawn_yield future_poll": "Trace allocation per suspension, wake count and executor bookkeeping. Test stationary frames first.",
    "cancel_child": "Separate eager cancellation propagation and waker work from the parent-link check.",
    "buffered_lines file_roundtrip directory_roundtrip": "Trace syscalls, buffering and allocation. Keep page-cache state and deletion comparable.",
    "tcp_echo udp_echo": "Compare syscall counts and loopback scheduling under equal packet and connection lifetimes.",
    "sqlite_insert_sum": "Separate binding and stepping from engine time under identical autocommit behavior.",
    "process_status": "Measure launch and wait with child counters. Caller-only cycles miss most of this path.",
    "http_parse": "Separate request formatting and owned header allocation from validation on a shared buffer.",
}


def export(path):
    tests = {k: v for names, v in EXPERIMENTS.items() for k in names.split()}
    by_case = {}
    with path.open() as f:
        for r in csv.DictReader(f):
            key = (r["profile"], r["name"], int(r["n"]))
            by_case.setdefault(key, {})[r["implementation"]] = r
    if set(tests) != {name for _, name, _ in by_case} or len(by_case) != 516:
        raise ValueError("expected one investigation per kernel and the full grid")
    yield "# Kernel evidence and next experiments"
    yield ""
    yield ("[All sizes and intervals](REPORT.md) · [Counters](../../results/linux-x64-dev3/measurements.csv) · "
           "[Interpretation](../../../../docs/performance/CODEGEN.md)")
    yield ""
    yield ("The counts show dev.3 wins, losses and unresolved comparisons against the fastest competitor "
           "across three sizes. Times and counters describe the smallest size in each profile. "
           "Instructions are dev.3 divided by the fastest competitor. Misses and allocation requests "
           "are dev.3 minus that competitor per call. Positive deltas mean more work in tep. "
           "The proposed tests are hypotheses. These deltas alone cannot establish a cause. "
           "Counters omit other threads and kernel work. Allocation wrappers can miss shared library calls.")
    for profile in ("portable", "native"):
        yield ""
        yield "## " + profile.capitalize()
        yield ""
        yield "|Kernel|W/L/?|N|tep µs|Fastest µs|Instructions ×|Branch misses Δ|Requests Δ|Next experiment|"
        yield "|---|---:|---:|---:|---|---:|---:|---:|---|"
        for name, hypothesis in tests.items():
            sizes = sorted(n for p, k, n in by_case if p == profile and k == name)
            ps = [by_case[profile, name, n] for n in sizes]
            if len(ps) != 3:
                raise ValueError((profile, name))
            results = [c["tep"]["best_decision"] for c in ps]
            wins, unknown = results.count("tep"), results.count("inconclusive")
            a = ps[0]["tep"]
            rival = a["best_fastest"]
            b = ps[0][rival]
            ratio = float(a["instructions"]) / float(b["instructions"])
            misses = float(a["branch_misses"]) - float(b["branch_misses"])
            alloc = int(a["allocations"]) - int(b["allocations"])
            yield (f"|{name}|{wins}/{3-wins-unknown}/{unknown}|{sizes[0]}|{float(a['median'])/1000:.3f}|"
                   f"{rival} {float(b['median'])/1000:.3f}|{ratio:.2f}|{misses:+.1f}|{alloc:+d}|{hypothesis}|")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    for line in export(parser.parse_args().csv):
        print(line)
