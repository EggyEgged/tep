#!/usr/bin/env python3
"""Time increments after opening a project or loading REPL declarations on Linux."""
import argparse
import json
import os
from pathlib import Path
import random
from tempfile import TemporaryDirectory
from time import perf_counter_ns as now

from competition import TEP, project_files, write_sources
from competition_sources import sources, scale
from editor import session, frame, rpc
from measure import ordered, ORDER


def rss(child):
    pages = Path(f"/proc/{child.pid}/statm").read_text().split()
    return int(pages[1]) * os.sysconf("SC_PAGE_SIZE") // 1024


def project(driver, folder, file):
    uri = file.as_uri()
    text = file.read_text()
    line = len(text.splitlines()) - 2
    col = len("    let value: i32 = ")
    result = {}

    def validate(reply, version, broken):
        params = reply["params"]
        ds = params["diagnostics"]
        if (reply["method"] != "textDocument/publishDiagnostics" or params["uri"] != uri
                or params["version"] != version or (not broken and ds)
                or (broken and (len(ds) != 1 or ds[0]["code"] != "E0301"
                                or ds[0]["range"]["start"]["line"] != line))):
            raise ValueError(reply)

    start = now()
    with session(driver, "lsp", folder) as child:
        init = rpc(child, frame("initialize", {"rootUri": folder.as_uri()}, 1))
        result["initialize"] = now() - start
        if init["result"]["capabilities"]["positionEncoding"] != "utf-16":
            raise ValueError(init)
        doc = dict(uri=uri, version=1, languageId="tep", text=text)
        msg = frame("initialized", {}) + frame("textDocument/didOpen", dict(textDocument=doc))
        start = now()
        opened = rpc(child, msg)
        result["open"] = now() - start
        validate(opened, 1, False)
        old = "42"
        for v, (key, value) in enumerate([("private_body", "43"), ("diagnostic", "true"),
                                          ("repair", "42")], 2):
            start_pos = dict(line=line, character=col)
            end_pos = dict(line=line, character=col + len(old))
            msg = frame("textDocument/didChange", dict(textDocument=dict(uri=uri, version=v),
                        contentChanges=[dict(range=dict(start=start_pos, end=end_pos), text=value)]))
            start = now()
            reply = rpc(child, msg)
            result[key] = now() - start
            validate(reply, v, value == "true")
            old = value
        resident = rss(child)
        start = now()
        if rpc(child, frame("shutdown", None, 2))["result"] is not None:
            raise ValueError("invalid shutdown reply")
        child.stdin.write(frame("exit", None))
    result["shutdown"] = now() - start
    if file.read_text() != text:
        raise RuntimeError("unexpected disk edit")
    return result, resident


def repl(driver, folder, file):
    with session(driver, "repl", folder) as child:
        child.stdin.write(f":load {file}\nlet value = 19\nvalue + 2\n".encode())
        child.stdin.flush()
        if child.stdout.readline() != b"21\n":
            raise ValueError("incorrect setup")
        start = now()
        child.stdin.write(b"(value + 2) * 2\n")
        child.stdin.flush()
        answer = child.stdout.readline()
        duration = now() - start
        if answer != b"42\n":
            raise ValueError(answer)
        resident = rss(child)
        child.stdin.write(b":quit\n")
    return {"expression": duration}, resident


def run(tmp, args):
    os.sched_setaffinity(0, [args.cpu])
    os.environ.update(TEP_HOME=str(tmp / "home"), XDG_CACHE_HOME=str(tmp / "cache"))
    rng, rows = random.Random(ORDER), {}
    for case, n in (("modules", 8), ("modules", 64), ("declarations", 512), ("declarations", 8192)):
        folder = tmp / f"{case}{n}"
        folder.mkdir()
        if case == "modules":
            files, _ = sources(case, "tep", n)
            files["src/main.tep"] += "    let value: i32 = 42\n    print(value)\n"
            write_sources(folder, {**files, **project_files(case, "tep", n, files, False)})
            file, action = folder / "src/main.tep", project
        else:
            file, action = folder / "functions.tep", repl
            file.write_text(scale("tep", n)[0].split("fn main():")[0])
        for i, lang in ordered(TEP, args.trials + 1, rng):
            results, retained = action(TEP[lang], folder, file)
            if i == 0:
                continue
            for metric, ns in results.items():
                row = rows.setdefault((case, n, metric, lang), dict(
                    workload=case, n=n, boundary="session", metric=metric, compiler=lang, ns=[]))
                row["ns"].append(ns)
                if metric in ("repair", "expression"):
                    row.setdefault("resident_kib", []).append(retained)
        print(case, n, flush=True)
    return dict(rows=list(rows.values()), cpus=[args.cpu], order_seed=ORDER, warmups=1)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--cpu", type=int, required=True)
    cli.add_argument("--trials", type=int, default=3)
    cli.add_argument("--out", type=Path, required=True)
    opts = cli.parse_args()
    if opts.trials < 1 or opts.out.exists():
        cli.error("use a positive trial count and a fresh path")
    with TemporaryDirectory() as tmp:
        observations = run(Path(tmp), opts)
    with opts.out.open("x") as stream:
        json.dump(observations, stream)
