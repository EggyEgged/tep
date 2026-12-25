"""Category D. Build independent CLIs and exercise the real example packages."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from pathlib import Path
import csv
import json
import os
import random
import select
import shlex
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

from build import sizes as binary_sizes
from measure import SEED, ordered

HERE = Path(__file__).resolve().parent.parent


def _run(work, *cmd, env=None, stdout=None):
    with (work / "build.log").open("ab") as log:
        log.write((shlex.join(map(str, cmd)) + "\n").encode())
        log.flush()
        subprocess.run(cmd, cwd=work, stdout=stdout or log, stderr=log,
                       env=env, check=True, timeout=240)


def _tep(root, work, compilers, native, source_roots, app):
    programs = {}
    for lang, compiler in compilers.items():
        # Use identical application sources but each compiler's own hosted helpers.
        project = work / lang / app
        shutil.copytree(root / "examples/apps" / app, project,
                        ignore=shutil.ignore_patterns("build", "__pycache__"))
        exe = project / app
        args = [compiler, "build", "--manifest-path", project / "tep.toml",
                "--release", "--frozen"]
        if native:
            flags = ["-O3", "-march=native", "-ffp-contract=off", "-pthread",
                     "-ffunction-sections", "-fdata-sections"]
            host = project.parent / "host.o"
            if not host.exists():
                _run(work, "clang", *flags, "-c", source_roots[lang] / "runtime/host.c",
                     "-o", host)
            ir = project / "app.ll"
            with ir.open("wb") as output:
                _run(work, *args, "--emit", "ir", stdout=output)
            _run(work, "opt", "-passes=verify", "-disable-output", ir)
            libs = ["-lsqlite3"] if app == "taskapi" else []
            _run(work, "clang", *flags, ir, host, "-Wl,--gc-sections", "-lm", "-ldl",
                 *libs, "-o", exe)
        else:
            _run(work, *args, "-o", exe)
        programs[lang] = exe
    return programs


def _unavailable(work, app, lang, reason):
    message = f"{app} / {lang} unavailable ({reason})"
    print(message, file=sys.stderr)
    with (work / "unavailable.log").open("a") as out:
        print(message, file=out)


def _controls(root, work, native, app):
    programs = {}
    pkg = {"jsonfmt": "yyjson", "csvstats": "glib-2.0", "search": "glib-2.0",
           "wordfreq": "glib-2.0"}.get(app)
    c_source = HERE / "c/apps" / (app + ".c")
    rs_source = HERE / "rust/apps" / (app + ".rs")
    for lang in ("clang", "gcc"):
        flags = ["-march=native"] if native else []
        if pkg:
            if not shutil.which("pkg-config") or subprocess.run(
                    ["pkg-config", "--exists", pkg]).returncode:
                _unavailable(work, app, lang, f"missing pkg-config module {pkg}")
                continue
            flags += shlex.split(subprocess.check_output(
                ["pkg-config", "--cflags", "--libs", pkg], text=True))
            _run(work, "pkg-config", "--modversion", pkg)
        exe = work / f"{lang}-{app}"
        _run(work, lang, "-O3", "-std=c11", "-ffp-contract=off", "-Wall", "-Wextra",
             "-Werror", c_source, *flags, "-pthread", "-lm", "-o", exe)
        programs[lang] = exe
    rust_flags = ["-C", "opt-level=3", "-C", "codegen-units=1"]
    if native:
        rust_flags += ["-C", "target-cpu=native"]
    exe = work / f"rust-{app}"
    if app == "jsonfmt":
        # Reuse the repository lock selections and cached dependencies offline.
        project = work / "json-control"
        (project / "src").mkdir(parents=True)
        shutil.copyfile(rs_source, project / "src/main.rs")
        shutil.copyfile(root / "Cargo.lock", project / "Cargo.lock")
        (project / "Cargo.toml").write_text(
            '[workspace]\n[package]\nname = "jsonfmt"\nversion = "0.1.0"\nedition = "2024"\n'
            '[dependencies]\nserde_json = "1"\n')
        env = dict(os.environ, CARGO_TARGET_DIR=str(project / "target"),
                   RUSTFLAGS=" ".join(rust_flags))
        manifest = project / "Cargo.toml"
        try:
            _run(work, "cargo", "metadata", "--format-version=1", "--offline",
                 "--manifest-path", manifest, env=env, stdout=subprocess.DEVNULL)
        except (FileNotFoundError, subprocess.CalledProcessError):
            _unavailable(work, app, "rust", "offline serde_json resolution failed, see build.log")
            return programs
        _run(work, "cargo", "build", "--frozen", "--release", "--manifest-path",
             manifest, env=env)
        shutil.copy2(project / "target/release/jsonfmt", exe)
    else:
        _run(work, "rustc", "--edition=2024", *rust_flags, rs_source, "-o", exe)
    programs["rust"] = exe
    return programs


def _fixture(app, directory, scale):
    """Return (operation count, argv, optional stdin, expected stdout)."""
    rng = random.Random(SEED)
    if app == "jsonfmt":
        n = 256 * scale
        data = [{"id": i, "label": f"sample {i} λ\n", "valid": bool(i % 3),
                 "values": [rng.randint(-256, 256), None, i]} for i in range(n)]
        (directory / "data.json").write_text(json.dumps(data, ensure_ascii=False, indent=2))
        expected = json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n"
        return n, ["--compact", "data.json"], [], expected.encode()
    if app == "wordfreq":
        n = 2048 * scale
        lines = []
        for i in range(n):
            words = [f"word{rng.randrange(512)}" for _ in range(3)]
            words.extend(word for j, word in enumerate(("One", "TWO", "Three", "FOUR", "Five"))
                         if i % (j + 1) == 0)
            rng.shuffle(words)
            lines.append(" ".join(words))
        text = "\n".join(lines) + "\n"
        (directory / "words").write_text(text)
        counts = Counter(text.lower().split())
        top = counts.most_common(6)
        if len({c for _, c in top}) != 6:
            raise ValueError("ambiguous ordering among top words")
        summary = f"{n} lines, {counts.total()} words, {len(text.encode())} bytes, {len(counts)} unique\n"
        expected = summary + "".join(f"{count} {word}\n" for word, count in top[:5])
        return n, ["words"], [], expected.encode()
    if app == "search":
        n = 4096 * scale
        lines = [f"{i} " + ("ready" if rng.randrange(64) == 0 else "waiting")
                 + f" for item {rng.randrange(n)}" for i in range(n)]
        (directory / "events").write_text("\n".join(lines) + "\n")
        expected = "".join(f"events:{i}:{line}\n"
                           for i, line in enumerate(lines, 1) if "ready" in line)
        return n, ["ready", "events"], [], expected.encode()
    if app == "csvstats":
        n = 2048 * scale
        rows = [(f'item, "{i}"', i % 16 - 8, (i % 128) * 0.25) for i in range(n)]
        rng.shuffle(rows)
        with (directory / "stats.csv").open("w", newline="") as out:
            csv.writer(out).writerows(rows)
        expected = f"{n} rows, 3 columns\n"
        for col in (1, 2):
            xs = [r[col] for r in rows]
            expected += (f"column {col+1}: count={len(xs)} sum={sum(xs):.17g} "
                         f"min={min(xs):.17g} max={max(xs):.17g} mean={statistics.mean(xs):.17g}\n")
        return n, ["stats.csv"], [], expected.encode()
    if app == "calc":
        n = 256 * scale
        path = directory / "expressions"
        expressions, results = [], []
        for _ in range(n):
            a, b, c = (rng.randrange(1, 128) for _ in range(3))
            expressions.append(f"({a}.5 + {b}) * {c} / 2 - -3")
            results.append(f"> {((2*a + 1 + 2*b)*c + 12)/4:.17g}\n")
        path.write_text("\n".join(expressions) + "\nquit\n")
        return n, [], [path], ("".join(results) + "> ").encode()
    if app == "parstats":
        n = 4096 * scale
        # This symmetric mixture gives exactly representable reports, even
        # after independently ordered parallel floating-point reductions.
        xs = [31, -31, 17, -17, 35, -35, 5, -5] * (n // 8)
        rng.shuffle(xs)
        (directory / "data.tsv").write_text("".join(f"{x}\n" for x in xs))
        values = dict(count=n, sum=sum(xs), mean=statistics.mean(xs),
                      variance=statistics.pvariance(xs), stddev=statistics.pstdev(xs),
                      min=min(xs), max=max(xs), median=statistics.median(xs),
                      p95=sorted(xs)[(95*n+99)//100 - 1], workers=2)
        expected = "".join(f"{name}={x:.17g}\n" for name, x in values.items())
        return n, ["--workers", "2", "--delimiter", "tab", "data.tsv"], [], expected.encode()
    if app == "mtproc":
        n = 8 * scale
        (directory / "batch").mkdir()
        reports = []
        total = Counter()
        for i in range(n):
            name = f"batch/{i:02}"
            text = "".join(f"record {rng.randrange(128)} λ tep\n" for _ in range(128))
            (directory / name).write_text(text)
            fields = dict(lines=len(text.splitlines()), words=len(text.split()),
                          bytes=len(text.encode()), matches=text.count("tep"))
            total.update(fields)
            reports.append(name + ": " + " ".join(f"{k}={v}" for k, v in fields.items()))
        summary = f"total: files={n} " + " ".join(f"{k}={v}" for k, v in total.items())
        expected = "\n".join([*reports, summary + " workers=2", ""])
        return n, ["--workers", "2", "--pattern", "tep", "batch"], [], expected.encode()
    raise ValueError(app)


def _errors(app, directory, executables):
    """Require equivalent failure class before admitting a CLI to the timed set."""
    tests = {
        "jsonfmt": (["--compact", "invalid"], b"[1,]", 1),
        "wordfreq": (["invalid"], b"\xff", 1),
        "search": (["word", "invalid"], b"\xff", 1),
        "csvstats": (["invalid"], b'a,b\n"unfinished', 1),
        "calc": ([], b"1/0\nquit\n", 0),
        "parstats": (["--workers", "2", "--delimiter", "tab", "invalid"], b"NaN\n", 1),
        "mtproc": (["--workers", "2", "missing"], b"", 1),
    }
    args, data, code = tests[app]
    (directory / "invalid").write_bytes(data)
    for lang, exe in executables.items():
        result = subprocess.run([exe, *args], cwd=directory, input=data if app == "calc" else b"",
                                capture_output=True, timeout=10)
        expected = b"> > " if app == "calc" else b""
        if (result.returncode != code or not result.stderr
                or app != "mtproc" and result.stdout != expected
                or app == "calc" and result.stderr != b"division by zero\n"):
            raise ValueError((app, lang, result.returncode, result.stdout[:300], result.stderr[:300]))


def prepare(root, work, compilers, native, *, source_roots=None, sizes=(1, 2, 4)):
    for app in ("jsonfmt", "wordfreq", "search", "csvstats", "calc", "parstats", "mtproc"):
        executables = _tep(root, work, compilers, native, source_roots, app)
        if app != "mtproc":
            executables.update(_controls(root, work, native, app))
        fixtures = work / "datasets" / app
        fixtures.mkdir(parents=True)
        _errors(app, fixtures, executables)
        for scale in sizes:
            directory = fixtures / str(scale)
            directory.mkdir()
            n, args, stdin, expected = _fixture(app, directory, scale)
            programs = {lang: ([exe, *args], directory, *stdin)
                        for lang, exe in executables.items()}
            yield app, n, programs, expected


def _client(port, lane, count, mode):
    conn = HTTPConnection("127.0.0.1", port, timeout=10)
    events = []
    try:
        for i in range(count):
            close = mode in ("fresh", "taskapi") or i + 1 == count
            headers = {"Connection": "close" if close else "keep-alive"}
            if mode == "taskapi":
                title = f"task {SEED + i // 2}"
                if i % 2:
                    method, path, body = "GET", f"/tasks/{i//2 + 1}", None
                else:
                    method, path = "POST", "/tasks"
                    headers["Content-Type"] = "application/json"
                    body = json.dumps({"title": title}).encode()
                status = 200 if i % 2 else 201
            elif i % 2:
                method, path, status = "POST", "/echo", 200
                headers["Content-Type"] = "application/octet-stream"
                body = f"{SEED}:{lane}:{i}".encode() + bytes(range(256))
            else:
                method, path, body, status = "GET", "/health", None, 200
            before = conn.sock
            start = time.perf_counter_ns()
            conn.request(method, path, body, headers)
            reply = conn.getresponse()
            data = reply.read()
            events.append(time.perf_counter_ns() - start)
            if close != (conn.sock is None) or before is not None and not close and before is not conn.sock:
                raise ValueError("unexpected connection lifecycle")
            if reply.status != status:
                raise ValueError((path, reply.status, data[:200]))
            if mode == "taskapi":
                obj = json.loads(data)
                if (obj["id"], obj["title"], obj["status"]) != (i//2 + 1, title, "open"):
                    raise ValueError(obj)
            else:
                expected = body if body is not None else b'{"ok":true}\n'
                mime = "application/octet-stream" if body is not None else "application/json"
                if data != expected or reply.getheader("Content-Type") != mime:
                    raise ValueError((path, data[:200], reply.getheaders()))
        return events
    finally:
        conn.close()


def _batch(work, exe, lang, mode, n):
    lanes = 2 if mode == "concurrent" else 1
    if mode == "taskapi":
        args = ["--host", "127.0.0.1", "--port", "0", "--max-requests", str(n), "--db", ":memory:"]
    elif lang.startswith("tep"):
        args = ["--workers", "2", "--max-requests", str(n)]
    else:
        args = [str(n if mode == "fresh" else lanes)]
    env = {k: v for k, v in os.environ.items() if not k.startswith("TASKAPI_")}
    with tempfile.TemporaryFile() as log:
        start = time.perf_counter_ns()
        with subprocess.Popen([exe, *args], cwd=work, env=env, stdout=subprocess.PIPE, stderr=log) as p:
            try:
                if not select.select([p.stdout], [], [], 10)[0]:
                    raise TimeoutError("server startup")
                url = p.stdout.readline()
                if not url.startswith(b"http://127.0.0.1:"):
                    raise ValueError(url)
                port = int(url.rsplit(b":", 1)[1].strip().rstrip(b"/"))
                ready = time.perf_counter_ns()
                if lanes == 1:
                    latencies = _client(port, 0, n, mode)
                else:
                    with ThreadPoolExecutor(max_workers=lanes) as pool:
                        clients = [pool.submit(_client, port, lane, n//lanes, mode)
                                   for lane in range(lanes)]
                        latencies = [x for client in clients for x in client.result()]
                end = time.perf_counter_ns()
                if p.wait(timeout=10):
                    raise RuntimeError(f"{lang} server exited with {p.returncode}")
                wall = time.perf_counter_ns() - start
            finally:
                if p.poll() is None:
                    p.kill()
        log.seek(0)
        if mode == "taskapi":
            records = [json.loads(line) for line in log]
            if sum(row["msg"] == "request" for row in records) != n:
                raise ValueError("missing taskapi request logs")
        elif log.read(1):
            raise ValueError("server emitted diagnostics")
    return ready - start, end - ready, wall, latencies


def services(root, work, compilers, native, trials, rng, *, source_roots=None, sizes=(1, 2, 4)):
    """Keep complete process and startup times alongside per-request durations."""
    for app, modes in [("httpserver", ("fresh", "keepalive", "concurrent")),
                       ("taskapi", ("taskapi",))]:
        executables = _tep(root, work, compilers, native, source_roots, app)
        if app == "httpserver":
            executables.update(_controls(root, work, native, app))
        for mode in modes:
            for scale in sizes:
                n = 64 * scale
                results = {lang: dict(ns=[], startup_ns=[], wall_ns=[], events_ns=[],
                                     **binary_sizes(exe)) for lang, exe in executables.items()}
                for i, lang in ordered(executables, trials + 2, rng):
                    setup, elapsed, wall, events = _batch(work, executables[lang], lang, mode, n)
                    if i < 2:
                        continue
                    value = results[lang]
                    value["ns"].append(elapsed / n)
                    value["startup_ns"].append(setup)
                    value["wall_ns"].append(wall)
                    value["events_ns"].extend(events)
                for value in results.values():
                    ordered_ns = sorted(value["events_ns"])
                    value["latency_ns"] = {f"p{p}": ordered_ns[(p*len(ordered_ns)+99)//100 - 1]
                                           for p in (50, 95, 99)}
                yield ("taskapi_sqlite" if app == "taskapi" else "http_" + mode), n, results
