"""Check native numeric conversion text, bits, failure flags and observable capacity."""
import ctypes as c
import json
import math
from pathlib import Path
import random
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]


class Buffer(c.Structure):
    _fields_ = [('ptr', c.c_void_p), ('length', c.c_size_t), ('capacity', c.c_size_t)]


def build(root, path):
    subprocess.run(['clang', '-shared', '-fPIC', '-O3', '-ffp-contract=off',
                    '-pthread', root / 'runtime/host.c', '-lm', '-o', path], check=True)
    lib = c.CDLL(str(path))
    lib.tep_rt_parse_f64.argtypes = c.c_char_p, c.c_size_t, c.POINTER(c.c_double)
    lib.tep_rt_fmt_int.argtypes = c.POINTER(Buffer), c.c_uint64, c.c_uint64, c.c_uint
    lib.tep_rt_fmt_float.argtypes = c.POINTER(Buffer), c.c_double, c.c_uint
    lib.tep_rt_free.argtypes = [c.c_void_p]
    lib.tep_rt_buffer.argtypes = c.POINTER(Buffer), c.c_size_t, c.c_size_t
    return lib


def parse(lib, text):
    out = c.c_double(42)
    ok = lib.tep_rt_parse_f64(text, len(text), c.byref(out))
    return ok, bytes(out)


def fmt(lib, x, cap, single=False):
    b = Buffer()
    assert lib.tep_rt_buffer(c.byref(b), cap, 1)
    if isinstance(x, int):
        lib.tep_rt_fmt_int(c.byref(b), abs(x), abs(x) >> 64, x < 0)
    else:
        lib.tep_rt_fmt_float(c.byref(b), x, single)
    out = c.string_at(b.ptr, b.length)
    lib.tep_rt_free(b.ptr)
    return out, b.capacity


def check(old, new):
    rng = random.Random(905)
    ints = [i + d for i in [2**k for k in range(128)] + [10**k for k in range(39)]
            for d in (-1, 0, 1)]
    ints += [-i for i in ints if i <= 2**127] + [2**128 - 1]
    ints += [rng.randrange(-2**k, 2**k) for k in (16, 32, 64, 127) for _ in range(2500)]
    for x in ints:
        for cap in (0, 20, 21, 40):
            before = fmt(old, x, cap)
            assert fmt(new, x, cap) == before and before[0] == str(x).encode(), (x, cap)
    floats = [0., -0., math.inf, -math.inf, math.nan, -math.nan, 5e-324, 1e-4]
    for limit in (1e9, 1e17, 2.**53):
        floats += [math.nextafter(limit, 0.), limit, math.nextafter(limit, math.inf)]
    floats += [a + i / 512 for a in (0, -1, 10, 999, -99999, 10**9, 10**15)
               for i in range(512)]
    floats += [struct.unpack('d', rng.randbytes(8))[0] for _ in range(20000)]
    floats += [rng.randrange(-2**45, 2**45) / 512 for _ in range(10000)]
    for x in floats:
        for single in (False, True):
            v = c.c_float(x).value if single else x
            assert fmt(new, v, 0, single) == fmt(old, v, 0, single), (v, single)
    fields = [b'', b'.', b'-0', b'+.', b'-.0', b'e', b'1.e', b'1e23', b'1e-22',
              b'-1e-324', b'1e309', b'0' * 1000 + b'5e-324', b'9' * 19]
    for edge in (2**53 - 1, 2**53, 2**53 + 1):
        fields += [f'{edge}e{e}'.encode() for e in range(-23, 24)]
    for _ in range(20000):
        digits = str(rng.randrange(10**rng.randint(1, 19)))
        i = rng.randrange(len(digits) + 1)
        sign = rng.choice(['', '+', '-'])
        exp = rng.choice(['', 'e' + str(rng.randint(-30, 30))])
        fields += [(sign + digits[:i] + '.' + digits[i:] + exp).encode(),
                   bytes(rng.choices(b'0123eE+-. \0', k=rng.randrange(22)))]
    for text in fields:
        assert parse(old, text) == parse(new, text), text
    return dict(integer_formats=len(ints)*4, float_formats=len(floats)*2, fields=len(fields))


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(check(build(ROOT / 'target/dev5/base', Path(tmp) / 'old.so'),
                               build(ROOT, Path(tmp) / 'new.so'))))
