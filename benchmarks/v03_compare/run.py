#!/usr/bin/env python3
"""Matched tep, C, and Rust benchmarks for tep 0.3.0-dev.2 (20 samples each)."""
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import tempfile
import time

ROUNDS = 20
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TEP = ROOT / "target/release/tep"
OUT = ROOT / "target/v03-compare"
OUT.mkdir(exist_ok=True, parents=True)


def summarize(values):
    center = statistics.median(values)
    mad = statistics.median(abs(x - center) for x in values)
    ordered = sorted(values)
    return {
        "raw": values,
        "median": center,
        "mad": mad,
        "ci_low": ordered[5],
        "ci_high": ordered[14],
    }


def expected_vec_checksum(n):
    state = 123456789
    mask = (1 << 64) - 1
    vals = []
    for _ in range(n):
        state = (state * 6364136223846793005 + 1442695040888963407) & mask
        vals.append((state >> 33) % 2048)
    present = set(vals)
    hits = sum(1 for i in range(n) if (i % 2048) in present)
    return hits * 100000 + len(present)


def timed_cmd(cmd, cwd):
    start = time.perf_counter_ns()
    with subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as child:
        _, code, usage = os.wait4(child.pid, 0)
        err = child.stderr.read()
        rc = os.waitstatus_to_exitcode(code)
        if rc != 0:
            raise RuntimeError((cmd, rc, err.decode(errors="replace")))
    return time.perf_counter_ns() - start, usage.ru_maxrss


def main():
    workloads = [
        ("hashmap", 0, 4096, 4096 * 4095 // 2),
        ("vec_sort_search_dedup", 1, 4096, expected_vec_checksum(4096)),
        ("owned_consume", 2, 32768, 32768 * 32767 // 2),
        ("lazy_chain", 3, 32768, sum((2 * i) * 3 + 1 for i in range(4096))),
        ("http_parse", 4, 10000, 10000 * (len("/tasks?status=open&limit=20") + len("127.0.0.1:8080") + len("close"))),
    ]

    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        work = Path(tmp)
        subprocess.run([TEP, "build", HERE / "kernels.tep", "--lib", "--release", "--emit", "obj",
                        "-o", work / "tep_kernels.o"], check=True)
        subprocess.run(["clang", "-O3", "-Wall", "-Wextra", "-Werror", "-c", HERE / "kernels.c",
                        "-o", work / "c_kernels.o"], check=True)
        subprocess.run(["rustc", "-O", "--edition", "2024", "--crate-type", "staticlib",
                        HERE / "kernels.rs", "-o", work / "libru_kernels.a"], check=True)
        subprocess.run(["clang", "-O3", "-c", ROOT / "runtime/host.c", "-o", work / "host.o"], check=True)

        wrap = ["-Wl,--wrap=malloc,--wrap=realloc,--wrap=calloc"]
        subprocess.run(["clang", "-O3", HERE / "harness.c", work / "tep_kernels.o", work / "host.o",
                        "-lm", *wrap, "-o", work / "bench_tep"], check=True)
        subprocess.run(["clang", "-O3", HERE / "harness.c", work / "c_kernels.o",
                        *wrap, "-o", work / "bench_c"], check=True)
        subprocess.run(["clang", "-O3", HERE / "harness.c", work / "libru_kernels.a",
                        "-lpthread", "-ldl", "-lm", *wrap, "-o", work / "bench_rust"], check=True)

        subprocess.run([TEP, "build", HERE / "http_server.tep", "--release",
                        "-o", work / "srv_tep"], check=True)
        subprocess.run(["clang", "-O3", "-Wall", "-Wextra", "-Werror", HERE / "http_server.c",
                        "-o", work / "srv_c"], check=True)
        subprocess.run(["rustc", "-O", "--edition", "2024", HERE / "http_server.rs",
                        "-o", work / "srv_rust"], check=True)
        subprocess.run(["clang", "-O3", "-Wall", "-Wextra", "-Werror", HERE / "http_client.c",
                        "-o", work / "http_client"], check=True)

        langs = ["tep", "c", "rust"]
        samples = {(w[0], lang): {"ns": [], "alloc": []} for w in workloads for lang in langs}
        order = [(w, lang) for w in workloads for lang in langs]
        rng = random.Random(2026)
        for _ in range(ROUNDS):
            rng.shuffle(order)
            for (name, which, n, expected), lang in order:
                out = subprocess.check_output(
                    [work / f"bench_{lang}", str(which), str(n), str(expected)],
                    text=True,
                )
                ns, alloc = map(int, out.split())
                samples[(name, lang)]["ns"].append(ns)
                samples[(name, lang)]["alloc"].append(alloc)

        # Sequential loopback HTTP GET round-trips (200 requests per sample, 20 rounds).
        req_count = 200
        http_samples = {lang: [] for lang in langs}
        for _ in range(ROUNDS):
            round_langs = list(langs)
            rng.shuffle(round_langs)
            for lang in round_langs:
                proc = subprocess.Popen(
                    [work / f"srv_{lang}", str(req_count)],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    text=True,
                )
                try:
                    line = proc.stdout.readline().strip()
                    if not line.startswith("http://127.0.0.1:"):
                        _, err = proc.communicate(timeout=5)
                        raise RuntimeError((lang, line, err))
                    port = int(line.rsplit(":", 1)[1].rstrip("/"))
                    elapsed = int(subprocess.check_output(
                        [work / "http_client", str(port), str(req_count)], text=True
                    ).strip())
                    _, err = proc.communicate(timeout=10)
                    if proc.returncode != 0:
                        raise RuntimeError((lang, proc.returncode, err))
                    http_samples[lang].append(elapsed)
                finally:
                    if proc.poll() is None:
                        proc.kill()

        # Compilation benchmark: cold build vs warm pre-frontend incremental cache hit
        # using a real project package (examples/apps/jsonfmt).
        proj_dir = ROOT / "examples/apps/jsonfmt"
        cold_ns, cold_rss = [], []
        warm_ns, warm_rss = [], []
        import shutil
        for i in range(ROUNDS):
            out_bin = work / f"compile_sample_{i}"
            # Ensure cold build by removing the package's incremental cache directory and output.
            for inc_dir in (proj_dir / "build", ROOT / "examples/apps/build/jsonfmt"):
                if inc_dir.exists():
                    shutil.rmtree(inc_dir)
            cmd = [TEP, "build", "--release", "--frozen", "--manifest-path",
                   proj_dir / "tep.toml", "-o", out_bin]
            c_ns, c_rss = timed_cmd(cmd, ROOT)
            w_ns, w_rss = timed_cmd(cmd, ROOT)
            cold_ns.append(c_ns)
            cold_rss.append(c_rss)
            warm_ns.append(w_ns)
            warm_rss.append(w_rss)
        for inc_dir in (proj_dir / "build",):
            if inc_dir.exists():
                shutil.rmtree(inc_dir)

        report = {
            "host": platform.platform(),
            "rounds": ROUNDS,
            "tools": {
                "tep": subprocess.check_output([TEP, "version", "--verbose"], text=True).strip(),
                "clang": subprocess.check_output(["clang", "--version"], text=True).splitlines()[0],
                "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
            },
            "workloads": {},
            "http_loopback": {
                "requests_per_sample": req_count,
                "results": {lang: summarize(http_samples[lang]) for lang in langs},
            },
            "compilation": {
                "package": "examples/apps/jsonfmt",
                "profile": "release",
                "cold": {"ns": summarize(cold_ns), "peak_kib": summarize(cold_rss)},
                "warm_incremental": {"ns": summarize(warm_ns), "peak_kib": summarize(warm_rss)},
            },
        }
        for name, _, n, _ in workloads:
            report["workloads"][name] = {
                "n": n,
                "results": {
                    lang: {
                        "ns": summarize(samples[(name, lang)]["ns"]),
                        "alloc": summarize(samples[(name, lang)]["alloc"]),
                    }
                    for lang in langs
                },
            }

        dest = HERE / "linux-x86_64.json"
        dest.write_text(json.dumps(report, indent=2) + "\n")

        print("=== WORKLOADS (median ± MAD µs | alloc calls) ===")
        for name, _, n, _ in workloads:
            parts = []
            for lang in langs:
                ns_s = report["workloads"][name]["results"][lang]["ns"]
                al_s = report["workloads"][name]["results"][lang]["alloc"]
                parts.append(f"{lang}: {ns_s['median']/1000:.2f}±{ns_s['mad']/1000:.2f}µs ({int(al_s['median'])} alloc)")
            print(f"{name:22s} (n={n}): " + " | ".join(parts))

        print(f"=== HTTP LOOPBACK ({req_count} req/sample, median ± MAD ms) ===")
        for lang in langs:
            s = report["http_loopback"]["results"][lang]
            print(f"  {lang:5s}: {s['median']/1e6:.2f} ± {s['mad']/1e6:.2f} ms")

        print("=== COMPILATION (examples/apps/jsonfmt --release, median ± MAD ms | peak KiB) ===")
        for label in ("cold", "warm_incremental"):
            s = report["compilation"][label]
            print(f"  {label:16s}: {s['ns']['median']/1e6:.2f} ± {s['ns']['mad']/1e6:.2f} ms | {int(s['peak_kib']['median'])} KiB")


if __name__ == "__main__":
    main()
