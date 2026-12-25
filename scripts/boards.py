#!/usr/bin/env python3
"""Exercise board-specific exceptions on single-CPU, diskless TCG guests."""
import argparse
import os
from pathlib import Path
import re
import subprocess as sp
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
BOARDS = ROOT / "examples/systems/boards"
TEP = Path(os.environ.get("TEP", ROOT / "target/debug/tep")).resolve()
MACHINES = {
    "cortex_m": (32, "ARM", ["qemu-system-arm", "-M", "mps2-an385"]),
    "aarch64": (64, "AArch64", ["qemu-system-aarch64", "-M", "virt", "-cpu", "cortex-a53",
                                "-m", "128M"]),
    "riscv64": (64, "RISC-V", ["qemu-system-riscv64", "-M", "virt", "-bios", "none",
                                "-m", "128M"]),
}


def boot(machine, image, expected):
    serial = image.with_suffix(".txt")
    command = [*machine, "-accel", "tcg", "-smp", "1", "-nodefaults", "-no-reboot",
               "-display", "none", "-monitor", "none", "-nic", "none",
               "-serial", f"file:{serial}", "-kernel", image]
    with sp.Popen(command, cwd=image.parent, stdin=sp.DEVNULL, stderr=sp.PIPE) as guest:
        try:
            deadline = time.monotonic() + 10
            while guest.poll() is None and time.monotonic() < deadline:
                if serial.is_file() and serial.stat().st_size >= len(expected):
                    break
                time.sleep(0.02)
        finally:
            guest.terminate()
            try:
                _, errors = guest.communicate(timeout=3)
            except sp.TimeoutExpired:
                guest.kill()
                guest.wait()
                raise
    got = serial.read_bytes() if serial.is_file() else b""
    if got != expected:
        raise RuntimeError(f"{image.name}: expected {expected!r}, got {got!r}\n{errors.decode()}")


def exercise(name, directory, profile, panic, heap=False):
    bits, arch, machine = MACHINES[name]
    board = name + "_heap" if heap else name
    image = directory / f"{board}-{profile}-{'panic' if panic else 'normal'}.elf"
    ir = image.with_suffix(".ll")
    cmd = [TEP, "build", BOARDS / "pulses.tep", "--target", BOARDS / f"{board}.toml",
           "--profile", profile]
    if heap:
        cmd += ["--cfg", "heap_demo"]
    if profile == "release":
        cmd += ["--cfg", "long_trace"]
    if panic:
        cmd += ["--cfg", "test_panic"]
    sp.run([*cmd, "--emit", "ir", "-o", ir], check=True)
    sp.run(["opt", "-passes=verify", "-disable-output", ir], check=True)
    sp.run([*cmd, "-o", image], check=True)
    headers = sp.check_output(["llvm-readelf", "-hl", image], text=True)
    symbols = sp.check_output(["llvm-nm", image], text=True)
    if not re.search(rf"Machine:\s+{arch}\b", headers) or f"ELF{bits}" not in headers:
        raise RuntimeError(f"{image.name}: incorrect ELF target")
    if "INTERP" in headers or "DYNAMIC" in headers or sp.check_output(["llvm-nm", "-u", image]):
        raise RuntimeError(f"{image.name}: unexpected dynamic or unresolved symbols")
    if re.search(r"\b(?:malloc|calloc|realloc|free|tep_rt_alloc\w*)\b", symbols):
        raise RuntimeError(f"{image.name}: unexpected heap dependency")
    if (" tep_alloc\n" in symbols) != heap:
        raise RuntimeError(f"{image.name}: incorrect board allocator selection")
    if " pulse_handler\n" not in symbols:
        raise RuntimeError(f"{image.name}: missing handler")
    events = range(1, 14 if profile == "release" else 7)
    trace = " ".join(map(str, events))
    outcome = "panic" if panic else "done"
    expected = f"pointer bits {bits}\nevents {trace}\nsum {sum(events)}\n"
    if heap:
        checksum = sum(r + i for r in range(64) for i in range(32))
        expected += f"heap checksum {checksum}\n"
    expected += f"{outcome}\n"
    boot(machine, image, expected.encode())
    print(f"{board} {profile}: {len(events)} events, sum {sum(events)}, {outcome}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--board", choices=MACHINES, help="test one board")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        for board in [args.board] if args.board else MACHINES:
            for profile in ("dev", "release"):
                for panic in (False, True):
                    exercise(board, Path(tmp), profile, panic)
                if board == "aarch64":
                    exercise(board, Path(tmp), profile, False, heap=True)


if __name__ == "__main__":
    main()
