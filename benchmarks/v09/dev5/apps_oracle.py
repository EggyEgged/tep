"""Compare full process results for streaming codecs, four apps and JSON integer vectors."""
import argparse
import csv
import io
import json
from pathlib import Path
import random
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]


def app_inputs(rng):
    chars = 'abc ABC,"  λ\n\r\t🐍\0'
    def word():
        return ''.join(rng.choices(chars, k=rng.randrange(25)))

    for i in range(70):
        data = {word(): [word(), rng.randint(-1000, 1000), None, True]
                for _ in range(rng.randrange(1, 20))}
        source = json.dumps(data, indent=i % 4, ensure_ascii=bool(i % 2))
        yield "jsonfmt", source.encode()
        yield "jsonfmt", source[:rng.randrange(len(source))].encode()
        table = io.StringIO()
        writer = csv.writer(table)
        for _ in range(rng.randrange(1, 30)):
            writer.writerow([word(), rng.random(), rng.randrange(40), word()])
        raw = table.getvalue()
        yield "csvstats", raw.encode()
        yield "csvstats", raw[:rng.randrange(len(raw))].encode()
        yield "wordfreq", ' '.join(word() for _ in range(50)).encode()
        yield "calc", f"({i}.01 - ({i + 1}.00 * 0.125)) / 4\n1/0\n({i}\nquit\n".encode()

    for text in [b"", b"\n", b"\r", b"\xff", b'\x00', b"\r\n", b"\t \x0b \x0c\n", b"\xe0\x80\x80"]:
        for app in ["csvstats", "wordfreq", "jsonfmt", "calc"]:
            yield app, text
    for text in ['[1e999]', '[-0.0, 1e-99999, 1.25000]', '9'*308, '9'*309,
                 '{"a":1,"a":2,"\\u0061":3}', '"\\uD83D\\uDE00"', '"\\uDC00"',
                 '["x", "\\uD800\\u0000"]', '["x", "\\uD800"]', '["λ",\n"\\q"]',
                 '['*64 + '0' + ']'*64, '['*65 + '0' + ']'*65,
                 '[' + '0,'*99998 + '0]', '[' + '0,'*99999 + '0]',
                 '"'+('x'*4194302)+'"', '"'+('x'*4194303)+'"']:
        yield "jsonfmt", text.encode()
    yield "csvstats", (b'"new\nline \"\",",  -0.0 ,7.25\r\n'*131072)
    yield "wordfreq", ("A a a a B b b c c d\tλ\n"*65536).encode()
    yield "calc", b"+ "*65 + b"1\r\n1.0000000000000002\n(3+4)*0.5\n2+3"


def numbers(rng):
    candidates = ["", " ", "-", "00", "-01", "1.", "+2", "0x91", "λ", "2e309", "0.0", "true",
                  "null", '"1"', "[]", "{}", "1\v", "18446744073709551616", "-9223372036854775809"]
    candidates += [str(sign * (2**n + delta)) for n in (7, 8, 31, 32, 63, 64)
                   for sign in (-1, 1) for delta in (-1, 0, 1)]
    for text in candidates:
        yield text
        yield f"[{text}]"
    for _ in range(1000):
        fields = [str(rng.randrange(0, 256)) for _ in range(rng.randrange(1, 40))]
        if rng.random() < .8:
            fields[rng.randrange(len(fields))] = rng.choice(candidates)
        yield "\t[ " + ",\r\n".join(fields) + " ]\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, default=ROOT / "target/dev5/base")
    parser.add_argument("--candidate", type=Path, default=ROOT / "target/release/tep")
    args = parser.parse_args()
    rng = random.Random(90325)
    counts = {}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        for variant, root, compiler in [("old", args.base, args.base/"target/release/tep"),
                                        ("new", ROOT, args.candidate)]:
            (work/variant).mkdir()
            for app in ["wordfreq", "csvstats", "jsonfmt", "calc", "numbers"]:
                src = (ROOT/"tests/runtime/typed_numbers.tep" if app == "numbers"
                       else root/"examples/apps"/app/"src/main.tep")
                subprocess.run([compiler, "build", "--release", src, "-o", work/variant/app], check=True)

        def compare(app, argv, data=b""):
            def invoke(variant):
                run = subprocess.run([work/variant/app, *argv], cwd=work, input=data, capture_output=True,
                                     timeout=30)
                if run.returncode not in (0, 1):
                    raise RuntimeError((variant, app, run.returncode, run.stderr[:400]))
                return run.returncode, run.stdout, run.stderr
            old, new = invoke("old"), invoke("new")
            if old != new:
                raise AssertionError((app, counts, argv[:2], old[1][:240], new[1][:240], old[2], new[2]))
            counts[app] = counts.get(app, 0) + 1

        for app, data in app_inputs(rng):
            if app == "calc":
                compare(app, [], data)
            elif app == "jsonfmt":
                compare(app, [], data)
                compare(app, ["--compact"], data)
            else:
                (work/"source").write_bytes(data)
                compare(app, ["source"])
        corpus = list(numbers(rng))
        for start in range(0, len(corpus), 60):
            compare("numbers", corpus[start:start+60])
        counts["numeric_inputs"] = len(corpus)
        print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
