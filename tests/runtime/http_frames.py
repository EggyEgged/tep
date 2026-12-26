#!/usr/bin/env python3
"""Deterministic differential test of HTTP framing and redirects on loopback."""
from argparse import ArgumentParser
from contextlib import ExitStack, contextmanager
from pathlib import Path
import random
import select
import socket
import ssl
import subprocess as sp
import tempfile
import time


@contextmanager
def server(exe, mode):
    with sp.Popen([exe,mode], stdout=sp.PIPE) as peer:
        try:
            assert select.select([peer.stdout], [], [], 5)[0]
            yield ("127.0.0.1", int(peer.stdout.readline()))
        finally:
            peer.terminate()
            peer.wait(timeout=4)


def requests():
    rng = random.Random(610612)
    start = b"POST /echo HTTP/1.1\r\nConnection: close\r\n"
    head = start + b"Host: localhost\r\n"
    chunked = head + b"Transfer-Encoding: ChUnKeD\r\n\r\n"
    for n in (0, 1, 2, 3, 4, 31, 128, 4096, 8191, 8192, 8193, 32768, 131072):
        body = rng.randbytes(n)
        yield head + f"Content-Length: {n}, {n}\r\ncontent-length: {n}\r\n\r\n".encode() + body, body
        if n:
            yield chunked + f"{n:X};x=1\r\n".encode() + body + b"\r\n0\r\nX-Final: yes\r\n\r\n", body
    for n in (0, 1, 2, 3, 4, 4094, 8190, 16383):
        yield head + b"X-Pad: " + b"x"*n + b"\r\n\r\n", b""
    for invalid in (b"Content-Length: 1,", b"Content-Length: ,", b"Content-Length: 0,1",
                    b"Content-Length: 18446744073709551616", b"Content-Length: x",
                    b"Transfer-Encoding: chunked,", b"Transfer-Encoding: chunked, chunked",
                    b"Transfer-Encoding: chunked\r\nContent-Length: 0", b"Host: other",
                    b"Host:", b"X: hi\x00", b"X:\xff", b"X: hi\n"):
        yield head + invalid + b"\r\n\r\n", None
    for invalid in (b"1\r", b"1\n", b"1\x00", b"1\rX", b"1\r\naX\r\n",
                    b"0\r\ntrailer\r\n\r\n", b"1;\xff\r\n", b"0\r\nX: xx\r"):
        yield chunked + invalid, None
    for _ in range(100):
        parts = [rng.randbytes(rng.randrange(1, 501)) for _ in range(rng.randrange(1, 14))]
        frames = b"".join(f"{len(part):x}\r\n".encode()+part+b"\r\n" for part in parts)
        yield chunked + frames + b"0\r\n\r\n", b"".join(parts)
    yield b"GET /empty HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n", b""


def send(address, wire, fragment):
    with socket.create_connection(address, 5) as sock:
        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        if fragment:
            # Force an incomplete CRLF on an independent read.
            pos = wire.find(b"\r\n", wire.find(b"\r\n\r\n")+4)+1
            if pos > 0:
                sock.sendall(wire[:pos])
                time.sleep(.002)
                wire = wire[pos:]
        sock.sendall(wire)
        sock.shutdown(socket.SHUT_WR)
        data = bytearray()
        while True:
            try:
                chunk = sock.recv(65536)
            except ConnectionResetError:
                break
            if not chunk:
                break
            data.extend(chunk)
        return bytes(data)


def check_client(exe, mode, status, tls=None):
    with socket.create_server(("127.0.0.1",0)) as listener:
        listener.settimeout(5)
        scheme = "https" if tls else "http"
        url = f"{scheme}://127.0.0.1:{listener.getsockname()[1]}/in"
        payload = "λZ".encode()*8193
        with sp.Popen([exe,mode,url,*([tls[1]] if tls else [])],stdout=sp.PIPE) as client:
            try:
                for step in range(2):
                    conn, _ = listener.accept()
                    if tls:
                        conn.settimeout(5)
                        conn = tls[0].wrap_socket(conn,server_side=True)
                    with conn, conn.makefile("rb") as reader:
                        conn.settimeout(5)
                        line = reader.readline()
                        expected = b"POST /in" if not step else (b"GET /out" if status == 303 else b"POST /out")
                        assert line == expected + b" HTTP/1.1\r\n", line
                        fields = {}
                        while True:
                            header = reader.readline()
                            if header == b"\r\n":
                                break
                            name, value = header.split(b":",1)
                            fields[name.lower()] = value.strip()
                        request_body = reader.read(int(fields.get(b"content-length",0)))
                        assert request_body == (b"" if step and status == 303 else payload)
                        if not step:
                            reply = (f"HTTP/1.1 {status} Redirect\r\nLocation: /out\r\n"
                                     "Content-Length: 0\r\nConnection: close\r\n\r\n").encode()
                        else:
                            reply = (b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n"
                                     b"Connection: close\r\n\r\n" + f"{len(payload):x}".encode() +
                                     b"\r\n" + payload + b"\r\n0\r\nX: y\r\n\r\n")
                        if tls:
                            # Independent TLS records force all delimiter splits.
                            head,tail = reply.split(b"\r\n\r\n",1)
                            head += b"\r\nX-Long: " + b"X"*60000
                            for start in range(0,len(head),1024):
                                conn.sendall(head[start:start+1024])
                            for byte in b"\r\n\r":
                                conn.sendall(bytes([byte]))
                            conn.sendall(b"\n" + tail)
                        else:
                            conn.sendall(reply)
                assert client.wait(timeout=5) == 0 and client.stdout.read().strip() == b"200"
            finally:
                if client.poll() is None:
                    client.kill()


def verify(exes):
    cases = list(requests())
    for mode in ("sync", "async"):
        with ExitStack() as stack:
            peers = [stack.enter_context(server(exe,mode)) for exe in exes]
            for i,(wire,expected) in enumerate(cases):
                responses = [send(peer, wire, i%5==0) for peer in peers]
                assert responses[0] == responses[1], (mode,i,[r[:200] for r in responses])
                head,body = responses[0].split(b"\r\n\r\n",1)
                if expected is None:
                    assert head.startswith(b"HTTP/1.1 400"), (i,head)
                else:
                    assert head.startswith(b"HTTP/1.1 2") and body==expected, (i,head)
        print(mode,len(cases),"framing cases passed")
    for exe in exes:
        for mode in ("post", "async-post"):
            for status in (303,307):
                check_client(exe,mode,status)
    print("8 redirect and chunked response cases passed")
    with tempfile.TemporaryDirectory() as temp:
        cert,key = Path(temp)/"cert.pem",Path(temp)/"key.pem"
        sp.run(["openssl","req","-x509","-newkey","rsa:2048","-nodes","-days","1",
                "-subj","/CN=localhost","-addext","subjectAltName=IP:127.0.0.1",
                "-keyout",key,"-out",cert],check=True,stderr=sp.PIPE)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert,key)
        for exe in exes:
            for mode in ("post","async-post"):
                check_client(exe,mode,307,(context,cert))
    print("4 fragmented and verified TLS cases passed")


if __name__ == "__main__":
    p = ArgumentParser(description=__doc__)
    p.add_argument("--base",default="target/dev6/base/target/release/tep")
    p.add_argument("--tep",default="target/release/tep")
    args = p.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        paths = []
        for i,compiler in enumerate([args.base,args.tep]):
            exe = Path(temp)/f"serve-{i}"
            sp.run([compiler,"build",Path(__file__).with_suffix(".tep"),"--release","-o",exe],check=True)
            paths.append(exe)
        verify(paths)
