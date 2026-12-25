#!/usr/bin/env python3
"""Linux compiler and project-build comparison. See competition.md for boundaries."""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import shlex
import shutil
import subprocess as sp
import sys
from tempfile import TemporaryDirectory

from competition_sources import APPS, CASES, ROOT, SUITE, sources

sys.path.insert(0, str(SUITE / "harness"))
import apps
from measure import ORDER, ordered

TEP = {"tep08": ROOT / "target/v09/baseline/release/tep",
       "tep1": ROOT / "target/dev2/tep1", "tep": ROOT / "target/release/tep"}
DIRECT = (*TEP, "gcc", "clang", "rustc")
PROJECT = (*TEP, "make", "cargo")
EDITS = ("unchanged", "comment", "private", "signature", "generic", "dependency", "relink")
METRICS = ("startup", "diagnostic", "check", "object", "link", "clean_dev", "clean_release",
           "project_dev", "project_release", *EDITS)
DEFAULT = ("startup", "diagnostic", "check", "object", "link", "clean_dev", "clean_release",
           "project_dev", "unchanged")
LANG = {"gcc": "c", "clang": "c", "make": "c", "rustc": "rs", "cargo": "rs",
        **dict.fromkeys(TEP, "tep")}
CFLAGS = ["-std=c17", "-g", "-ffp-contract=off", "-ffunction-sections", "-fdata-sections"]
LINK = ["-Wl,--gc-sections", "-pthread", "-lm", "-ldl"]


def c_flags(case, release):
    pkg = {"wordfreq": "glib-2.0", "search": "glib-2.0", "jsonfmt": "yyjson"}.get(case)

    def flags(option):
        if not pkg:
            return []
        return shlex.split(sp.check_output(["pkg-config", option, pkg], text=True))

    return ([*CFLAGS, "-O3" if release else "-O0", *flags("--cflags")],
            [*LINK, *flags("--libs")])


def write_sources(path, files):
    for rel, source in files.items():
        src = path / rel
        # Preserve mtimes of every untouched input for Make and Cargo.
        if not src.exists() or src.read_text() != source:
            src.parent.mkdir(exist_ok=True, parents=True)
            src.write_text(source)


def project_files(case, lang, n, files, release):
    if lang == "c":
        flags, libs = c_flags(case, release)
        objects, archive = [], []
        for file in files:
            obj = file[:-2] + ".o"
            if case == "packages" and file.startswith("helper"):
                lib = file.split("/")[0] + "/lib.a"
                archive.append(f"{lib}: {obj}\n\tar rcs $@ $<\n")
                obj = lib
            objects.append(obj)
        rules = [f"trial: {' '.join(objects)}\n\tgcc $^ {shlex.join(libs)} -o $@\n",
                 f"%.o: %.c\n\tgcc {shlex.join(flags)} -c $< -o $@\n", *archive]
        return {"Makefile": "".join(rules)}

    rust = lang == "rs"
    manifest = "Cargo.toml" if rust else "tep.toml"
    edition = "2024" if rust else "1"

    def package(name):
        return f'[package]\nname="{name}"\nversion="0.1.0"\nedition="{edition}"\n'

    root, deps, extra = "", "", {}
    workspace = "[workspace]\n"
    if case == "packages":
        root = "app/"
        names = [f"helper{i}" for i in range(n)]
        workspace += f'members={json.dumps(["app", *names])}\n'
        for name in names:
            extra[f"{name}/{manifest}"] = package(name)
            deps += f'{name}={{path="../{name}"}}\n'
    if rust:
        workspace += 'resolver="3"\n[profile.release]\ndebug=2\n'
        if case == "jsonfmt":
            deps += 'serde_json="1"\n'
    extra[root + manifest] = package("trial") + "[dependencies]\n" + deps
    if root:
        extra[manifest] = workspace
    elif rust:
        extra[manifest] += workspace
    return extra


def project_build(compiler, tool, case, release):
    select = ["--package", "trial"] if case == "packages" else []
    profile = ["--release"] if release else []
    if compiler in TEP:
        return [tool, "build", "--offline", *select, *profile, "-o", "trial"], "trial"
    if compiler == "cargo":
        folder = "release" if release else "debug"
        return [tool, "build", "--offline", "-q", *select, *profile], f"target/{folder}/trial"
    return [tool, "-s"], "trial"


def direct_build(compiler, tool, case, metric):
    release = metric in ("clean_release", "object", "link")
    check = metric in ("check", "diagnostic")
    obj = metric == "object"
    src = f"src/main.{LANG[compiler]}"
    if metric == "link":
        if compiler in TEP:
            return ["clang", "trial.o", "../host.o", *LINK, "-o", "trial"]
        return [tool, "trial.o", *c_flags(case, release)[1], "-o", "trial"]
    if compiler in TEP:
        if check:
            return [tool, "check", src]
        return [tool, "build", src, *(["--release"] if release else []),
                *(["--emit", "obj", "-o", "trial.o"] if obj else ["-o", "trial"])]
    if compiler == "rustc":
        emit = ["--emit=metadata"] if check else (
            ["--emit=obj", "-Ccodegen-units=1", "-o", "trial.o"] if obj else ["-o", "trial"])
        return [tool, "--edition=2024", "-Cdebuginfo=2", "-Copt-level=" + ("3" if release else "0"),
                src, *emit]
    flags, libs = c_flags(case, release)
    emit = ["-fsyntax-only"] if check else (["-c", "-o", "trial.o"] if obj else [*libs, "-o", "trial"])
    return [tool, *flags, src, *emit]


@dataclass
class Fixture:
    case: str
    n: int
    cwd: Path
    argv: tuple = ()
    stdin: bytes = b""
    expected: bytes | None = None

    @classmethod
    def prepare(cls, path, case, n):
        if case not in APPS:
            return cls(case, n, path)
        path.mkdir()
        count, args, stdin, expected = apps._fixture(case, path, 1)
        return cls(case, count, path, tuple(args), stdin[0].read_bytes() if stdin else b"", expected)


def observe(launcher, command, cwd, diagnostic=False, stdin=b"", expected=b""):
    mode = "diagnostic" if diagnostic else "normal"
    p = sp.run([launcher, mode, *command], cwd=cwd, capture_output=True, input=stdin, timeout=600)
    err, marker, trailer = p.stderr.rpartition(b"\nTEP_OBS ")
    if p.returncode or not marker or p.stdout != expected:
        raise ValueError((command, p.returncode, p.stdout[:200], p.stderr[:2000]))
    if diagnostic and b"error" not in err:
        raise ValueError((command, "expected a compiler error", err[:500]))
    wall, cpu, peak, first = map(int, trailer.split())
    return dict(ns=first if diagnostic else wall, cpu_ns=cpu, peak_kib=peak,
                **({"exit_ns": wall} if diagnostic else {}))


class Trial:
    def __init__(self, lab, options, rows, tools, fixture, compiler, iteration, order):
        self.lab, self.options, self.rows, self.tools = lab, options, rows, tools
        self.fixture, self.compiler = fixture, compiler
        self.iteration, self.order = iteration, order
        self.lang = LANG[compiler]
        self.tool = tools[compiler]["path"]

    def record(self, boundary, metric, files, command, result, expected=None):
        if self.iteration < 0:
            return
        case, n = self.fixture.case, self.fixture.n
        key = (case, n, metric, self.compiler)
        if key not in self.rows:
            src = "".join(files.values()).encode()
            self.rows[key] = dict(
                workload=case, n=n, metric=metric, compiler=self.compiler, boundary=boundary,
                command=command, source_bytes=len(src), lines=src.count(b"\n"),
                source_digest=sha256(src).hexdigest(),
                expected_digest=sha256(expected).hexdigest() if expected is not None else None,
                tool=self.tools[self.compiler], cpus=sorted(os.sched_getaffinity(0)),
                order_seed=ORDER, warmups=self.options.warmup, **{k: [] for k in (*result, "order")})
        row = self.rows[key]
        for field, value in result.items():
            row[field].append(value)
        row["order"].append(self.order)

    def build(self, path, boundary, metric, files, command, output, answer):
        data = observe(self.lab / "launch", command, path, diagnostic=metric == "diagnostic")
        fixture = self.fixture
        if fixture.expected is not None:
            answer = fixture.expected
        if output:
            binary = path / output
            data["binary_bytes"] = binary.stat().st_size
            if metric == "object":
                with binary.open("rb") as obj:
                    # All tested targets here are native little-endian Linux ELF.
                    header = obj.read(18)
                if header[:4] != b"\x7fELF" or header[16:] != b"\x01\x00":
                    raise ValueError("expected an ELF relocatable object")
            else:
                if fixture.case in APPS and self.iteration == -1:
                    apps._errors(fixture.case, fixture.cwd, {self.compiler: binary})
                runtime = observe(self.lab / "launch", [binary, *fixture.argv], fixture.cwd,
                                  stdin=fixture.stdin, expected=answer)
                if metric.startswith(("clean_", "project_")) and metric in self.options.metrics:
                    self.record(boundary, "run_" + metric, files, [output, *fixture.argv],
                                runtime, answer)
        if metric in self.options.metrics:
            self.record(boundary, metric, files, command, data, answer if output else None)

    def run(self, group, path):
        case, n = self.fixture.case, self.fixture.n
        if group == "startup":
            command = [self.tool, "--version"]
            data = observe(self.lab / "launch", command, path,
                           expected=self.tools[self.compiler]["version"].encode())
            self.record("driver", group, {}, command, data)
            return
        edits = {"diagnostic"} if group == "diagnostic" else set()
        files, answer = sources(case, self.lang, n, edits)
        write_sources(path, files)
        if not group.startswith("project_"):
            command = direct_build(self.compiler, self.tool, case, group)
            output = None if group in ("check", "diagnostic") else (
                "trial.o" if group == "object" else "trial")
            self.build(path, "direct", group, files, command, output, answer)
            if group == "object" and "link" in self.options.metrics and self.lang != "rs":
                command = direct_build(self.compiler, self.tool, case, "link")
                self.build(path, "direct", "link", files, command, "trial", answer)
            return

        release = group == "project_release"
        write_sources(path, project_files(case, self.lang, n, files, release))
        if case == "jsonfmt" and self.compiler == "cargo":
            shutil.copyfile(ROOT / "Cargo.lock", path / "Cargo.lock")
        command, output = project_build(self.compiler, self.tool, case, release)
        self.build(path, "project", group, files, command, output, answer)
        if not release:
            for edit in edits_for(case, self.compiler, self.options.metrics):
                if edit == "relink":
                    (path / output).unlink()
                elif edit != "unchanged":
                    edits.add(edit)
                    files, answer = sources(case, self.lang, n, edits)
                    write_sources(path, files)
                self.build(path, "project", edit, files, command, output, answer)


def edits_for(case, compiler, metrics):
    supported = {"unchanged", "comment"}
    if case == "arithmetic":
        supported.update(("private", "signature"))
    if case == "generics":
        supported.add("generic")
    if case in ("modules", "packages"):
        supported.add("dependency")
    if compiler == "make":
        supported.add("relink")
    return [edit for edit in EDITS if edit in metrics and edit in supported]


def groups(case, compiler, metrics):
    if case == "driver":
        if "startup" in metrics:
            yield "startup"
        return
    if compiler in DIRECT and case not in ("modules", "packages"):
        if compiler == "rustc" and case == "jsonfmt":
            return  # serde_json needs a package build
        for group in ("diagnostic", "check", "object", "clean_dev", "clean_release"):
            if group in metrics or (group == "object" and "link" in metrics and compiler != "rustc"):
                yield group
    if compiler in PROJECT:
        if "project_dev" in metrics or edits_for(case, compiler, metrics):
            yield "project_dev"
        if "project_release" in metrics:
            yield "project_release"


def cases(options):
    if "startup" in options.metrics:
        yield "driver", 1
    for case in options.cases:
        if case == "scale":
            for n in options.lines:
                yield case, n
        else:
            yield case, {"generics": options.instances, "modules": options.modules,
                         "packages": options.modules}.get(case, 1)


def run(lab, options):
    os.environ.update(LC_ALL="C", TEP_HOME=str(lab / "home"), XDG_CACHE_HOME=str(lab / "cache"))
    for var in ("CARGO_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
                "TEP_CLANG", "MAKEFLAGS", "CARGO_BUILD_TARGET_DIR"):
        os.environ.pop(var, None)
    if options.cpu:
        os.sched_setaffinity(0, options.cpu)
    sp.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-O2",
            Path(__file__).with_name("competition_launch.c"), "-o", lab / "launch"], check=True)
    tools = {}
    for compiler in options.compilers:
        tool = str(getattr(options, compiler).resolve()) if compiler in TEP else shutil.which(compiler)
        if tool is None:
            raise FileNotFoundError(compiler)
        tools[compiler] = dict(path=tool, version=sp.check_output([tool, "--version"]).decode(),
                               sha256=sha256(Path(tool).read_bytes()).hexdigest())
        base = lab / compiler
        base.mkdir()
        if compiler in TEP and "link" in options.metrics:
            ref = {"tep08": options.reference08, "tep1": options.reference1, "tep": ROOT}[compiler]
            sp.run(["clang", "-std=c17", "-O2", "-pthread", "-fPIC", "-ffunction-sections",
                    "-fdata-sections", "-c", ref / "runtime/host.c", "-o", base / "host.o"], check=True)
    rng = random.Random(ORDER)
    rows = {}
    for case, n in cases(options):
        fixture = Fixture.prepare(lab / case, case, n)
        if case not in APPS:
            fixture.cwd.mkdir(exist_ok=True)
        print(f"Testing {case} n={fixture.n}", flush=True)
        for order, (index, compiler) in enumerate(ordered(tools, options.trials + options.warmup, rng)):
            trial = Trial(lab, options, rows, tools, fixture, compiler, index - options.warmup, order)
            for group in groups(case, compiler, options.metrics):
                with TemporaryDirectory(dir=lab / compiler) as folder:
                    trial.run(group, Path(folder))
    if not rows or any(len(row["ns"]) != options.trials for row in rows.values()):
        raise ValueError("no eligible metrics or incomplete trial set")
    for tool in tools.values():
        if sha256(Path(tool["path"]).read_bytes()).hexdigest() != tool["sha256"]:
            raise ValueError(f"driver changed during measurement: {tool['path']}")
    return list(rows.values())


def positive(value):
    n = int(value)
    if n < 1:
        raise argparse.ArgumentTypeError("expected positive integer")
    return n


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--trials", type=positive, default=20)
    p.add_argument("--warmup", type=positive, default=2)
    p.add_argument("--cpu", type=int, nargs="+")
    p.add_argument("--cases", nargs="+", choices=CASES, default=["hello"])
    p.add_argument("--metrics", nargs="+", choices=(*METRICS, "all"), default=DEFAULT)
    p.add_argument("--compilers", nargs="+", choices=tuple(LANG), default=[*DIRECT, "make", "cargo"])
    p.add_argument("--lines", type=positive, nargs="+", default=[10, 100, 1000])
    p.add_argument("--instances", type=positive, default=128)
    p.add_argument("--modules", type=positive, default=8)
    for compiler, path in TEP.items():
        p.add_argument(f"--{compiler}", type=Path, default=path)
    p.add_argument("--reference08", type=Path, default=ROOT / "target/v09/reference")
    p.add_argument("--reference1", type=Path, default=ROOT / "target/dev2/reference")
    args = p.parse_args()
    if "all" in args.metrics:
        args.metrics = METRICS
    if args.out.exists():
        p.error("use a fresh output path")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as work:
        rows = run(Path(work), args)
    with args.out.open("x") as out:
        json.dump(rows, out, indent=2)
        out.write("\n")
    print(f"Wrote {len(rows)} rows to {args.out}")


if __name__ == "__main__":
    main()
