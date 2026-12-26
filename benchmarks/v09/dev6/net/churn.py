#!/usr/bin/env python3
"""Admit one HTTP connection at a time, then disconnect the full cohort."""
import argparse
import contextlib
import fcntl
import json
import os
import random
import resource
import socket
import time
from pathlib import Path

from bench import LAB, LANGS, cpu, digest, server, usage

REQUEST = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n"
REPLY = (b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\n"
         b"Connection: keep-alive\r\nContent-Length: 6\r\n\r\nhello\n")
COUNT = 1024
WAVES = 3
SEED = 612618


def wave(pid, port, cold):
    latencies = []
    with contextlib.ExitStack() as stack:
        observed = cpu(pid)
        proc = time.process_time_ns()
        start = time.monotonic_ns()
        for _ in range(COUNT):
            begin = time.monotonic_ns()
            peer = stack.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
            peer.settimeout(3)
            peer.connect(("127.0.0.1", port))
            peer.sendall(REQUEST)
            data = b""
            while len(data) < len(REPLY):
                chunk = peer.recv(4096)
                assert chunk
                data += chunk
            assert data == REPLY
            latencies.append(time.monotonic_ns() - begin)
        elapsed = time.monotonic_ns() - start
        process = time.process_time_ns() - proc
        service = cpu(pid) - observed
        connected = usage(pid)
        t0 = time.monotonic_ns()
    # Check that all accepted sockets were closed before starting another wave.
    while usage(pid)["fds"] > cold["fds"] + 1:
        assert time.monotonic_ns() - t0 < 5_000_000_000, "descriptor recovery timeout"
        time.sleep(.001)
    drained = time.monotonic_ns() - t0
    time.sleep(.1)
    after = usage(pid)
    return dict(elapsed_ns=elapsed, client_cpu_ns=process, server_cpu_ns=service,
                client_limited=process > .85*elapsed, first_reply_ns=latencies,
                drain_observed_ns=drained, connected=connected, disconnected=after)


def run(args):
    dest = LAB / "net" / args.id
    meta = json.loads((dest/"build.json").read_text())
    assert not (dest/"churn.json").exists(), "use a fresh run ID"
    assert args.client_cpu != args.server_cpu
    assert resource.getrlimit(resource.RLIMIT_NOFILE)[0] >= COUNT*2 + 32
    for lang in LANGS:
        assert digest(dest/lang) == meta["builds"][lang]["sha256"]
    os.sched_setaffinity(0,[args.client_cpu])
    meta.update(study="serial connection admission", server_cpu=args.server_cpu,
                client_cpu=args.client_cpu, seed=SEED, wave_size=COUNT, rows=[])
    asset = dest / "primary/asset.bin"
    for lang in random.Random(SEED).sample(LANGS, len(LANGS)):
        with server(dest/lang, "http", asset, args.server_cpu) as (p, port, ready):
            cold = usage(p.pid)
            waves = [wave(p.pid,port,cold) for _ in range(WAVES)]
            time.sleep(1)
            retained = usage(p.pid)
            meta["rows"].append(dict(lang=lang,ready_ms=ready,cold=cold,waves=waves,
                                     retained=retained))
            print(lang, [round(COUNT*1e9/v["elapsed_ns"]) for v in waves],
                  [round(v["client_cpu_ns"]/v["elapsed_ns"],3) for v in waves],
                  [v["connected"]["rss_kib"] for v in waves],retained["rss_kib"],flush=True)
    (dest/"churn.json").write_text(json.dumps(meta,indent=2)+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--id",default="loopback")
    parser.add_argument("--server-cpu",type=int,default=4)
    parser.add_argument("--client-cpu",type=int,default=0)
    args = parser.parse_args()
    assert Path(args.id).name == args.id and args.id not in ("base","","..",".")
    with (LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        run(args)
