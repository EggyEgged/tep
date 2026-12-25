"""Keep tiny or noisy runs out of the win column and preserve every flag."""
from contextlib import redirect_stdout
import csv
from io import StringIO
from pathlib import Path
import random
import tempfile
import unittest

from measure import finish, ordered, stats
from report import publish, read_runs, summarize


def sample(trials=20, **values):
    results = {k: dict(ns=v if isinstance(v, list) else [v] * trials) for k, v in values.items()}
    return finish(dict(name="demo", category="B", group="compute", n=2, profile="portable",
                       results=results))


class Confidence(unittest.TestCase):
    def test_median_interval(self):
        s = stats(range(1, 21))
        self.assertEqual([4, 17], s["ci99"])
        self.assertEqual(s["p50"], 10.5)
        self.assertEqual(s["mad"], 5)
        self.assertIsNone(stats([100])["ci99"])

    def test_decisions(self):
        for fast, winner in [("rust", "Rust"), ("gcc", "C"), ("clang", "C"), ("tep", "tep")]:
            values = dict(tep=100, gcc=100, clang=100, rust=100)
            values[fast] = 99
            self.assertEqual(sample(**values)["comparisons"]["best"]["decision"], winner)
            short = sample(trials=19, **values)
            self.assertEqual(short["comparisons"]["best"]["decision"], "inconclusive")
        partial = sample(tep=100, clang=90, rust=120)["comparisons"]
        self.assertEqual(partial["best"]["decision"], "unavailable")
        self.assertEqual(partial["Rust"]["decision"], "tep")

    def test_uncertain_fastest_compiler(self):
        # A noisy compiler can be faster than the observed best rival.
        row = sample(tep=10, gcc=12, clang=[9]*8+[20]*12, rust=13)
        self.assertEqual(row["comparisons"]["best"]["decision"], "inconclusive")

    def test_interleaved(self):
        order = list(ordered("abc", 5, random.Random(42)))
        for trial in range(5):
            self.assertEqual(sorted(lang for i, lang in order if i == trial), list("abc"))

    def test_regression_and_archive(self):
        r = sample(tep=100, tep08=90)
        for k, n in (("tep", 5), ("tep08", 4)):
            r["results"][k].update(allocations=n, stripped_bytes=n*1000)
        runs = [dict(metadata=dict(args=dict(id="run1")), rows=[r], builds={})]
        row, = summarize(runs)
        self.assertCountEqual(row["flags"], ["time", "allocations", "stripped_bytes"])
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            with redirect_stdout(StringIO()):
                publish(runs, out, "demo")
            results = out / "results/demo"
            self.assertEqual(runs, list(read_runs([results / "raw.json.gz"])))
            with (results / "measurements.csv").open() as f:
                self.assertEqual(len(list(csv.DictReader(f))), 2)
            with self.assertRaises(FileExistsError):
                publish(runs, out, "demo")


if __name__ == "__main__":
    unittest.main()
