"""Regression checks for launch ordering, interval decisions and complete export."""
import csv
import json
from pathlib import Path
import random
import subprocess
import tempfile
from types import SimpleNamespace
import unittest

from publish import LANGS, interval, publish, summarize
from prepare import HERE, PROFILES, compute
from measure import SEED
from report import read_runs
from supplement import fastest_modes
from sweep import kernel, reusable


def fixture(trials=60):
    rows, builds = [], {}
    args = dict(id="synthetic", trials=trials, cases=["vector_add"])
    for profile in PROFILES:
        for n in (4096, 8192, 16384):
            results = {}
            for label, ns in zip(LANGS, (10, 20, 9, 8, 13, 12, 11), strict=True):
                builds[f"{profile}/compute/{label}"] = dict(stripped_bytes=800, build_ns=12000000)
                results[label] = dict(ns=[ns]*trials, cold_ns=[ns*2]*trials, peak_kib=[0]*trials,
                                      wall_ns=[ns*3]*trials, allocations=1, allocated_bytes=8*n)
            rows.append(dict(profile=profile, group="compute", category="B", name="vector_add",
                             seed=SEED, checksum=compute.expected(2, n, SEED),
                             n=n, order="0123456"*trials, results=results, cpu_khz=None,
                             package_millic=[], load_1m=0))
    return dict(metadata=dict(args=args), builds=builds, rows=rows)


class Sweep(unittest.TestCase):
    def test_best_modes_minimize_each_endpoint(self):
        row = fixture()["rows"][0]
        rows = [dict(row, profile=mode, results=row["results"].copy())
                for mode in ("portable", "o2", "lto", "pgo")]
        rows[1]["results"]["tep"] = dict(ns=[5] * 60)
        # The lowest rival median and lowest lower bound come from
        # different profiles. Selecting a single build would miss this.
        rows[2]["results"]["gcc"] = dict(ns=[4] * 24 + [30] * 36)
        last = list(fastest_modes([dict(rows=rows)]))[-1]
        self.assertIn("0.005 o2", last)
        self.assertIn("2.200× [0.800, 2.200]", last)
        with self.assertRaises(ValueError):
            list(fastest_modes([dict(rows=rows[:-1])]))

    def test_seven_medians(self):
        self.assertEqual(interval(range(1, 21)), (4, 17))
        self.assertEqual(interval(range(1, 61)), (20, 41))
        self.assertEqual(interval(range(1, 101)), (37, 64))
        row = summarize(fixture())[0]
        self.assertEqual(row["flags"], ["time"])
        self.assertEqual(row["comparisons"]["best"]["decision"], "tep")
        self.assertEqual(row["comparisons"]["dev2"]["decision"], "dev2")
        self.assertIsNone(row["results"]["tep"]["peak_kib"])
        self.assertIsNone(row["results"]["tep"]["cycles"])
        self.assertEqual(summarize(fixture(19))[0]["comparisons"]["best"]["decision"],
                         "inconclusive")

    def test_complete_rows(self):
        run = fixture()
        run["rows"][0]["order"] = "0"*420
        with self.assertRaises(ValueError):
            summarize(run)
        run["rows"].pop(0)
        with self.assertRaises(ValueError):
            summarize(run)
        run = fixture()
        run["rows"][0]["checksum"] ^= 1
        with self.assertRaises(ValueError):
            summarize(run)

    def test_reuse_requires_all_links(self):
        run = fixture()
        run.update(controls={}, checks={})
        run["metadata"].update(tools={}, host="demo", libc=("lib", "1"), governors={4: "demo"},
                               order_seed=1, seed=SEED, sources={"benchmarks/v09/dev3/launch.c": "same"})
        run["metadata"]["args"].update(cpus=[4], batch_ms=.5, controls="reference")
        for info in run["builds"].values():
            info.update(sha256="same", alloc_sha256="same")
        jobs = [(p, compute, LANGS, [compute.CASES[2]]) for p in PROFILES]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "raw.json"
            path.write_text(json.dumps(run))
            self.assertEqual(len(reusable(run, path, jobs)), 6)
            run["builds"]["portable/compute/gcc"]["alloc_sha256"] = "changed"
            self.assertEqual(len(reusable(run, path, jobs)), 3)
            run["builds"]["native/compute/tep"]["sha256"] = "changed"
            self.assertFalse(reusable(run, path, jobs))
            run["metadata"]["args"]["batch_ms"] = 10
            with self.assertRaises(ValueError):
                reusable(run, path, jobs)

    def test_launch(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            exe = root / "launch"
            subprocess.run(["clang", "-Werror", "-Wall", "-Wextra", HERE / "launch.c",
                            "-o", exe], check=True)
            bins = {}
            for i, lang in enumerate(LANGS):
                path = root / lang
                path.mkdir()
                for name, output in (("bench", f"{i+1} 100 -1"), ("alloc", "1 8")):
                    script = path / name
                    script.write_text(f"#!/bin/sh\necho '{output}'\n")
                    script.chmod(0o755)
                bins[lang] = path
            row = kernel(exe, compute, compute.CASES[2], 3, "portable", bins, random.Random(57),
                         SimpleNamespace(batch_ms=.01, trials=3))
            for i, sample in enumerate(row["results"].values()):
                self.assertEqual(sample["ns"], [(i+1)/sample["reps"]]*3)
                self.assertEqual(sample["perf_status"], -1)

    def test_roundtrip(self):
        run = fixture()
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            publish(run, root, "test", first=True)
            publish(run, root, "test")
            loaded, = read_runs([root / "results/test/raw.json.gz"])
            self.assertEqual(run, loaded)
            with (root / "results/test/measurements.csv").open() as file:
                self.assertEqual(len(list(csv.DictReader(file))), 42)
            current = (root / "reports/test/index.html").read_text()
            early = (root / "reports/test/first.html").read_text()
            self.assertIn("estimate_ns", current)
            self.assertIn('href="first.html"', current)
            self.assertIn('href="index.html"', early)
            self.assertIn("FIRST.md", early)
            with self.assertRaises(FileExistsError):
                publish(run, root, "test")


if __name__ == "__main__":
    unittest.main()
