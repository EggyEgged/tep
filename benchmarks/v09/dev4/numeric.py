"""Compare short conversions bit for bit with dev.3, including formatting capacity."""
import ctypes as c
from pathlib import Path
import random
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]


class Buffer(c.Structure):
    _fields_ = [('ptr', c.c_void_p), ('length', c.c_size_t), ('capacity', c.c_size_t)]


def build(root, output):
    subprocess.run(['clang', '-shared', '-fPIC', '-O3', '-pthread', root / 'runtime/host.c',
                    '-lm', '-o', output], check=True)
    lib = c.CDLL(str(output))
    lib.tep_rt_parse_f64.argtypes = c.c_char_p, c.c_size_t, c.POINTER(c.c_double)
    lib.tep_rt_fmt_int.argtypes = c.POINTER(Buffer), c.c_uint64, c.c_uint64, c.c_uint
    lib.tep_rt_free.argtypes = [c.c_void_p]
    return lib


def parse(lib, s):
    result = c.c_double(42)
    ok = lib.tep_rt_parse_f64(s, len(s), c.byref(result))
    return ok, bytes(result)


def fmt(lib, x):
    b = Buffer()
    assert lib.tep_rt_buffer(c.byref(b), 0, 1)
    lib.tep_rt_fmt_int(c.byref(b), abs(x), abs(x) >> 64, x < 0)
    out = c.string_at(b.ptr, b.length)
    lib.tep_rt_free(b.ptr)
    assert out == str(x).encode()
    return out, b.capacity


with tempfile.TemporaryDirectory() as tmp:
    base, new = [build(root, Path(tmp) / f'{i}.so')
                 for i, root in enumerate([ROOT / 'target/dev4/base', ROOT])]
    rng = random.Random(904)
    texts = [b'.', b'+.', b'-0.', b'-.0', b'.e1', b'1e+', b'-01e-0', b'1e23', b'1e-22']
    for _ in range(20000):
        digits = str(rng.randrange(10**rng.randint(1, 16)))
        offset = rng.randrange(len(digits) + 1)
        exp = rng.choice(['', 'e' + str(rng.randint(-30, 30))])
        texts.append((rng.choice(['', '+', '-']) + digits[:offset] + '.' + digits[offset:] + exp).encode())
        texts.append(bytes(rng.choices(b'0123eE+-. \x00', k=rng.randrange(18))))
    for text in texts:
        assert parse(base, text) == parse(new, text), text
    ints = [10**i + delta for i in range(39) for delta in (-1, 0, 1)]
    ints += [-(2**127), 2**128-1, 2**64-1, 2**64]
    ints += [rng.randrange(-2**i, 2**i) for i in [8, 32, 64, 127] for _ in range(2500)]
    for value in ints:
        assert fmt(base, value) == fmt(new, value)
    print(len(texts), 'decimal cases and', len(ints), 'integer cases matched')
