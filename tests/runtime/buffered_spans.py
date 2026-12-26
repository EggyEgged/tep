"""Replay every byte consumed on blank, oversized, malformed and split lines."""
import argparse
from pathlib import Path
import random
import subprocess
import tempfile


def cases():
    yield from (b'', b'\n', b'\r\n', b'\r', b'\r\r\n', b'a\rXafter\n', b'\xff\r\nA',
                b'\x00\n\n\xf0', b'abcde\r\r\n', 'λ\r\n🐍\n🪺'.encode(),
                b'x' * 8191 + b'\r\n' + b'y' * 8192 + b'\n')
    rng = random.Random(11923)
    for _ in range(128):
        yield bytes(rng.choices(b'abcd\r\r\n\n\0\xff\xed\x8d', k=rng.randrange(1, 180)))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--base', default='target/dev6/base/target/release/tep')
    p.add_argument('--candidate', default='target/release/tep')
    args = p.parse_args()
    with tempfile.TemporaryDirectory() as d:
        work = Path(d)
        inputs = []
        for i, blob in enumerate(cases()):
            name = work / f'records-{i}'
            name.write_bytes(blob)
            inputs.append(name)
        for label in ('base', 'candidate'):
            subprocess.run([getattr(args, label), 'build', '--release', Path(__file__).with_suffix('.tep'),
                            '-o', work/label], check=True)
        for i in range(0, len(inputs), 12):
            outputs = [subprocess.check_output([work/k, *inputs[i:i+12]], cwd=d, timeout=90)
                       for k in ('base', 'candidate')]
            if outputs[0] != outputs[1]:
                raise ValueError(f'line contents, errors or cursor mismatch from input {i}')
        print(f'Matched {len(inputs)} files at 7 capacities and 7 limits, including unlimited')


if __name__ == '__main__':
    main()
