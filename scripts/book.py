#!/usr/bin/env python3
"""Execute the standalone programs in the beginner book on the native host."""
from pathlib import Path
import os
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
tep = Path(os.environ.get("TEP", root / "target/debug/tep")).resolve()
expected = ["20 C / 68 F", "-40 C / -40 F\n0 C / 32 F\n20 C / 68 F\n100 C / 212 F",
            "First warm reading was 23 C", "Roof recorded 20 C\nRoof recorded 20 C",
            "2 warm readings", "68", "20", "20", "32"]
book = (root / "docs/guide/book.md").read_text()
with tempfile.TemporaryDirectory() as tmp:
    for i, (block, output) in enumerate(zip(book.split("```tep\n")[1:], expected, strict=True)):
        path = Path(tmp) / f"chapter_{i}.tep"
        code = block.split("```")[0]
        path.write_text(code)
        actual = subprocess.check_output([tep, "run", path], text=True)
        if actual != output + "\n":
            raise ValueError(f"{path.name}: {actual!r} != {output!r}")
        if '\ntest "' in code:
            subprocess.run([tep, "test", path], check=True)
    print(f"{len(expected)} book programs passed")
