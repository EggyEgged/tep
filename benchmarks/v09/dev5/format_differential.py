"""Compare optimized and ordinary interpolation with the frozen dev.4 driver."""
import argparse
import os
from pathlib import Path
import random
import resource
import subprocess as sp
import tempfile

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / 'target/dev5/base'
ENV = dict(os.environ, ASAN_OPTIONS='detect_leaks=1', UBSAN_OPTIONS='halt_on_error=1')


def build(work, source, driver, root, name, fail=False):
    ir = sp.check_output([driver, 'build', '--release', '--emit', 'ir', source])
    sp.run(['opt', '-passes=verify', '-disable-output', '-'], input=ir, check=True)
    if root == ROOT:
        assert (b'@tep_rt_decimal(' in ir) != fail
        ir = b'\n'.join(line[:-1]+b'sanitize_address {' if line.startswith(b'define ')
                         and line.endswith(b' {') else line for line in ir.splitlines()) + b'\n'
    ll = work / f'{name}.ll'
    ll.write_bytes(ir)
    flags = ['-fsanitize=address,undefined', '-fno-omit-frame-pointer'] if root == ROOT else []
    if fail:
        flags += [ROOT / 'tests/runtime/fail_growth.c', '-Wl,--wrap=realloc']
    sp.run(['clang', '-O2', '-pthread', ll, root / 'runtime/host.c', *flags,
            '-lm', '-ldl', '-o', work / name], check=True)
    return sp.run([work / name], env=ENV, cwd=work, capture_output=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--driver', type=Path, default=ROOT / 'target/release/tep')
    args = p.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        source = work / 'check.tep'
        rng = random.Random(905)
        numbers = [-(2**127), 2**127 - 1, 0]
        for k in range(1, 39):
            numbers.extend([s * (10**k+d) for s in (-1, 1) for d in (-1, 0, 1)])
        for k in (8, 16, 32, 64, 127):
            numbers.extend(rng.randrange(-2**k, 2**k) for _ in range(128))
        source.write_text('''fn escaped(x: i128) -> String:
    return f"{{λ {x} 🐍}}"

fn main():
    let inputs: [i128; ''' + str(len(numbers)) + '] = [' + ', '.join(map(str, numbers)) + ''']
    for i in 0..inputs.len():
        let x = inputs[i]
        let line = f"λ{x}🐍 {i} {x}"
        let held = escaped(x)
        print(line.as_str())
        print(held)
        print(held.capacity())
        print(f"{x:06x}")
''')
        old = build(work, source, BASE / 'target/release/tep', BASE, 'old')
        new = build(work, source, args.driver.resolve(), ROOT, 'new')
        assert old.returncode == new.returncode == 0, (old.stderr, new.stderr)
        assert old.stdout == new.stdout and not old.stderr and not new.stderr
        source.write_text('''fn main():
    let s = f"{123}:ok"
    print(s.capacity())
''')
        old = build(work, source, BASE / 'target/release/tep', BASE, 'old', True)
        new = build(work, source, args.driver.resolve(), ROOT, 'new', True)
        assert old.returncode == new.returncode != 0
        assert old.stderr == new.stderr == b'panic at format: allocation failed\n'
        print(len(numbers), 'integer rows and escaped-owner allocation failure matched')


if __name__ == '__main__':
    main()
