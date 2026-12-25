#!/usr/bin/env python3
"""Boot disposable GRUB images with QEMU TCG and exercise the guest via PS/2."""
import argparse
import os
from pathlib import Path
import re
import subprocess as sp
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
KERNEL = ROOT / "examples/systems/kernel"
TEP = Path(os.environ.get("TEP", ROOT / "target/debug/tep")).resolve()
GRUB = Path(os.environ.get("GRUB_PC", "/usr/lib/grub/i386-pc"))


def output(*command):
    return sp.check_output(command, text=True)


def build(name, profile, directory):
    src = KERNEL.parent / name
    image = directory / f"{name}.elf"
    ir = directory / f"{name}.ll"
    source = KERNEL.parent / "cpu.tep" if name == "cpu" else src / f"{name}.tep"
    board = KERNEL if name == "cpu" else src
    base = [TEP, "build", source, "--target", board / "qemu.toml",
            "--profile", profile]
    sp.run([*base, "--emit", "ir", "-o", ir], check=True)
    sp.run(["opt", "-passes=verify", "-disable-output", ir], check=True)
    sp.run([*base, "-o", image], check=True)
    if output("nm", "-u", image).strip() or "INTERP" in output("readelf", "-l", image):
        raise RuntimeError("unexpected hosted dependency")
    if re.search(r"\b(?:malloc|calloc|realloc|free|tep_rt_alloc)\b", output("nm", image)):
        raise RuntimeError("unexpected hosted heap")
    print(output("size", image).strip())
    sp.run(["grub-file", "--is-x86-multiboot", image], check=True)
    core = directory / f"{name}.core"
    sp.run(["grub-mkstandalone", "-O", "i386-pc", "-d", GRUB, "--modules=multiboot",
            "--install-modules=normal multiboot", "--locales=", "--fonts=", "--themes=",
            "-o", core, f"/boot/grub/grub.cfg={KERNEL / 'grub.cfg'}",
            f"/boot/kernel.elf={image}"], check=True)
    disk = directory / f"{name}.img"
    disk.write_bytes(((GRUB / "boot.img").read_bytes() + core.read_bytes()).ljust(2 << 20, b"\0"))
    return ["qemu-system-x86_64", "-machine", "pc,accel=tcg", "-cpu", "qemu64",
            "-m", "32M", "-smp", "1", "-nodefaults", "-no-reboot", "-nic", "none",
            "-drive", f"file={disk},if=ide,format=raw,snapshot=on"]


def exercise(qemu, directory):
    serial = directory / "serial.txt"
    with sp.Popen([*qemu, "-vga", "std", "-display", "none", "-monitor", "stdio", "-serial", f"file:{serial}"],
                  text=True, stdin=sp.PIPE, stdout=sp.DEVNULL) as process:
        try:
            def expect(pattern):
                end = time.monotonic() + 10
                while time.monotonic() < end and process.poll() is None:
                    data = serial.read_text() if serial.exists() else ""
                    result = re.search(pattern, data)
                    if result:
                        return result
                    time.sleep(0.02)
                raise RuntimeError(f"missing {pattern!r} in {serial.read_text()!r}")

            def send(word):
                for key in [*word, "ret"]:
                    print(f"sendkey {key} 20", file=process.stdin, flush=True)
                    time.sleep(0.06)

            start = int(expect(r"tep x86-64\nsse2\nticks (\d+)\ntype help\n> ")[1])
            # Read the guest VGA memory independently of the UART transcript.
            screen = directory / "screen.bin"
            print(f'pmemsave 0xb8000 4000 "{screen}"', file=process.stdin, flush=True)
            deadline = time.monotonic() + 5
            while not screen.exists() or screen.stat().st_size < 4000:
                if time.monotonic() > deadline:
                    raise RuntimeError("QEMU did not save the VGA text window")
                time.sleep(0.02)
            cells = screen.read_bytes()
            if not cells[::2].startswith(b"tep x86-64") or cells[1:21:2] != bytes([15]) * 10:
                raise RuntimeError(f"incorrect VGA output {cells[:20]!r}")
            send("help")
            expect("> help\ncommands:")
            for _ in range(5):
                send("alloc")
            expect("> alloc\nout of pages")
            pages = [int(n) for n in re.findall(r"page at (\d+)", serial.read_text())]
            if len(set(pages)) != 4 or any(p % 4096 for p in pages):
                raise RuntimeError(f"page alignment or identity failed: {pages}")
            send("free")
            expect(r"> free\npage age [1-9]\d*\n")
            send("alloc")
            expect(f"page age [0-9]+\n> alloc\npage at {pages[-1]}\n")
            send("ticks")
            if int(expect(r"> ticks\nticks (\d+)\n")[1]) <= start:
                raise RuntimeError("timer stopped")
            send("panic")
            expect("> panic\npanic\n")
            print(serial.read_text(), end="")
        finally:
            process.terminate()
            process.wait(timeout=5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--interactive", action="store_true", help="open VGA console, type into QEMU")
    parser.add_argument("--profile", choices=["dev", "release", "size"])
    args = parser.parse_args()
    if not os.environ.get("TEP"):
        sp.run(["cargo", "build", "--locked", "-q"], cwd=ROOT, check=True)
    profiles = [args.profile] if args.profile else (["release"] if args.interactive else ["dev", "release"])
    for profile in profiles:
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            qemu = build("kernel", profile, directory)
            if args.interactive:
                sp.run([*qemu, "-vga", "std", "-serial", "stdio"], check=True)
                return
            exercise(qemu, directory)
            embedded = build("embedded", profile, directory)
            result = sp.run([*embedded, "-display", "none", "-device",
                             "isa-debug-exit,iobase=0xf4,iosize=4"], timeout=10)
            if result.returncode != (58 << 1 | 1):
                raise RuntimeError(f"embedded switch trace failed ({result.returncode})")
            cpu = build("cpu", profile, directory)
            report = sp.run([*cpu, "-display", "none", "-debugcon", "stdio", "-device",
                             "isa-debug-exit,iobase=0xf4,iosize=4"], timeout=10,
                            text=True, stdout=sp.PIPE)
            if report.returncode != 1 or not re.fullmatch(
                    r"signature [1-9]\d* feature words \d+ \d+\n", report.stdout):
                raise RuntimeError(f"CPU probe failed ({report})")
            print(report.stdout, end="")
            print(f"{profile}: QEMU VGA, shell, IRQ, frames, panic, switch trace and CPU probe passed")


if __name__ == "__main__":
    main()
