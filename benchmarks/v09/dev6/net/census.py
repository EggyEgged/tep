#!/usr/bin/env python3
"""Separate, untimed tep application heap and direct syscall census."""
import contextlib
import fcntl
import json
from pathlib import Path
import select
import signal
import socket
import struct
import subprocess as sp
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LAB = ROOT / "target/dev6"
DEST = LAB / "net/census"
WRAP = ("malloc calloc realloc posix_memalign free memcpy memmove close epoll_ctl epoll_wait "
        "recv recvfrom recvmsg send sendto").split()
FIELDS = ("calls bytes peak live peak_usable blocks unknown_frees memcpy_bytes "
          "sends receives closes epoll_ctl epoll_wait").split()


def build(root, lang):
    ir = DEST / f"{lang}.ll"
    with ir.open("wb") as out:
        sp.run([root / "target/release/tep", "build", HERE / "server.tep", "--release",
                "--emit", "ir"], stdout=out, check=True)
    sp.run(["opt","-passes=verify","-disable-output",ir],check=True)
    sp.run(["clang","-O3","-fdata-sections","-ffunction-sections","-Wl,--gc-sections",
            ir, root / "runtime/host.c", HERE / "census.c", "-o", DEST / lang,
            *[f"-Wl,--wrap={name}" for name in WRAP],"-pthread","-lm","-ldl"],check=True)


def sample(p):
    time.sleep(.025)
    p.send_signal(signal.SIGUSR1)
    assert select.select([p.stderr],[],[],3)[0], "no event-loop response"
    blob = p.stderr.read(8*len(FIELDS))
    row = dict(zip(FIELDS,struct.unpack("Q"*len(FIELDS),blob)))
    assert not row["unknown_frees"], row
    return row


def run(lang, mode, connections, n):
    data = bytes(range(256))*64
    asset = DEST / "asset"
    asset.write_bytes(data)
    request = bytes(range(64))
    reply = request
    if mode in ("http","static"):
        static = mode == "static"
        path = "/asset" if static else "/"
        mime = "application/octet-stream" if static else "text/plain; charset=utf-8"
        body = data if static else b"hello\n"
        request = f"GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n".encode()
        reply = (f"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nConnection: keep-alive\r\n"
                 f"Content-Length: {len(body)}\r\n\r\n").encode() + body
    with sp.Popen([DEST / lang,mode,asset],stdout=sp.PIPE,stderr=sp.PIPE) as p:
        try:
            address = ("127.0.0.1",int(p.stdout.readline()))
            cold = sample(p)
            with contextlib.ExitStack() as stack:
                peers = []
                for _ in range(connections):
                    kind = socket.SOCK_DGRAM if mode == "udp" else socket.SOCK_STREAM
                    s = stack.enter_context(socket.socket(socket.AF_INET,kind))
                    s.settimeout(5)
                    s.connect(address)
                    peers.append(s)

                def exchange(s):
                    s.sendall(request)
                    actual = s.recv(len(reply))
                    while len(actual) < len(reply) and mode != "udp":
                        part = s.recv(len(reply) - len(actual))
                        assert part
                        actual += part
                    assert actual == reply, (lang, mode, len(actual), actual[:120])

                for s in peers:
                    exchange(s)
                start = sample(p)
                for i in range(n):
                    exchange(peers[i%connections])
                end = sample(p)
                assert end["sends"] >= start["sends"] + n
            time.sleep(.1)
            after = sample(p)
            return dict(lang=lang,workload=mode,clients=connections,operations=n,
                        cold=cold,connected=start,end=end,disconnected=after)
        finally:
            p.terminate()
            p.wait(timeout=3)


if __name__ == "__main__":
    DEST.mkdir(exist_ok=True, parents=True)
    rows = []
    with (LAB / "measure.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        build(LAB / "base", "dev5")
        build(ROOT, "tep")
        for workload,clients,n in [("http",1,512),("static",1,512),("tcp",1,512),
                                    ("udp",1,512),("http",1024,1024)]:
            for lang in ("dev5","tep"):
                row = run(lang,workload,clients,n)
                rows.append(row)
                print(lang,workload,clients,(row["end"]["calls"]-row["connected"]["calls"])/n,
                      row["connected"]["live"],row["disconnected"]["live"],flush=True)
    (DEST/"census.json").write_text(json.dumps(rows,indent=2)+"\n")
