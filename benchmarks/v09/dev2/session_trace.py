#!/usr/bin/env python3
"""Count successful body and parser reuse in complete LSP sessions with imports."""
import argparse
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from sessions import project, project_files, sources, write_sources
from competition_sources import ROOT


def trace(folder, driver):
    results = {}
    path = folder / "trace.json"
    os.environ.update(TEP_HOME=str(folder / "home"), XDG_CACHE_HOME=str(folder / "cache"),
                      TEP_PROFILE=str(path))
    for n in [8, 64]:
        root = folder / f"modules{n}"
        files, _ = sources("modules", "tep", n)
        files["src/main.tep"] += "    let value: i32 = 42\n    print(value)\n"
        write_sources(root, {**files, **project_files("modules", "tep", n, files, False)})
        path.unlink(missing_ok=True)
        project(driver, root, root / "src/main.tep")
        profile = json.loads(path.read_text())
        counts = profile["counters"]
        if counts.get("body_hit", 0) < 3*n or counts.get("parse_hit", 0) < 3*n:
            raise ValueError(f"unexpected recomputation at N={n}: {counts}")
        print(n, counts)
        results[n] = profile
    return dict(driver=sha256(driver.read_bytes()).hexdigest(), profiles=results)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    with TemporaryDirectory() as tmp:
        result = trace(Path(tmp), ROOT / "target/dev2/instrumented")
    with gzip.open(args.out, "xt") as out:
        json.dump(result, out)
