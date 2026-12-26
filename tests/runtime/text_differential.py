"""Compare CSV, JSON, HTTP and Unicode replacement with a frozen compiler on Linux."""
import argparse
import csv
import io
import itertools
import json
from pathlib import Path
import random
import subprocess
import tempfile


def cases():
    rng = random.Random(823389)

    def word(limit):
        return "".join(rng.choices('abab,:" \n\r\tλλ🐍', k=rng.randrange(limit)))

    for length in range(7):
        for chars in itertools.product('a",\r\n', repeat=length):
            yield "".join(chars)
    for i in range(600):
        yield word(100)
        buf = io.StringIO()
        writer = csv.writer(buf)
        width = rng.randrange(1, 20)
        for _ in range(rng.randrange(1, 12)):
            writer.writerow([word(25) for _ in range(width)])
        yield buf.getvalue()
        items = [word(rng.choice([50, 350])) for _ in range(rng.randrange(12))]
        yield json.dumps(items, ensure_ascii=i % 2 == 0)
        members = {word(20): word(50) for _ in range(rng.randrange(9))}
        yield json.dumps(members, ensure_ascii=i % 2 == 0)
        headers = "".join(f"X-{j}: β:TEST\t\r\n" for j in range(rng.randrange(12)))
        request = f"GET /?x=λ HTTP/1.1\r\n{headers}\r\n"
        yield request
        pos = rng.randrange(len(request))
        yield request[:pos] + word(8) + request[pos:]
    yield 'a,"b,b",λλ\r\n' * 2500
    yield "GET / HTTP/1.1\r\n" + "X: foo\r\n" * 101 + "\r\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default="target/dev4/base/target/release/tep")
    parser.add_argument("--candidate", default="target/release/tep")
    args = parser.parse_args()
    source = Path(__file__).with_suffix(".tep")
    with tempfile.TemporaryDirectory() as temp:
        base, candidate = Path(temp) / "base", Path(temp) / "candidate"
        for exe, compiler in [(base, args.base), (candidate, args.candidate)]:
            subprocess.run([compiler, "build", source, "--release", "-o", exe], check=True)

        def differs(batch):
            return subprocess.check_output([base, *batch]) != subprocess.check_output([candidate, *batch])

        inputs = cases()
        total = 0
        while batch := list(itertools.islice(inputs, 100)):
            if differs(batch):
                index = next((i for i, text in enumerate(batch) if differs([text])), None)
                raise RuntimeError(f"Mismatch in batch starting at {total}, offset {index}")
            total += len(batch)
        print(f"Matched {total} text inputs")


if __name__ == "__main__":
    main()
