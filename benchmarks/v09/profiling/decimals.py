"""Check decimal acceptance and binary64 bits across the stack/heap boundary."""
from ctypes import CDLL, byref, c_char_p, c_double, c_size_t, POINTER
import math
from pathlib import Path
import random
from struct import pack
import subprocess
import sys
from tempfile import TemporaryDirectory

rng = random.Random(90317)
samples = [b"", b"-0", b"0.0", b"NaN", b"1\x002", b" 2", b"inf", b"1.0e+",
           b"1e309", b"5e-324", b"-1e-999", b"1.7976931348623157e308", b"1..5"]
for n in [1, 2, 61, 62, 63, 64, 65, 66, 128, 4096]:
    samples += [b"0" * n + suffix for suffix in [b"", b"1", b".5", b"-", b"2e-08", b"\x00"]]
for _ in range(500):
    samples.append(f"{rng.randint(-10**15,10**15)}e{rng.randrange(-340,320)}".encode())

with TemporaryDirectory() as tmp:
    for index, root in enumerate(sys.argv[1:]):
        shared = Path(tmp) / f"runtime{index}.so"
        subprocess.run(["clang", "-O3", "-fPIC", "-shared", "-pthread",
                        Path(root) / "runtime/host.c", "-lm", "-o", shared], check=True)
        parse = CDLL(str(shared)).tep_rt_parse_f64
        parse.argtypes = (c_char_p, c_size_t, POINTER(c_double))
        for text in samples:
            value = c_double(42)
            ok = parse(text, len(text), byref(value))
            try:
                expected = float(text)
                valid = math.isfinite(expected) and text == text.strip()
            except ValueError:
                valid = False
            if ok != valid or pack("d", value.value) != pack("d", expected if valid else 0):
                raise ValueError((root, text, ok, value.value))
print(f"{len(samples)} acceptance, failure output and binary64 cases matched per runtime")
