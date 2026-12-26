"""Check optimized text operations against the frozen dev.4 driver on Linux."""
import argparse
import itertools
from pathlib import Path
import random
import subprocess as sp
import tempfile

DRIVER = '''
import std.env
fn code(e: ParseIntError) -> i32:
    match e:
        case ParseIntError.InvalidDigit:
            return -1
        case ParseIntError.Empty:
            return -2
        case ParseIntError.Overflow:
            return -3

fn main():
    let args = env.args().expect("args")
    var buf = String.new()
    var v: Vec[u8] = Vec.with_capacity(37)
    for i in 1..args.len():
        let t = args[i].as_str()
        buf.push_str(t)
        v.extend_from_slice(t.bytes())
        assert(buf.as_str() == String.from_utf8(v.clone()).expect("UTF-8").as_str())
        print(buf.capacity())
        print(v.capacity())
        print(t.char_count())
        for d in ["a", "::", "λ", "́", "🪁", "aaa", ""]:
            print(t.find(d).unwrap_or(usize.MAX))
            print(t.rfind(d).unwrap_or(usize.MAX))
            let counts: [usize; 5] = [0, 1, 2, 4, 200]
            for count in counts:
                let parts = t.splitn(count, d)
                print(parts.capacity())
                for part in &parts:
                    print(*part)
        let bases: [u64; 8] = [0, 2, 8, 10, 16, 32, 36, 37]
        for base in bases:
            match t.parse_radix(base):
                case Ok(value):
                    print(value)
                case Err(e):
                    print(code(e))
        match t.parse_u64():
            case Ok(value):
                print(value)
            case Err(e):
                print(code(e))
        match t.parse_u32():
            case Ok(value):
                print(value)
            case Err(e):
                print(code(e))
'''


def cases():
    rng = random.Random(4297)
    for i in range(65):
        yield 'a' * i
        yield 'λ' * i + '🪁' + 'x' * (65-i)
    for i in range(1, 65):
        for j in (-1, 0, 1):
            yield str(2**i+j)
            yield str(2**i+j) + '?'
    for _ in range(2048):
        yield ''.join(rng.choices(rng.choice(('1234567890', 'fFaBc01', 'aaa:́λ🪁')), k=rng.randrange(81)))
    yield '012α' * 1900


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--base', default='target/dev5/base/target/release/tep')
    parser.add_argument('--candidate', default='target/release/tep')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp)/'check.tep'
        src.write_text(DRIVER)
        binaries = [Path(tmp)/name for name in ('before', 'after')]
        for exe, tool in zip(binaries, [args.base, args.candidate]):
            sp.run([tool, 'build', src, '--release', '-o', exe], check=True)
        inputs, count = cases(), 0
        while batch := list(itertools.islice(inputs, 32)):
            a, b = (sp.check_output([exe, *batch]) for exe in binaries)
            if a != b:
                raise ValueError(f'Output mismatch in batch starting at {count}')
            count += len(batch)
        print(f'Matched {count} integer, Unicode, split and append cases including capacities')


if __name__ == '__main__':
    main()
