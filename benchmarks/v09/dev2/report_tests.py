"""Ensure summaries never collapse different analysis or build boundaries."""
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
import compiler_report as report


def sample(lang, values, boundary="direct"):
    return dict(workload="hello", metric="check", compiler=lang, n=1,
                boundary=boundary, ns=values)


class Summary(unittest.TestCase):
    def test_local_run_downloads_use_its_own_data(self):
        with TemporaryDirectory() as tmp:
            dest = Path(tmp) / "results" / "local run"
            page = Path(tmp) / "reports" / dest.name
            report.export({"test": [sample("tep", [1]*20)]}, dest, page)
            for name in ("index.html", "REPORT.md"):
                text = (page / name).read_text()
                for file in ("measurements.csv", "raw.json.gz"):
                    self.assertIn("../../results/local%20run/" + file, text)

    def test_no_verdict_for_small_samples(self):
        g, = report.group({"test": [sample("tep", [10]*20), sample("gcc", [30]*19)]})
        self.assertEqual(g["rival"]["status"], "exploratory")
        self.assertIsNone(g["history"])

    def test_fastest_includes_uncertainty_in_selection(self):
        g, = report.group({"test": [sample("tep", [10]*20), sample("gcc", [12]*20),
                                   sample("clang", [8]*9+[13]*11), sample("rustc", [50]*20)]})
        self.assertEqual(g["rival"]["against"], "gcc")
        self.assertEqual(g["rival"]["lo"], .8)
        self.assertEqual(g["rival"]["status"], "inconclusive")

    def test_separate_project_and_direct(self):
        groups = report.group({"test": [sample("tep", [20]*20), sample("tep1", [10]*20),
                                        sample("make", [1]*20, "project")]})
        self.assertEqual(len(groups), 2)
        self.assertEqual(groups[0]["history"]["status"], "slower")
        self.assertIsNone(groups[0]["rival"])

    def test_duplicate_rows_are_not_pooled(self):
        row = sample("tep", [1]*20)
        with self.assertRaises(ValueError):
            report.group({"test": [row], "other": [row]})

    def test_missing_hardware_observation(self):
        raw = {"census": {"observations": [{"compiler": "tep", "hardware": None,
                                             "syscalls": {"check": {"opens": 12}}}]}}
        self.assertEqual(report.census(raw)["check"]["tep"], {"opens": 12})


if __name__ == "__main__":
    unittest.main()
