"""Fast fixture and scheduling checks. The smoke run exercises real compilers."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import competition as bench
from competition_oracle import suite
from competition_sources import APPS, CASES, sources


class Contracts(unittest.TestCase):
    def test_generated_answers_agree_for_each_edit(self):
        for case in set(CASES) - set(APPS):
            for n in (1, 2, 257):
                selected = []
                edits = bench.edits_for(case, "tep", bench.METRICS)
                for change in ("initial", *edits):
                    selected.append(change)
                    with self.subTest(case=case, n=n, change=change):
                        results = [sources(case, lang, n, selected) for lang in ("tep", "rs", "c")]
                        self.assertEqual(len({answer for _, answer in results}), 1)
                        for files, answer in results:
                            self.assertEqual(len(files), n + 1 if case in ("modules", "packages") else 1)
                            self.assertTrue(answer.endswith(b"\n"))
                        if change in ("unchanged", "comment"):
                            self.assertEqual(answer, previous)
                        elif change != "initial":
                            self.assertNotEqual(answer, previous)
                        previous = answer

    def test_compiler_boundaries(self):
        for compiler in ("gcc", "clang", "rustc"):
            self.assertFalse(list(bench.groups("hello", compiler, ["unchanged"])))
            self.assertFalse(list(bench.groups("modules", compiler, bench.METRICS)))
        self.assertEqual(list(bench.groups("arithmetic", "tep", ["private"])), ["project_dev"])
        self.assertEqual(list(bench.groups("hello", "gcc", ["link"])), ["object"])
        self.assertFalse(list(bench.groups("hello", "rustc", ["link"])))
        for compiler in ("cargo", "make"):
            self.assertFalse(list(bench.groups("hello", compiler, ["check", "clean_release"])))
        self.assertFalse(list(bench.groups("jsonfmt", "rustc", bench.METRICS)))

    def test_dependency_edit_only_touches_one_module(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            files, _ = sources("modules", "tep", 3)
            bench.write_sources(root, files)
            before = {key: (root / key).stat().st_mtime_ns for key in files}
            changed, _ = sources("modules", "tep", 3, ["dependency"])
            bench.write_sources(root, changed)
            self.assertEqual([key for key in files if changed[key] != files[key]], ["src/helper0.tep"])
            for key, value in changed.items():
                if value == files[key]:
                    self.assertEqual((root / key).stat().st_mtime_ns, before[key])

    def test_application_fixtures(self):
        with TemporaryDirectory() as tmp:
            for case in APPS:
                fixture = bench.Fixture.prepare(Path(tmp) / case, case, 1)
                self.assertTrue(fixture.expected)
                for lang in ("c", "rs", "tep"):
                    files, _ = sources(case, lang, fixture.n)
                    self.assertTrue(files[f"src/main.{lang}"])

    def test_oracle_includes_both_outcomes(self):
        for scenarios in (list(suite(0)), list(suite(64))[len(list(suite(0))):]):
            self.assertEqual({edit.expected is None for edit in scenarios}, {True, False})


if __name__ == "__main__":
    unittest.main()
