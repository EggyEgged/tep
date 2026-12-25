#!/usr/bin/env python3
"""End-to-end integration test suite for the taskapi REST API server."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
import json
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import tempfile
from threading import Barrier


ROOT = Path(__file__).resolve().parents[3]
APP_DIR = Path(__file__).resolve().parent
SANITIZER_ENV = {
    "ASAN_OPTIONS": "detect_leaks=1:halt_on_error=1",
    "UBSAN_OPTIONS": "halt_on_error=1:print_stacktrace=1",
}


def check_no_sanitizer_errors(stderr_text: str, label: str) -> None:
    for marker in ("ThreadSanitizer", "AddressSanitizer", "LeakSanitizer", "UndefinedBehaviorSanitizer", "runtime error:"):
        if marker in stderr_text:
            raise AssertionError(f"{label}: sanitizer error detected:\n{stderr_text}")


def check_iso_utc(ts: str) -> None:
    assert isinstance(ts, str) and ts.endswith("Z"), f"expected UTC ISO 8601 timestamp ending in Z, got {ts!r}"
    dt = datetime.fromisoformat(ts[:-1] + "+00:00")
    assert dt.year >= 2020, f"unexpected timestamp year: {ts!r}"


def verify_logs(stderr_text: str, expect_requests: bool = True) -> list[dict]:
    check_no_sanitizer_errors(stderr_text, "stderr logs")
    entries = []
    for line in stderr_text.splitlines():
        if not line.strip():
            continue
        obj = json.loads(line)
        check_iso_utc(obj["ts"])
        assert obj["level"] in ("debug", "info", "warn", "error"), obj
        assert isinstance(obj["msg"], str), obj
        if obj["msg"] == "request":
            assert isinstance(obj["method"], str), obj
            assert isinstance(obj["path"], str), obj
            assert isinstance(obj["status"], int), obj
            assert isinstance(obj["latency_ms"], (int, float)) and obj["latency_ms"] >= 0, obj
        entries.append(obj)
    if expect_requests:
        assert any(e["msg"] == "request" for e in entries), f"missing request logs:\n{stderr_text}"
    assert any(e["msg"] == "server listening" for e in entries), f"missing startup log:\n{stderr_text}"
    return entries


def http_raw(host: str, port: int, method: str, target: str, headers=None, body: bytes = b""):
    hdrs = dict(headers or {})
    hdrs.setdefault("Host", f"{host}:{port}")
    hdrs.setdefault("Connection", "close")
    if body and "Content-Length" not in hdrs:
        hdrs["Content-Length"] = str(len(body))
    head = f"{method} {target} HTTP/1.1\r\n"
    for k, v in hdrs.items():
        head += f"{k}: {v}\r\n"
    head += "\r\n"
    with socket.create_connection((host, port), timeout=5) as sock:
        sock.settimeout(5)
        try:
            sock.sendall(head.encode("utf-8"))
            if body:
                sock.sendall(body)
        except (BrokenPipeError, ConnectionResetError):
            pass
        chunks = []
        while True:
            try:
                data = sock.recv(65536)
            except (ConnectionResetError, TimeoutError):
                break
            if not data:
                break
            chunks.append(data)
    raw = b"".join(chunks)
    if b"\r\n\r\n" not in raw:
        raise AssertionError(f"incomplete HTTP response for {method} {target}: {raw!r}")
    head_bytes, body_bytes = raw.split(b"\r\n\r\n", 1)
    lines = head_bytes.decode("utf-8").split("\r\n")
    status = int(lines[0].split(" ", 2)[1])
    resp_headers = {}
    for line in lines[1:]:
        k, v = line.split(":", 1)
        resp_headers[k.strip().lower()] = v.strip()
    return status, resp_headers, body_bytes


def http_json(host: str, port: int, method: str, target: str, payload=None, content_type="application/json"):
    headers = {}
    body = b""
    if payload is not None:
        if isinstance(payload, (bytes, bytearray)):
            body = bytes(payload)
        elif isinstance(payload, str):
            body = payload.encode("utf-8")
        else:
            body = json.dumps(payload).encode("utf-8")
        if content_type is not None:
            headers["Content-Type"] = content_type
        headers["Content-Length"] = str(len(body))
    elif method in ("POST", "PUT", "PATCH") and content_type is not None:
        headers["Content-Type"] = content_type
        headers["Content-Length"] = "0"
    status, resp_headers, resp_body = http_raw(host, port, method, target, headers=headers, body=body)
    parsed = json.loads(resp_body.decode("utf-8")) if resp_body else None
    return status, resp_headers, parsed, resp_body


def start_server(binary: Path, args: list[str], env_extra: dict[str, str], cwd: Path):
    env = dict(os.environ)
    for k in list(env):
        if k.startswith("TASKAPI_"):
            del env[k]
    env.update(SANITIZER_ENV)
    env.update(env_extra)
    proc = subprocess.Popen(
        [str(binary), *args],
        cwd=str(cwd),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    line = proc.stdout.readline().strip()
    if not line.startswith("http://127.0.0.1:"):
        out, err = proc.communicate(timeout=5)
        raise AssertionError(f"server failed to announce URL (got {line!r}, rc={proc.returncode}):\nout={out}\nerr={err}")
    port = int(line.rsplit(":", 1)[1].rstrip("/"))
    return proc, "127.0.0.1", port


def finish_server(proc: subprocess.Popen, expect_code: int = 0) -> str:
    try:
        out, err = proc.communicate(timeout=10)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, err = proc.communicate(timeout=5)
        raise AssertionError(f"server did not exit cleanly after max_requests:\nout={out}\nerr={err}")
    check_no_sanitizer_errors(err, "server exit")
    if proc.returncode != expect_code:
        raise AssertionError(f"expected exit code {expect_code}, got {proc.returncode}\nout={out}\nerr={err}")
    return err


def build_default_binary(work: Path) -> Path:
    tep = ROOT / "target" / "release" / "tep"
    out = work / "taskapi"
    subprocess.run(
        [str(tep), "build", "--release", "--frozen", "--manifest-path", str(APP_DIR / "tep.toml"), "-o", str(out)],
        check=True,
        timeout=60,
    )
    return out


def run_suite(binary: Path, work: Path) -> None:
    db_path = work / "tasks.db"
    cfg_path = work / "taskapi.conf"
    cfg_path.write_text(
        f"# Integration test config\n"
        f"host = 127.0.0.1\n"
        f"port = 0\n"
        f"db = \"{db_path}\"\n"
        f"log_level = info\n"
        f"max_body = 65536\n"
        f"timeout_ms = 5000\n"
    )

    # 1. Invalid config should exit with code 2 cleanly.
    bad_cfg = work / "bad.json"
    bad_cfg.write_text(json.dumps({"port": 70000}))
    env_bad = dict(os.environ)
    env_bad.update(SANITIZER_ENV)
    bad_res = subprocess.run(
        [str(binary), "--config", str(bad_cfg)],
        cwd=str(work),
        env=env_bad,
        capture_output=True,
        text=True,
        timeout=5,
    )
    check_no_sanitizer_errors(bad_res.stderr, "bad config")
    assert bad_res.returncode == 2, (bad_res.returncode, bad_res.stderr)

    # 1b. Failed SQLite open must exit with code 1 and leak nothing (RAII Drop).
    missing_db = work / "does_not_exist" / "tasks.db"
    bad_db_res = subprocess.run(
        [str(binary), "--db", str(missing_db), "--port", "0"],
        cwd=str(work),
        env=env_bad,
        capture_output=True,
        text=True,
        timeout=5,
    )
    check_no_sanitizer_errors(bad_db_res.stderr, "bad db open")
    assert bad_db_res.returncode == 1, (bad_db_res.returncode, bad_db_res.stderr)

    # 2. Primary CRUD, validation, SQL injection, errors, 405, 415 session (40 requests).
    sqli_title = "'; DROP TABLE tasks; --"
    unicode_desc = "line1\nline2 \"quoted\" \\ λ🐍"

    # Request count is computed explicitly from calls below.
    requests_sent = 0

    proc, host, port = start_server(
        binary,
        ["--config", str(cfg_path), "--max-requests", "40"],
        {"TASKAPI_LOG_LEVEL": "debug"},
        work,
    )
    try:
        # 1: GET /health
        st, hdrs, data, _ = http_json(host, port, "GET", "/health")
        requests_sent += 1
        assert st == 200 and data["status"] == "ok" and data["db"] == "ok", (st, data)
        assert hdrs["content-type"] == "application/json"
        check_iso_utc(data["timestamp"])

        # 2: GET /tasks initially empty
        st, _, data, _ = http_json(host, port, "GET", "/tasks")
        requests_sent += 1
        assert st == 200 and data == [], (st, data)

        # 3: POST /tasks (defaults)
        st, hdrs, t1, _ = http_json(host, port, "POST", "/tasks", {"title": "  Buy milk  "})
        requests_sent += 1
        assert st == 201, (st, t1)
        assert hdrs["location"] == f"/tasks/{t1['id']}", hdrs
        assert t1["title"] == "Buy milk"
        assert t1["description"] == ""
        assert t1["status"] == "open"
        assert t1["priority"] == "medium"
        assert t1["due_date"] is None
        check_iso_utc(t1["created_at"])
        check_iso_utc(t1["updated_at"])

        # 4: POST /tasks (all fields + Unicode + charset parameter)
        st, hdrs, t2, _ = http_json(
            host,
            port,
            "POST",
            "/tasks",
            {
                "title": "Ship release",
                "description": unicode_desc,
                "status": "done",
                "priority": "high",
                "due_date": "2026-12-31",
            },
            content_type="application/json; charset=utf-8",
        )
        requests_sent += 1
        assert st == 201 and hdrs["location"] == f"/tasks/{t2['id']}", (st, hdrs, t2)
        assert t2["description"] == unicode_desc
        assert t2["due_date"] == "2026-12-31"

        # 5: POST /tasks (SQL injection payload)
        st, _, t3, _ = http_json(
            host,
            port,
            "POST",
            "/tasks",
            {"title": sqli_title, "priority": "low"},
        )
        requests_sent += 1
        assert st == 201 and t3["title"] == sqli_title, (st, t3)

        # 6: GET /tasks/:id for SQLi task
        st, _, fetched, _ = http_json(host, port, "GET", f"/tasks/{t3['id']}")
        requests_sent += 1
        assert st == 200 and fetched["title"] == sqli_title, (st, fetched)

        # 7: POST /tasks (another task to prove table still intact after SQLi)
        st, _, t4, _ = http_json(host, port, "POST", "/tasks", {"title": "Temp task", "priority": "high"})
        requests_sent += 1
        assert st == 201, (st, t4)

        # 8-11: GET /tasks filters + pagination
        st, _, rows, _ = http_json(host, port, "GET", "/tasks?status=open")
        requests_sent += 1
        assert st == 200 and [r["id"] for r in rows] == [t1["id"], t3["id"], t4["id"]], rows

        st, _, rows, _ = http_json(host, port, "GET", "/tasks?status=done&priority=high")
        requests_sent += 1
        assert st == 200 and [r["id"] for r in rows] == [t2["id"]], rows

        st, _, rows, _ = http_json(host, port, "GET", "/tasks?limit=2&offset=1")
        requests_sent += 1
        assert st == 200 and [r["id"] for r in rows] == [t2["id"], t3["id"]], rows

        st, _, rows, _ = http_json(host, port, "GET", "/tasks?priority=low")
        requests_sent += 1
        assert st == 200 and len(rows) == 1 and rows[0]["title"] == sqli_title, rows

        # 12: PUT /tasks/:id (full replacement)
        st, _, updated, _ = http_json(
            host,
            port,
            "PUT",
            f"/tasks/{t2['id']}",
            {"title": "Shipped release", "status": "open", "priority": "medium"},
        )
        requests_sent += 1
        assert st == 200, (st, updated)
        assert updated["title"] == "Shipped release"
        assert updated["description"] == ""
        assert updated["status"] == "open"
        assert updated["priority"] == "medium"
        assert updated["due_date"] is None
        assert updated["created_at"] == t2["created_at"]

        # 13: PATCH /tasks/:id (partial update sets due_date and status)
        st, _, patched, _ = http_json(
            host,
            port,
            "PATCH",
            f"/tasks/{t1['id']}",
            {"status": "done", "due_date": "2024-02-29"},
        )
        requests_sent += 1
        assert st == 200, (st, patched)
        assert patched["title"] == "Buy milk"
        assert patched["status"] == "done"
        assert patched["priority"] == "medium"
        assert patched["due_date"] == "2024-02-29"

        # 14: PATCH /tasks/:id (explicit null clears due_date)
        st, _, patched2, _ = http_json(host, port, "PATCH", f"/tasks/{t1['id']}", {"due_date": None})
        requests_sent += 1
        assert st == 200 and patched2["due_date"] is None and patched2["status"] == "done", (st, patched2)

        # 15: DELETE /tasks/:id -> 204 empty
        st, _, _, raw_body = http_json(host, port, "DELETE", f"/tasks/{t4['id']}")
        requests_sent += 1
        assert st == 204 and raw_body == b"", (st, raw_body)

        # 16: GET deleted task -> 404
        st, _, err, _ = http_json(host, port, "GET", f"/tasks/{t4['id']}")
        requests_sent += 1
        assert st == 404 and err["code"] == 404, (st, err)

        # 17: DELETE deleted task -> 404
        st, _, err, _ = http_json(host, port, "DELETE", f"/tasks/{t4['id']}")
        requests_sent += 1
        assert st == 404 and err["code"] == 404, (st, err)

        # 18-29: 400 validation errors
        bad_cases = [
            ("POST", "/tasks", {"title": "   "}, "application/json"),
            ("POST", "/tasks", {"title": "x" * 201}, "application/json"),
            ("POST", "/tasks", {"title": "ok", "priority": "urgent"}, "application/json"),
            ("POST", "/tasks", {"title": "ok", "status": "paused"}, "application/json"),
            ("POST", "/tasks", {"title": "ok", "due_date": "2025-02-29"}, "application/json"),
            ("POST", "/tasks", "{invalid json", "application/json"),
            ("POST", "/tasks", [1, 2, 3], "application/json"),
            ("POST", "/tasks", {"title": 42}, "application/json"),
            ("PUT", f"/tasks/{t1['id']}", {"status": "done"}, "application/json"),
            ("GET", "/tasks/0", None, None),
            ("GET", "/tasks/notanumber", None, None),
            ("GET", "/tasks?status=bogus", None, None),
        ]
        for method, target, payload, ctype in bad_cases:
            st, _, err, _ = http_json(host, port, method, target, payload, content_type=ctype)
            requests_sent += 1
            assert st == 400 and err["code"] == 400 and isinstance(err["error"], str), (method, target, st, err)

        # 30: bad limit query
        st, _, err, _ = http_json(host, port, "GET", "/tasks?limit=1001")
        requests_sent += 1
        assert st == 400 and err["code"] == 400, (st, err)

        # 31: 415 wrong Content-Type
        st, _, err, _ = http_json(host, port, "POST", "/tasks", '{"title":"x"}', content_type="text/plain")
        requests_sent += 1
        assert st == 415 and err["code"] == 415, (st, err)

        # 32: 404 unknown route
        st, _, err, _ = http_json(host, port, "GET", "/nope")
        requests_sent += 1
        assert st == 404 and err["code"] == 404, (st, err)

        # 33: 405 wrong method on /health with Allow header
        st, hdrs, err, _ = http_json(host, port, "POST", "/health", {}, content_type="application/json")
        requests_sent += 1
        assert st == 405 and err["code"] == 405 and hdrs.get("allow") == "GET", (st, hdrs, err)

        # 34: 405 wrong method on /tasks/:id with Allow header
        st, hdrs, err, _ = http_json(host, port, "POST", f"/tasks/{t1['id']}", {}, content_type="application/json")
        requests_sent += 1
        assert st == 405 and err["code"] == 405, (st, hdrs, err)
        allow_methods = {m.strip() for m in hdrs["allow"].split(",")}
        assert allow_methods == {"GET", "PUT", "PATCH", "DELETE"}, hdrs

        # 35: 415 missing Content-Type
        st, _, err, _ = http_json(host, port, "POST", "/tasks", '{"title":"x"}', content_type=None)
        requests_sent += 1
        assert st == 415 and err["code"] == 415, (st, err)

        # 36: 400 malformed percent-encoding in query parameter
        st, _, err, _ = http_json(host, port, "GET", "/tasks?status=%ZZ")
        requests_sent += 1
        assert st == 400 and err["code"] == 400, (st, err)

        # 37: 400 invalid priority & offset query parameters
        st, _, err, _ = http_json(host, port, "GET", "/tasks?priority=urgent")
        requests_sent += 1
        assert st == 400 and err["code"] == 400, (st, err)

        st, _, err, _ = http_json(host, port, "GET", "/tasks?offset=-1")
        requests_sent += 1
        assert st == 400 and err["code"] == 400, (st, err)

        # 39: 400 description > 2000 chars and embedded NUL byte
        st, _, err, _ = http_json(host, port, "POST", "/tasks", {"title": "ok", "description": "d" * 2001})
        requests_sent += 1
        assert st == 400 and err["code"] == 400, (st, err)

        st, _, err, _ = http_json(host, port, "POST", "/tasks", '{"title":"bad\\u0000title"}')
        requests_sent += 1
        assert st == 400 and err["code"] == 400, (st, err)

        assert requests_sent == 40, requests_sent
    except Exception:
        proc.kill()
        proc.communicate(timeout=5)
        raise

    stderr1 = finish_server(proc, expect_code=0)
    verify_logs(stderr1)

    # 3. Restart persistence + 413 oversized body + env override + JSON config file.
    json_cfg = work / "config.json"
    json_cfg.write_text(json.dumps({
        "host": "127.0.0.1",
        "port": 0,
        "db": str(db_path),
        "log_level": "info",
        "max_body": 65536,
        "timeout_ms": 5000,
    }))
    proc2, host2, port2 = start_server(
        binary,
        ["--max-requests", "4"],
        {
            "TASKAPI_CONFIG": str(json_cfg),
            "TASKAPI_DB": str(db_path),
            "TASKAPI_PORT": "0",
            "TASKAPI_MAX_BODY": "512",
        },
        work,
    )
    try:
        # 1: GET /tasks confirms t1, t2, t3 persisted and t4 stayed deleted
        st, _, rows, _ = http_json(host2, port2, "GET", "/tasks")
        assert st == 200, (st, rows)
        assert [r["id"] for r in rows] == [t1["id"], t2["id"], t3["id"]], rows
        assert rows[0]["status"] == "done" and rows[0]["due_date"] is None
        assert rows[1]["title"] == "Shipped release"
        assert rows[2]["title"] == sqli_title

        # 2: GET /tasks/:id for deleted task still 404
        st, _, err, _ = http_json(host2, port2, "GET", f"/tasks/{t4['id']}")
        assert st == 404 and err["code"] == 404

        # 3: 413 oversized body (env override TASKAPI_MAX_BODY=512)
        huge = json.dumps({"title": "a", "description": "b" * 1024}).encode("utf-8")
        st, _, err, _ = http_json(host2, port2, "POST", "/tasks", huge)
        assert st == 413 and err["code"] == 413, (st, err)

        # 4: 405 DELETE /tasks -> Allow includes GET, POST
        st, hdrs, err, _ = http_json(host2, port2, "DELETE", "/tasks")
        assert st == 405 and err["code"] == 405, (st, hdrs, err)
        assert {m.strip() for m in hdrs["allow"].split(",")} == {"GET", "POST"}, hdrs
    except Exception:
        proc2.kill()
        proc2.communicate(timeout=5)
        raise

    stderr2 = finish_server(proc2, expect_code=0)
    verify_logs(stderr2)


def run_concurrent(binary: Path, work: Path) -> None:
    path = work / "concurrent.db"
    proc, host, port = start_server(
        binary, ["--db", str(path), "--port", "0", "--max-requests", "20"], {}, work
    )
    try:
        # Force an error *after* a row is inserted. RAISE(FAIL) leaves that
        # change in place until the request transaction is rolled back.
        db = sqlite3.connect(path)
        try:
            db.execute("""
                CREATE TRIGGER reject_task AFTER INSERT ON tasks
                WHEN NEW.title = 'rollback'
                BEGIN SELECT RAISE(FAIL, 'test failure'); END
            """)
        finally:
            db.close()

        # The first client cannot finish until all the others have received
        # their responses. A sequential server would deadlock here.
        with socket.create_connection((host, port), timeout=5) as slow:
            slow.sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\n")
            start = Barrier(12, timeout=5)

            def insert(i):
                start.wait()
                status, headers, row, _ = http_json(host, port, "POST", "/tasks", {"title": f"task {i}"})
                assert status == 201 and row["title"] == f"task {i}", row
                assert headers["location"] == f"/tasks/{row['id']}"
                return row["id"]

            with ThreadPoolExecutor(max_workers=12) as pool:
                ids = list(pool.map(insert, range(12)))
                assert len(set(ids)) == 12
                target = f"/tasks/{ids[0]}"
                updates = {"status": "done", "priority": "high", "description": "new", "due_date": "2028-02-29"}
                patch_start = Barrier(len(updates), timeout=5)

                def patch(field):
                    patch_start.wait()
                    status, _, row, _ = http_json(host, port, "PATCH", target, {field: updates[field]})
                    assert status == 200 and row[field] == updates[field], row

                list(pool.map(patch, updates))

            status, _, row, _ = http_json(host, port, "GET", target)
            assert status == 200 and updates.items() <= row.items(), row
            assert http_json(host, port, "POST", "/tasks", {"title": "rollback"})[0] == 500
            status, _, rows, _ = http_json(host, port, "GET", "/tasks")
            assert status == 200 and {r["id"] for r in rows} == set(ids), rows
            slow.sendall(b"\r\n")
            with slow.makefile("rb") as response:
                assert response.read().startswith(b"HTTP/1.1 200 ")
    except Exception:
        proc.kill()
        proc.communicate(timeout=5)
        raise
    entries = verify_logs(finish_server(proc))
    assert sum(entry["msg"] == "request" for entry in entries) == 20


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, help="Path to prebuilt taskapi binary (e.g. ASan build)")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="taskapi-it-") as tmp:
        work = Path(tmp)
        binary = args.binary.resolve() if args.binary else build_default_binary(work)
        run_suite(binary, work)
        run_concurrent(binary, work)
    print("taskapi integration tests passed (64 HTTP checks + concurrent CRUD + rollback + restart persistence + bad config/db + logs)")


if __name__ == "__main__":
    main()
