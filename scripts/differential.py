"""Run every standalone example with the checked VM and both native profiles."""
import subprocess
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
tep = root / "target/release/tep"
with tempfile.TemporaryDirectory() as tmp:
    for source in sorted((root / "examples").glob("*.tep")):
        results = []
        for args in (["interpret"], ["run"], ["run", "--release"]):
            proc = subprocess.run([tep, *args, source], cwd=tmp, capture_output=True, timeout=60)
            results.append((proc.returncode, proc.stdout, proc.stderr))
        if len(set(results)) != 1 or any(b"error[" in result[2] for result in results):
            raise RuntimeError((source.name, results))
        print(f"matched {source.name} (exit {results[0][0]})")
