#!/usr/bin/env python3
"""Compare edit sequences to fresh dev.1 and candidate builds at identical source paths."""
import argparse
from contextlib import contextmanager
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import shutil
import subprocess as sp
from tempfile import TemporaryDirectory

from competition_sources import ROOT, sources

SEED = 90317


@dataclass
class Edit:
    name: str
    source: str
    expected: str | None = None  # None means rejection
    flags: tuple = ()
    modules: dict | None = None


def suite(trials):
    hello = 'fn main():\n    print("λ🙂")\n'
    yield Edit("empty", "")
    yield Edit("unicode", hello, "λ🙂\n")
    yield Edit("same length", hello.replace("λ", "π"), "π🙂\n")
    yield Edit("different length", hello.replace("λ", "alpha"), "alpha🙂\n")
    yield Edit("shifted lines", "# λ\n\n" + hello, "λ🙂\n")
    yield Edit("shifted columns", "# λ\n\n" + hello.replace("print(", "print(  "), "λ🙂\n")
    yield Edit("trailing comment", hello.rstrip() + "  # λ🙂\n", "λ🙂\n")
    yield Edit("bad syntax", hello.replace(")", "", 1))
    yield Edit("bad type", hello + "    let bad: i32 = true\n")
    yield Edit("repair", hello, "λ🙂\n")
    yield Edit("unused invalid public declaration", hello + "pub fn wrong() -> i32:\n    return false\n")
    yield Edit("prelude name collision", "struct Option:\n    value: i32\n" + hello)
    yield Edit("deferred layout diagnostic",
               "const W: usize = size_of(Ordering)\nstruct Aardvark:\n    x: [u8; W]\n"
               "    x: i32\nstruct Bat:\n    x: Unknown\n" + hello)
    for ty in ["Option[&'static i32]", "SliceIter['static, i32]"]:
        yield Edit("callback layout " + ty, f"struct Aardvark:\n    cb: fn() -> {ty}\n" + hello, "λ🙂\n")
    for n in [47, 48, 49]:
        chain = ""
        for i in range(n):
            nxt = f"Aard{i+1:02}" if i + 1 < n else "Ordering"
            chain += f"const W{i}: usize = size_of({nxt})\nstruct Aard{i:02}:\n    x: [u8; W{i}]\n"
        yield Edit(f"layout round {n}", chain + hello, "λ🙂\n" if n == 47 else None)
    yield Edit("overridden print", "fn print(x: i32):\n    let _ = x\nfn main():\n    print(5)\n", "")
    shadow = "fn main():\n    let v = 10\n    if true:\n        let v = 20\n        print(v)\n    print(v)\n"
    yield Edit("shadow warning", shadow, "20\n10\n")
    yield Edit("moved warning", "# 🙂\n" + shadow, "20\n10\n")
    yield Edit("duplicate local", shadow + "    let v = 30\n")
    config = """@cfg("wide")
const WIDTH: usize = 8
@cfg_not("wide")
const WIDTH: usize = 4
fn main():
    print(WIDTH)
"""
    for flags, width in [((), 4), (("--cfg", "wide"), 8), (("--release",), 4),
                         (("--target-cpu", "baseline"), 4), ((), 4)]:
        yield Edit(f"configuration {flags}", config, f"{width}\n", flags)
    for change in [(), ("generic",)]:
        files, answer = sources("generics", "tep", 8, change)
        yield Edit(f"generic {change}", files["src/main.tep"], answer.decode())
    for op, answer in [("*", 49), ("+", 14)]:
        yield Edit(f"macro {op}", f"macro apply(v: expr) = v {op} v\nfn main():\n    print(apply!(7))\n",
                   f"{answer}\n")
    for op, answer in [("+", 17), ("-", 11)]:
        yield Edit(f"trait {op}", f"""trait Shift:
    fn offset(self) -> i32
impl Shift for i32:
    fn offset(self) -> i32:
        return self {op} 3
fn main():
    let v: i32 = 14
    print(v.offset())
""", f"{answer}\n")
    for changes in [(), ("private",), ("signature",), ()]:
        files, answer = sources("arithmetic", "tep", 1, changes)
        yield Edit(f"function {changes}", files["src/main.tep"], answer.decode())
    entry = "import package.helper\n\nfn main():\n    print(helper.value())\n"
    for name, value, valid in [("helper", 41, True), ("helper", 42, True), ("helper", None, False),
                               ("helper", 42, True), ("other", 43, False), ("other", 43, True)]:
        mods = {} if value is None else {name: f"pub fn value() -> i32:\n    return {value}\n"}
        src = entry.replace("helper", name) if valid else entry
        yield Edit(f"module {name} {value} {valid}", src, f"{value}\n" if valid else None,
                   modules=mods)

    rng = random.Random(SEED)
    for i in range(trials):
        n = rng.choice([1, 2, 8, 32, 127, 256])
        moved, read = rng.randrange(n), rng.randrange(n)
        if i % 2:
            read = moved
        field, use = rng.choice("ab"), rng.choice("ab")
        repair = rng.random() < 0.25
        text = ("struct Owner:\n    i: i32\nstruct Pair:\n    a: Owner\n    b: Owner\n"
                "fn exercise(flag: bool):\n")
        for j in range(n):
            text += f"    var x{j} = Pair(a=Owner(i={j}), b=Owner(i={j+1}))\n"
        text += f"    if flag:\n        drop(x{moved}.{field})\n"
        if repair:
            text += f"        x{moved}.{field} = Owner(i=77)\n"
        text += f"    print(x{read}.{use}.i)\nfn main():\n    exercise(true)\n"
        same = moved == read and field == use
        answer = 77 if same else read + int(use == "b")
        yield Edit(f"projection {i} n={n}", text, None if same and not repair else f"{answer}\n")


def run(command, cwd, storage):
    env = dict(os.environ, XDG_CACHE_HOME=str(storage / "cache"), TEP_HOME=str(storage / "home"))
    proc = sp.run(command, cwd=cwd, env=env, capture_output=True, timeout=120)
    return proc.returncode, proc.stdout, proc.stderr


@contextmanager
def empty_products(root):
    # Keep the absolute source path fixed, even for JSON diagnostics and DWARF.
    build, saved = root / "build", root / "saved"
    if build.exists():
        build.rename(saved)
    try:
        with TemporaryDirectory(dir=root) as clean:
            yield Path(clean)
    finally:
        if build.exists():
            shutil.rmtree(build)
        if saved.exists():
            saved.rename(build)


def equal(label, reference, current):
    if reference != current:
        if isinstance(reference, bytes) and isinstance(current, bytes):
            i = next((i for i, (a, b) in enumerate(zip(reference, current)) if a != b),
                     min(len(reference), len(current)))
            raise ValueError((label, i, reference[i:i+250], current[i:i+250]))
        raise ValueError((label, repr(reference)[:500], repr(current)[:500]))


def compare(edit, root, tools):
    common = ["build", "--color", "never", *edit.flags]
    source = root / "main.tep"
    if edit.modules is not None:
        (root / "tep.toml").write_text('[package]\nname="trial"\nversion="1.0.0"\nedition="1"\n')
        folder = root / "src"
        folder.mkdir(exist_ok=True)
        for path in folder.glob("*.tep"):
            if path.stem != "main" and path.stem not in edit.modules:
                path.unlink()
        for name, data in edit.modules.items():
            (folder / (name + ".tep")).write_text(data)
        source = folder / "main.tep"
        common.append("--offline")
    else:
        common.append(source)
    previous = source.stat() if source.exists() else None
    source.write_text(edit.source)
    if previous and previous.st_size == source.stat().st_size:
        os.utime(source, ns=(previous.st_atime_ns, previous.st_mtime_ns))
    status = int(edit.expected is None)
    record = dict(name=edit.name, status=status, source=sha256(edit.source.encode()).hexdigest())
    for emit in (["mir"] if status else ["mir", "ir"]):
        outputs = []
        for tool in tools:
            with empty_products(root) as fresh:
                outputs.append(run([tool, *common, "--emit", emit], root, fresh))
        for name, left, right in zip(("status", "stdout", "stderr"), *outputs):
            equal(f"{edit.name} {emit} {name}", left, right)
        if outputs[0][0] != status:
            raise ValueError((edit.name, outputs[0][0], outputs[0][2][:500]))
        if not status:
            if not outputs[0][1]:
                raise ValueError(f"{edit.name} empty {emit}")
            record[emit] = sha256(outputs[0][1]).hexdigest()

    def build(tool, products):
        output = products / "trial"
        old = output.read_bytes() if output.exists() else None
        event = run([tool, *common, "--message-format", "json", "-o", output], root, products)
        if event[0] != status:
            raise ValueError((edit.name, event))
        if status:
            equal(edit.name + " rejected build", old, output.read_bytes() if output.exists() else None)
            if not (event[1] or event[2]):
                raise ValueError(f"missing diagnostic for {edit.name}")
            return event, None, None
        equal(edit.name + " execution", (0, edit.expected.encode(), b""), run([output], root, products))
        lines = sp.check_output(["readelf", "-x", ".debug_line", output])
        if b"0x" not in lines:
            raise ValueError(f"missing debug lines for {edit.name}")
        return event, lines, sha256(output.read_bytes()).hexdigest()

    with empty_products(root) as fresh:
        ref, ref_lines, _ = build(tools[0], fresh)
    with empty_products(root) as fresh:
        clean, clean_lines, digest = build(tools[1], fresh)
    equal(edit.name + " clean diagnostic", ref, clean)
    equal(edit.name + " clean DWARF lines", ref_lines, clean_lines)
    persistent = root / "incremental"
    persistent.mkdir(exist_ok=True)
    for mode in ("edit", "repeat"):
        actual, lines, binary = build(tools[1], persistent)
        equal(edit.name + " " + mode + " diagnostic", ref, actual)
        equal(edit.name + " " + mode + " DWARF lines", clean_lines, lines)
        equal(edit.name + " " + mode + " executable", digest, binary)
    record["diagnostics"] = sha256(ref[1] + ref[2]).hexdigest()
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, default=ROOT / "target/dev2/tep1")
    parser.add_argument("--candidate", type=Path, default=ROOT / "target/release/tep")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--trials", type=int, default=64, help="seeded cases in addition to fixed edits")
    args = parser.parse_args()
    if args.trials < 0 or (args.out and args.out.exists()):
        parser.error("use a nonnegative trial count and a fresh output path")
    tools = [args.baseline.resolve(), args.candidate.resolve()]
    rows = []
    with TemporaryDirectory() as tmp:
        for edit in suite(args.trials):
            root = Path(tmp) / ("project" if edit.modules is not None else "single")
            root.mkdir(exist_ok=True)
            rows.append(compare(edit, root, tools))
    if args.out:
        meta = [dict(version=sp.check_output([tool, "--version"], text=True).strip(),
                     digest=sha256(tool.read_bytes()).hexdigest()) for tool in tools]
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("x") as out:
            json.dump(dict(seed=SEED, tools=meta, edits=rows), out, indent=2)
            out.write("\n")
    invalid = sum(row["status"] for row in rows)
    print(f"{len(rows)-invalid} valid and {invalid} rejected edits matched (including repeats)")


if __name__ == "__main__":
    main()
