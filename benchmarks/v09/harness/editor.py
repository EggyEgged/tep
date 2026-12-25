"""Fresh stdio clients for editor and REPL trials, plus offline path resolution."""
from contextlib import contextmanager
import json
import os
import signal
import subprocess
from time import perf_counter_ns
from unittest.mock import patch

from measure import finish, launch, ordered


@contextmanager
def session(tep, command, directory):
    def timeout(*_):
        raise TimeoutError(f"{command} did not respond")

    with subprocess.Popen([tep, command], cwd=directory, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        previous = signal.signal(signal.SIGALRM, timeout)
        signal.alarm(30)
        try:
            yield child
            out, err = child.communicate()
            if child.returncode or out or err:
                raise RuntimeError((command, child.returncode, out, err))
        finally:
            signal.alarm(0)
            signal.signal(signal.SIGALRM, previous)
            if child.poll() is None:
                child.kill()


def frame(method, params, request_id=None):
    obj = dict(jsonrpc="2.0", method=method, params=params)
    if request_id is not None:
        obj["id"] = request_id
    body = json.dumps(obj).encode()
    return f"Content-Length: {len(body)}\r\n\r\n".encode() + body


def rpc(child, message):
    child.stdin.write(message)
    child.stdin.flush()
    header = child.stdout.readline()
    if not header.startswith(b"Content-Length: ") or child.stdout.readline() != b"\r\n":
        raise ValueError(header)
    return json.loads(child.stdout.read(int(header.split()[1])))


def lsp(tep, source):
    uri = source.as_uri()
    text = source.read_text()
    prefix = "    let value: i32 = "
    line = len(text.splitlines()) - 2

    def diagnostics(reply, version, broken):
        params = reply["params"]
        errors = params["diagnostics"]
        if (reply["method"] != "textDocument/publishDiagnostics"
                or params["uri"] != uri or params["version"] != version):
            raise ValueError(reply)
        if broken:
            if (len(errors) != 1 or errors[0]["code"] != "E0301"
                    or errors[0]["range"]["start"]["line"] != line):
                raise ValueError(reply)
        elif errors:
            raise ValueError(reply)

    def change(version, old, new):
        start = dict(line=line, character=len(prefix))
        end = dict(line=line, character=len(prefix) + len(old))
        return frame("textDocument/didChange", dict(
            textDocument=dict(uri=uri, version=version),
            contentChanges=[dict(range=dict(start=start, end=end), text=new)]))

    with session(tep, "lsp", source.parent) as child:
        reply = rpc(child, frame("initialize", {"rootUri": source.parent.as_uri()}, 1))
        if reply["result"]["capabilities"]["positionEncoding"] != "utf-16":
            raise ValueError(reply)
        doc = dict(uri=uri, version=1, languageId="tep", text=text)
        opened = frame("initialized", {}) + frame("textDocument/didOpen", dict(textDocument=doc))
        diagnostics(rpc(child, opened), 1, False)
        edit = change(2, "42", "true")
        start = perf_counter_ns()
        reply = rpc(child, edit)
        elapsed = perf_counter_ns() - start
        diagnostics(reply, 2, True)
        diagnostics(rpc(child, change(3, "true", "42")), 3, False)
        if rpc(child, frame("shutdown", None, 2))["result"] is not None:
            raise ValueError("invalid shutdown reply")
        child.stdin.write(frame("exit", None))
    if source.read_text() != text:
        raise RuntimeError("LSP modified disk contents")
    return elapsed


def repl(tep, directory):
    with session(tep, "repl", directory) as child:
        child.stdin.write(b"let value = 19\nvalue + 2\n")
        child.stdin.flush()
        if child.stdout.readline() != b"21\n":
            raise ValueError("REPL setup failed")
        start = perf_counter_ns()
        child.stdin.write(b"(value + 2) * 2\n")
        child.stdin.flush()
        result = child.stdout.readline()
        elapsed = perf_counter_ns() - start
        if result != b"42\n":
            raise ValueError(result)
        child.stdin.write(b":quit\n")
    return elapsed


def project(directory, count):
    def package(name, deps):
        root = directory / name
        (root / "src").mkdir(parents=True)
        manifest = f"[package]\nname='{name}'\nversion='1.0.0'\nedition='1'\n[dependencies]\n"
        for dep in deps:
            manifest += f"{dep}={{path='../{dep}',version='^1.0'}}\n"
        (root / "tep.toml").write_text(manifest)
        if name == "demo":
            (root / "src/main.tep").write_text("fn main():\n    print(42)\n")
        else:
            (root / "src/lib.tep").write_text("pub fn answer() -> i32:\n    return 42\n")
        return root

    package("shared", [])
    names = [f"helper{i:03}" for i in range(count)]
    for name in names:
        package(name, ["shared"])
    expected = "demo 1.0.0\n" + "".join(f"  {name} 1.0.0\n    shared 1.0.0\n" for name in names)
    return package("demo", names), expected.encode()


def run_editor(launcher, path, compilers, rng, args, data):
    path.mkdir()
    env = dict(TEP_HOME=str(path / "home"), TEP_REGISTRY=str(path / "registry"),
               XDG_CACHE_HOME=str(path / "cache"))
    with patch.dict(os.environ, env):
        for scale in args.sizes:
            count = 4 * scale
            root, expected = project(path / f"graph{count}", count)
            results = {lang: dict(ns=[], peak_kib=[]) for lang in compilers}
            for i, lang in ordered(compilers, args.trials + 2, rng):
                # Always resolve without an existing lock. Include lock creation.
                (root / "tep.lock").unlink(missing_ok=True)
                cmd = [compilers[lang], "tree", "--offline"]
                ns, peak, _ = launch(launcher, cmd, root, expected=expected)
                if not (root / "tep.lock").is_file():
                    raise ValueError("tree did not create lock")
                if i >= 2:
                    results[lang]["ns"].append(ns)
                    results[lang]["peak_kib"].append(peak)
            data["rows"].append(finish(dict(group="editor", category="F", profile="portable",
                                            name="offline_tree", n=count, results=results)))

        editor = path / "session"
        editor.mkdir()
        source = editor / "main.tep"
        source.write_text("fn main():\n    let value: i32 = 42\n    print(value)\n")
        for name, action, fixture in [("lsp_edit", lsp, source), ("repl_expression", repl, editor)]:
            results = {lang: dict(ns=[]) for lang in compilers}
            for i, lang in ordered(compilers, args.trials + 2, rng):
                ns = action(compilers[lang], fixture)
                if i >= 2:
                    results[lang]["ns"].append(ns)
            data["rows"].append(finish(dict(group="editor", category="F", profile="portable",
                                            name=name, n=1, results=results)))
