"""Compare UTF-8 text operations, including observable allocation capacities."""
import json
from pathlib import Path
import random
import subprocess
import sys
import tempfile

rng = random.Random(90317)
alphabet = "aabc;λπ🐍🪁é\u0301"


def word(n):
    return "".join(rng.choices(alphabet, k=rng.randrange(n)))


def literal(text):
    return json.dumps(text, ensure_ascii=False)


source = """fn exercise(t: &str, old: &str, new: &str):
    let replaced = t.replace(old, new)
    print(replaced)
    print(replaced.capacity())
    print(t.find(old).unwrap_or(usize.MAX))
    print(t.rfind(old).unwrap_or(usize.MAX))
    print(t.contains(old))
    let parts = t.split(old)
    print(parts.len())
    for part in &parts:
        print(*part)
    let limited = t.splitn(2, old)
    print(limited.len())
    for part in &limited:
        print(*part)

fn main():
"""
checks = []
for i in range(128):
    text = word(100)
    start = rng.randrange(len(text) + 1)
    old = word(6) if i % 2 else text[start:start+rng.randrange(5)]
    replacement = word(8)
    source += f"    exercise({literal(text)}, {literal(old)}, {literal(replacement)})\n"
    pieces = text.split(old) if old else ["", *text, ""]
    limited = text.split(old, 1) if old else ["", text]
    checks.append([text.replace(old, replacement), None,
                   str(text.encode().find(old.encode()) % 2**64),
                   str(text.encode().rfind(old.encode()) % 2**64),
                   str(old in text).lower(), str(len(pieces)), *pieces,
                   str(len(limited)), *limited])
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "text.tep"
    path.write_text(source)
    results = []
    for compiler in sys.argv[1:]:
        result = subprocess.check_output([compiler, "run", path, "--release"], text=True)
        lines = iter(result.splitlines())
        for i, row in enumerate(checks):
            for item in row:
                actual = next(lines)
                if item is not None and item != actual:
                    raise ValueError((i, item, actual))
        if next(lines, None) is not None:
            raise ValueError("unexpected output")
        results.append(result)
    if len(set(results)) != 1:
        raise ValueError("output or capacity mismatch between compilers")
print("128 Unicode cases matched Python and baseline output including capacities")
