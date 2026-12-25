"""Run every standalone example with the checked VM and both native profiles."""
import subprocess
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
tep = root / "target/release/tep"
with tempfile.TemporaryDirectory() as tmp:
    examples = root / "examples"
    folder = examples / "metaprogramming"
    sources = [*examples.glob("*.tep"), *(p for p in folder.glob("*.tep") if p.name not in ("wasm.tep", "config.tep"))]
    for source in sorted(sources):
        results = []
        for args in (["interpret"], ["run"], ["run", "--release"]):
            proc = subprocess.run([tep, *args, source], cwd=tmp, capture_output=True, timeout=60)
            results.append((proc.returncode, proc.stdout, proc.stderr))
        if len(set(results)) != 1 or any(b"error[" in result[2] for result in results):
            raise RuntimeError((source.name, results))
        print(f"matched {source.relative_to(examples)} (exit {results[0][0]})")
