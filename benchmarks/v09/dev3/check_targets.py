"""Verify the optimized reduction and compile a native object for every target."""
import argparse
from pathlib import Path
import subprocess as sp
from tempfile import TemporaryDirectory


def check(tep, work):
    source = Path(__file__).resolve().parent / "reduction/sum.tep"
    targets = sp.check_output([tep, "target", "list"], text=True).splitlines()
    if not targets:
        raise ValueError("no targets")
    for row in targets:
        target = row.split()[0]
        out = work / target
        cmd = [tep, "build", source, "--release", "--lib", "--target", target, "--out-dir", out]
        sp.run([*cmd, "--emit", "ir"], check=True)
        ir = out / "sum.ll"
        sp.run(["opt", "-passes=verify", "-disable-output", ir], check=True)
        versions = sum(line.startswith("fast") for line in ir.read_text().splitlines())
        if versions < 2:
            raise ValueError(f"{target} missing a proven loop")
        sp.run([*cmd, "--emit", "obj"], check=True)
        obj = out / "sum.o"
        sp.run(["llvm-readobj", "--file-headers", obj], check=True, stdout=sp.DEVNULL)
        print(target, versions, obj.stat().st_size, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tep", type=Path, default=Path("target/release/tep"))
    with TemporaryDirectory() as directory:
        check(parser.parse_args().tep.resolve(), Path(directory))
