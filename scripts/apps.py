#!/usr/bin/env python3
"""Build and exercise the application packages in an isolated directory."""
import argparse
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--sanitize", action="store_true")
parser.add_argument("--release", action="store_true")
args = parser.parse_args()
tep = root / "target" / ("release" if args.release else "debug") / "tep"
apps = root / "examples/apps"
env = dict(os.environ, ASAN_OPTIONS="detect_leaks=1:halt_on_error=1", UBSAN_OPTIONS="halt_on_error=1")
flags = ["clang", "-O1", "-g", "-fsanitize=address,undefined", "-fno-omit-frame-pointer"]


def build(app):
    manifest = apps / app / "tep.toml"
    options = ["--manifest-path", manifest, "--frozen"]
    if args.release:
        options.append("--release")
    subprocess.run([tep, "test", *options], check=True, timeout=45)
    if not args.sanitize:
        subprocess.run([tep, "build", *options, "-o", work / app], check=True, timeout=45)
        return
    ir = subprocess.check_output([tep, "build", *options, "--emit", "ir"], text=True)
    instrumented = work / f"{app}.ll"
    lines = [s[:-1] + "sanitize_address {" if s.startswith("define ") and s.endswith(" {") else s
             for s in ir.splitlines()]
    instrumented.write_text("\n".join(lines) + "\n")
    subprocess.run(["opt", "-passes=verify", "-disable-output", instrumented], check=True)
    extra_libs = ["-lsqlite3"] if app == "taskapi" else []
    subprocess.run([*flags, instrumented, work / "host.o", "-lm", *extra_libs, "-o", work / app], check=True)


def run(app, *argv, stdin=b"", code=0):
    p = subprocess.run([work / app, *argv], input=stdin, capture_output=True, cwd=work, env=env,
                       timeout=15)
    if p.returncode != code or b"Sanitizer" in p.stderr or b"runtime error:" in p.stderr:
        raise RuntimeError((app, p.returncode, p.stdout, p.stderr))
    return p.stdout.decode(), p.stderr.decode()


def request(target, status, expected):
    with subprocess.Popen([work / "server"], cwd=work, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as child:
        try:
            address = child.stdout.readline().decode().strip()
            assert address.startswith("http://127.0.0.1:"), address
            port = int(address.split(":")[-1].rstrip("/"))
            with socket.create_connection(("127.0.0.1", port), timeout=5) as sock:
                sock.sendall(f"GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n".encode())
                reply = sock.makefile("rb").read()
            header, body = reply.split(b"\r\n\r\n", 1)
            assert header.startswith(f"HTTP/1.1 {status} ".encode()), reply
            assert body == expected and f"Content-Length: {len(body)}".encode() in header, reply
            _, err = child.communicate(timeout=5)
            assert child.returncode == 0 and not err, err
        finally:
            if child.poll() is None:
                child.kill()


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    if args.sanitize:
        subprocess.run([*flags, "-c", root / "runtime/host.c", "-o", work / "host.o"], check=True)
    for app in ("calc", "tasks", "wordfreq", "search", "csvstats", "jsonfmt", "life", "server", "taskapi"):
        build(app)
    out, err = run("calc", stdin=b"3.5 * (2 + 4)\n5/0\nquit\n")
    assert "21\n" in out and "division by zero" in err
    run("tasks", "add", "Learn tep")
    run("tasks", "done", "1")
    assert run("tasks", "list")[0] == "1 [x] Learn tep\n"
    run("tasks", "delete", "1")
    assert not run("tasks", "list")[0]
    tasks = work / ".tep-tasks"
    tasks.write_text("unrelated")
    assert "invalid" in run("tasks", "add", "a")[1] and tasks.read_text() == "unrelated"
    (work / "books").mkdir()
    (work / "books/words").write_text("Tep tep\n\nλ\tTEP")
    (work / "books/loop").symlink_to(".")
    assert run("wordfreq", "books/words")[0] == "3 lines, 4 words, 15 bytes, 2 unique\n3 tep\n1 λ\n"
    assert run("search", "-i", "tep", "books")[0] == "books/words:1:Tep tep\nbooks/words:3:λ\tTEP\n"
    (work / "books/invalid").write_bytes(b"\xff")
    assert run("wordfreq", "books/invalid", code=1)[1]
    assert run("wordfreq", "missing", code=1)[1]
    (work / "table").write_text('"a,b",1.25\n"c""d",-3.25\n')
    assert "sum=-2 min=-3.25 max=1.25 mean=-1" in run("csvstats", "table")[0]
    (work / "table").write_text('a,b\n"c')
    assert "unclosed" in run("csvstats", "table", code=1)[1]
    data = {"x": [True, None, -2.3e22, "λ🐍", {"x": "a\nb"}]}
    source = json.dumps(data)
    (work / "data.json").write_text(source)
    assert json.loads(run("jsonfmt", "data.json")[0]) == data
    assert run("jsonfmt", "--compact", stdin=source.encode())[0] == json.dumps(data, separators=(",", ":")) + "\n"
    assert "2:3:" in run("jsonfmt", stdin=b"[1,\n  ]", code=1)[1]
    assert "limit" in run("jsonfmt", stdin=b"[" * 70 + b"]" * 70, code=1)[1]
    assert run("life")[0].count("Generation ") == 24
    request("/", 200, b"Hello from tep!\n")
    request("/status", 200, b'{"ok":true}\n')
    request("/missing", 404, b"not found\n")
    subprocess.run(
        ["python3", apps / "taskapi/integration_test.py", "--binary", work / "taskapi"],
        check=True,
        timeout=90,
    )
    print("9 application packages passed")
