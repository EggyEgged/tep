"""Component costs on a checked fixture with distinct generic instances."""
import os
import subprocess
from build import ROOT
from measure import ordered, finish
from phases import build_probe


def fixture(count):
    code = """trait Scalar:
    fn number(self) -> i32

impl Scalar for i32:
    fn number(self) -> i32:
        return self

fn identity[T](x: T) -> T:
    return x

"""
    for i in range(count):
        code += f"const C{i}: usize = ({i} + 1) * 7\nstruct Item{i}:\n    value: usize\n\n"
    code += "fn main():\n    var sum: usize = 0\n"
    for i in range(count):
        code += f"    let item{i} = identity(Item{i}(value=C{i}))\n    sum += item{i}.value\n"
    return code + "    print(sum)\n"


def run_semantics(path, compilers, reference, rng, args, data):
    path.mkdir()
    os.sched_setaffinity(0, args.cpus)
    probes = {lang: build_probe(reference if lang == "tep08" else ROOT,
                               ROOT / "target/v09/probes" / lang, semantic=True)
              for lang in compilers}
    os.sched_setaffinity(0, args.cpus[:1])
    for scale in args.sizes:
        count = 8 * scale
        source = path / f"instances{count}.tep"
        source.write_text(fixture(count))
        for compiler in compilers.values():
            got = subprocess.check_output([compiler, "run", source, "--release"])
            if got != f"{count*(count+1)*7//2}\n".encode():
                raise ValueError("wrong specialization result")
        results = {}
        for _, lang in ordered(probes, args.trials, rng):
            cmd = [probes[lang], source, str(count)]
            for line in subprocess.check_output(cmd, text=True, timeout=30).splitlines():
                name, elapsed, reps = line.split()
                row = results.setdefault(name, {k: dict(ns=[]) for k in compilers})
                row[lang]["ns"].append(int(elapsed) / int(reps))
        for name, row in results.items():
            n = count * 32 if name in ("unification", "trait_queries") else count
            data["rows"].append(finish(dict(group="compiler", category="F", profile="portable",
                                            name=name, n=n, results=row)))
            print(name, n, [round(x["stats"]["median"]) for x in row.values()], flush=True)
