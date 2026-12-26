#!/usr/bin/env python3
"""Build isolated loopback services and measure the same valid messages."""
import argparse
import contextlib
import ctypes
import fcntl
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import resource
import select
import shutil
import socket
import subprocess as sp
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LAB = ROOT / "target/dev6"
BASE = LAB / "base"
LANGS = ("dev5", "tep", "gcc", "clang", "rust")
WORK = ("http", "static", "tcp", "udp")
# Each sustained and burst window has the same duration. Burst batches use
# all eight lanes. A missed slot is dropped rather than queued for later.
PRIMARY = [("fixed", 6144, 0, 1), ("sustained", 800, 10000, 1),
           ("sustained", 3200, 40000, 1), ("sustained", 8000, 100000, 1),
           ("burst", 800, 10000, 8)]
REPLAY = [("fixed", 7168, 0, 1), ("sustained", 800, 10000, 1)]
SEED = 610611
LIBC = ctypes.CDLL(None)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def version(*cmd):
    return sp.check_output(cmd, text=True).splitlines()[0]


def build(dest):
    dest.mkdir(exist_ok=True, parents=True)
    meta = {"sources": {f.name: digest(f) for f in HERE.iterdir()
                        if f.suffix in {".rs", ".c", ".tep", ".toml", ".lock"}},
            "builds": {}, "platform": platform.platform(),
            "versions": {cc: version(cc, "--version") for cc in ("clang", "gcc", "rustc")},
            "libraries": {lib: version("pkg-config", "--modversion", lib)
                          for lib in ("libevent", "libllhttp")}}
    for lang, root in (("dev5", BASE), ("tep", ROOT)):
        compiler = root / "target/release/tep"
        meta["versions"][lang] = version(compiler, "--version")
        assert meta["versions"][lang] == f"tep 0.9.0-dev.{5 if lang == 'dev5' else 6}"
        meta[lang + "_compiler_sha256"] = digest(compiler)
    for lang in (*LANGS, "load"):
        exe = dest / lang
        start = time.monotonic_ns()
        if lang in ("tep", "dev5"):
            compiler = (BASE if lang == "dev5" else ROOT) / "target/release/tep"
            command = [compiler, "build", HERE / "server.tep", "--release", "-o", exe]
        elif lang == "rust":
            command = ["cargo", "build", "--locked", "--offline", "--release",
                       "--manifest-path", HERE / "Cargo.toml", "--target-dir", dest / "cargo", "-j2"]
        elif lang == "load":
            command = ["clang", "-O3", "-Wall", "-Wextra", "-Werror", HERE / "load.c", "-o", exe]
        else:
            command = [lang, "-O3", "-Wall", "-Wextra", "-Werror", HERE / "server.c",
                       "-levent", "-lllhttp", "-o", exe]
        sp.run(command, check=True)
        elapsed = time.monotonic_ns() - start
        if lang == "rust":
            shutil.copy2(dest / "cargo/release/server", exe)
        meta["builds"][lang] = {"sha256": digest(exe), "bytes": exe.stat().st_size,
                                "build_ms": elapsed / 1e6, "command": list(map(str,command))}
    (dest / "build.json").write_text(json.dumps(meta, indent=2) + "\n")


def cpu(pid):
    clock = ctypes.c_int()
    assert LIBC.clock_getcpuclockid(pid, ctypes.byref(clock)) == 0
    return time.clock_gettime_ns(clock.value)


def usage(pid):
    proc = Path(f"/proc/{pid}")
    data = dict(line.split(":", 1) for line in (proc / "status").read_text().splitlines())
    rss = dict(line.split(":", 1) for line in (proc / "smaps_rollup").read_text().splitlines()[1:]
               if ":" in line)
    return dict(rss_kib=int(rss["Rss"].split()[0]), hwm_kib=int(data["VmHWM"].split()[0]),
                stack_kib=int(data["VmStk"].split()[0]), threads=int(data["Threads"]),
                fds=len(list((proc / "fd").iterdir())),
                voluntary=int(data["voluntary_ctxt_switches"]),
                involuntary=int(data["nonvoluntary_ctxt_switches"]))


def read_line(stream, timeout=10):
    assert select.select([stream], [], [], timeout)[0], "timed out waiting for peer"
    line = stream.readline().strip()
    assert line, "peer closed early"
    return line


@contextlib.contextmanager
def server(program, kind, asset, core):
    started = time.monotonic_ns()
    p = sp.Popen(["taskset", "-c", str(core), program, kind, asset],
                 stdout=sp.PIPE, bufsize=0)
    try:
        port = int(read_line(p.stdout))
        yield p, port, (time.monotonic_ns() - started) / 1e6
        assert p.poll() is None, f"server terminated: {p.returncode}"
    finally:
        p.terminate()
        p.wait(timeout=3)
        p.stdout.close()


def one(dest, place, asset, args, workload, lang, trial, config, samples):
    mode, offered, rate, batch = config
    path = dest / "latencies.ns"
    with server(place / lang, workload, asset, args.server_cpu) as (p,port,ready):
        cmd = ["taskset", "-c", str(args.client_cpu), dest / "load", str(port), workload,
               asset, str(offered), str(rate), str(batch), path]
        client = sp.Popen(cmd, stdin=sp.PIPE, stdout=sp.PIPE, bufsize=0)
        try:
            assert read_line(client.stdout) == b"READY"
            before = usage(p.pid)
            t0 = cpu(p.pid)
            client.stdin.write(b"G")
            assert read_line(client.stdout) == b"DONE"
            spent = cpu(p.pid) - t0
            after = usage(p.pid)
            client_after = usage(client.pid)
            client.stdin.write(b"G")
            info = json.loads(read_line(client.stdout))
            assert client.wait(timeout=3) == 0
        finally:
            if client.poll() is None:
                client.kill()
                client.wait()
            client.stdin.close()
            client.stdout.close()
        values = path.read_bytes()
        assert len(values) == 8 * info["completed"]
        info.update(workload=workload, lang=lang, trial=trial, phase=place.name,
                    mode=mode, rate=rate, batch=batch, lanes=8, ready_ms=ready,
                    server_cpu_s=spent / 1e9, rss_kib=after["rss_kib"],
                    voluntary=after["voluntary"]-before["voluntary"],
                    involuntary=after["involuntary"]-before["involuntary"],
                    client_rss_kib=client_after["rss_kib"], latency_offset=samples.tell())
        samples.write(values)
        return info


def idle(dest, asset, lang, core, count):
    request = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n"
    with server(dest / lang, "http", asset, core) as (p,port,_):
        cold = usage(p.pid)
        with contextlib.ExitStack() as stack:
            active = []
            for _ in range(count):
                stream = stack.enter_context(socket.create_connection(("127.0.0.1",port),timeout=3))
                stream.sendall(request)
                active.append(stream)
            for stream in active:
                data = b""
                while not data.endswith(b"hello\n"):
                    chunk = stream.recv(4096)
                    assert chunk
                    data += chunk
                assert data.startswith(b"HTTP/1.1 200 OK\r\n")
            before = usage(p.pid)
            t0 = cpu(p.pid)
            w0 = time.monotonic_ns()
            time.sleep(.4)
            idle_ns = cpu(p.pid) - t0
            window_ns = time.monotonic_ns() - w0
        time.sleep(.25)
        retained = usage(p.pid)
        assert retained["fds"] <= cold["fds"] + 2, (lang,cold,retained)
        return dict(lang=lang, clients=count, cold=cold, connected=before,
                    retained=retained, idle_cpu_ns=idle_ns, idle_window_ns=window_ns)


def run(dest, args):
    meta = json.loads((dest / "build.json").read_text())
    for lang,item in meta["builds"].items():
        assert digest(dest / lang) == item["sha256"]
    assert args.server_cpu != args.client_cpu
    meta.update(server_cpu=args.server_cpu, client_cpu=args.client_cpu, seed=SEED,
                p99_budget_us=2000, max_client_cpu_fraction=.85, rows=[], idle=[])
    for cpu_id in (args.server_cpu,args.client_cpu):
        assert cpu_id in os.sched_getaffinity(0)
    assert resource.getrlimit(resource.RLIMIT_NOFILE)[0] >= 2 * args.idle + 32
    filename = dest / "results.json"
    assert not filename.exists(), "use a fresh directory"
    with gzip.GzipFile(dest / "latencies.ns.gz", "wb", compresslevel=3, mtime=0) as samples:
        for phase, configs, n, seed in (("primary",PRIMARY,args.trials,SEED),
                                       ("replay",REPLAY,args.replay,SEED + 903)):
            rng = random.Random(seed)
            place = dest / phase
            place.mkdir(exist_ok=True)
            asset = place / "asset.bin"
            asset.write_bytes(rng.randbytes(16384))
            meta[phase + "_asset"] = digest(asset)
            for lang in LANGS:
                shutil.copy2(dest / lang, place / lang)
            for trial in range(n):
                cases = [(w,config) for w in WORK for config in configs]
                rng.shuffle(cases)
                for w, config in cases:
                    for lang in rng.sample(LANGS,len(LANGS)):
                        row = one(dest, place, asset, args, w, lang, trial, config, samples)
                        meta["rows"].append(row)
                print(phase, trial+1, len(meta["rows"]), flush=True)
                filename.write_text(json.dumps(meta, indent=2) + "\n")
        if args.idle:
            for lang in rng.sample(LANGS,len(LANGS)):
                meta["idle"].append(idle(dest,asset,lang,args.server_cpu,args.idle))
    meta["latencies_sha256"] = digest(dest / "latencies.ns.gz")
    filename.write_text(json.dumps(meta,indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action",choices=["build","run"])
    parser.add_argument("--id",default="loopback")
    parser.add_argument("--server-cpu",type=int,default=4)
    parser.add_argument("--client-cpu",type=int,default=0)
    parser.add_argument("--trials",type=int,default=9)
    parser.add_argument("--replay",type=int,default=5)
    parser.add_argument("--idle",type=int,default=1024)
    args = parser.parse_args()
    assert Path(args.id).name == args.id and args.id not in (".","..","base","")
    dest = LAB / "net" / args.id
    if args.action == "build":
        build(dest)
    else:
        with (LAB / "measure.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            run(dest,args)
