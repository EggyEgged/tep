#!/usr/bin/env python3
"""Build and exercise the application packages in an isolated directory."""
import argparse
from contextlib import contextmanager
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import select
import shlex
import socket
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--sanitize", action="store_true")
parser.add_argument("--release", action="store_true")
parser.add_argument("--target", help="Linux target triple for the entire application suite")
parser.add_argument("--runner", help="QEMU command with absolute sysroot paths")
parser.add_argument("--linker", help="target C driver including access to SQLite")
args = parser.parse_args()
if args.target and ("-linux-" not in args.target or not args.runner or args.sanitize):
    parser.error("cross checks require a Linux target and --runner, without host sanitizers")
if not args.target and (args.runner or args.linker):
    parser.error("--runner and --linker require --target")
tep = root / "target" / ("release" if args.release else "debug") / "tep"
apps = root / "examples/apps"
env = dict(os.environ, ASAN_OPTIONS="detect_leaks=1:halt_on_error=1", UBSAN_OPTIONS="halt_on_error=1")
flags = ["clang", "-pthread", "-O1", "-g", "-fsanitize=address,undefined", "-fno-omit-frame-pointer"]


def build(app):
    manifest = apps / app / "tep.toml"
    options = ["--manifest-path", manifest, "--frozen"]
    if args.target:
        options += ["--target", args.target, "--runner", args.runner]
        if args.linker:
            options += ["--linker", args.linker]
    if args.release:
        options.append("--release")
    subprocess.run([tep, "test", *options], check=True, timeout=120)
    if not args.sanitize:
        binary = work / (f"{app}.elf" if args.target else app)
        subprocess.run([tep, "build", *options, "-o", binary], check=True, timeout=120)
        if args.target:
            # The HTTP and SQLite harnesses both accept an executable path.
            # Exec preserves signals, the working directory and all arguments.
            launcher = work / app
            command = shlex.join([*args.runner.split(), str(binary)])
            launcher.write_text(f'#!/bin/sh\nexec {command} "$@"\n')
            launcher.chmod(0o700)
        return
    ir = subprocess.check_output([tep, "build", *options, "--emit", "ir"], text=True, timeout=120)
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


@contextmanager
def listen(app, *argv, prefix="http://127.0.0.1:"):
    with subprocess.Popen([work / app, *argv], cwd=work, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as child:
        try:
            if not select.select([child.stdout], [], [], 10)[0]:
                raise TimeoutError(f"{app} did not announce its port")
            address = child.stdout.readline().decode().strip()
            assert address.startswith(prefix), address
            yield int(address[len(prefix):].rstrip("/"))
            _, err = child.communicate(timeout=10)
            assert child.returncode == 0 and not err, err
        finally:
            if child.poll() is None:
                child.kill()


def request(target, status, expected):
    with listen("server") as port:
        with socket.create_connection(("127.0.0.1", port), timeout=5) as sock:
            sock.sendall(f"GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n".encode())
            reply = sock.makefile("rb").read()
        header, body = reply.split(b"\r\n\r\n", 1)
        assert header.startswith(f"HTTP/1.1 {status} ".encode()), reply
        assert body == expected and f"Content-Length: {len(body)}".encode() in header, reply


def concurrent_http():
    with listen("httpserver", "--max-connections", "2", "--max-requests", "3") as port:
        # An incomplete request on the first socket must not block the second.
        with socket.create_connection(("127.0.0.1", port), timeout=5) as slow:
            slow.sendall(b"GET /metrics HTTP/1.1\r\nHost: localhost\r\n")
            conn = HTTPConnection("127.0.0.1", port, timeout=5)
            try:
                conn.request("GET", "/health")
                response = conn.getresponse()
                assert response.status == 200 and json.loads(response.read()) == {"ok": True}
                first = conn.sock
                conn.request("POST", "/echo", body=b"\0echo\xff")
                response = conn.getresponse()
                assert response.status == 200 and response.read() == b"\0echo\xff"
                assert first is not None and first is conn.sock
            finally:
                conn.close()
            slow.sendall(b"Connection: close\r\n\r\n")
            reply = slow.makefile("rb").read()
            assert reply.startswith(b"HTTP/1.1 200 ") and json.loads(reply.split(b"\r\n\r\n", 1)[1]) == {"requests": 3}


def chat():
    demo, _ = run("chat", "demo")
    assert "[alice] bob: hi alice" in demo and "[bob] alice: hello bob" in demo
    with listen("chat", "server", "--max-clients", "2", prefix="listening 127.0.0.1:") as port:
        with socket.create_connection(("127.0.0.1", port), timeout=5) as observer:
            observer.sendall(b"JOIN observer\n")
            with observer.makefile("rb") as lines:
                assert lines.readline() == b"JOIN observer\n"
                out, _ = run("chat", "client", "--port", str(port), "--name", "alice", "--send", "hello λ")
                assert "alice: hello λ" in out
                assert lines.readline() == b"JOIN alice\n"
                assert lines.readline() == "alice: hello λ\n".encode()
                assert lines.readline() == b"LEAVE alice\n"
            observer.sendall(b"/quit\n")


def parallel_apps():
    # More inputs than the queue capacity exercise backpressure and draining.
    (work / "batch").mkdir()
    for i in range(16):
        (work / "batch" / str(i)).write_text("tep λ\ntep")
    out, _ = run("mtproc", "--workers", "2", "--pattern", "tep", "batch")
    records = out.splitlines()
    assert [line.split(":")[0] for line in records[:-1]] == sorted(f"batch/{i}" for i in range(16))
    assert records[-1] == "total: files=16 lines=32 words=48 bytes=160 matches=32 workers=2"
    assert run("mtproc", "--workers", "2", "missing", code=1)[1]

    table = b"key,value\na,5\nb,2\nc,4\nd,3\ne,1\n"
    out, _ = run("parstats", "--workers", "2", "--skip-header", "--column", "1", stdin=table)
    stats = dict(line.split("=") for line in out.splitlines())
    assert [stats[k] for k in ("count", "sum", "mean", "variance", "median", "p95")] == ["5", "15", "3", "2", "3", "5"]
    assert run("parstats", "--workers", "2", stdin=b"nan\n", code=1)[1]

    size = ["--width", "20", "--height", "12"]
    image, _ = run("mandelbrot", *size, "--workers", "1")
    run("mandelbrot", *size, "--workers", "3", "--out", "image.ppm")
    assert image == (work / "image.ppm").read_text()
    pixels = image.split()
    assert pixels[:4] == ["P3", "20", "12", "255"] and len(pixels) == 4 + 20 * 12 * 3
    assert "0" in pixels[4:] and len(set(pixels[4:])) > 4


def schedule():
    jobs, _ = run("scheduler", "--max-concurrent", "1", "--exec", "/bin/echo", "--arg", "a b",
                  "--exec", "/bin/true")
    assert "a b" in jobs.splitlines() and "total=2 succeeded=2" in jobs
    assert "status=failed" in run("scheduler", "--exec", "/bin/false", code=1)[0]
    assert run("scheduler", "--demo", "--exec", "/bin/true", code=2)[1]
    for workers in ("1", "2"):
        out, _ = run("scheduler", "--workers", workers, "--max-concurrent", "1")
        assert "job=periodic-heartbeat status=succeeded attempts=3 ticks=3" in out
        assert "job=retry-flaky status=succeeded attempts=2 ticks=1 retried=1" in out
        assert out.endswith("summary: total=7 succeeded=5 timed_out=1 retried=1 cancelled=1 max_active=1\n")


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    if args.sanitize:
        subprocess.run([*flags, "-c", root / "runtime/host.c", "-o", work / "host.o"], check=True)
    packages = sorted(m.parent.name for m in apps.glob("*/tep.toml"))
    for app in packages:
        print(f"Testing {app}", flush=True)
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
    parallel_apps()
    concurrent_http()
    chat()
    schedule()
    subprocess.run(
        ["python3", apps / "taskapi/integration_test.py", "--binary", work / "taskapi"],
        check=True,
        timeout=90,
    )
    print(f"{len(packages)} application packages passed")
