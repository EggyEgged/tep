#!/usr/bin/env python3
"""Expose actual x86-64 frame allocation sites for manual IR cross-checks."""
import argparse
import json
from pathlib import Path
import re
import subprocess

from bench import LAB, digest


def sites(path):
    asm = subprocess.check_output(["objdump","-dC","--no-show-raw-insn",path],text=True)
    caller = None
    previous = []
    result = []
    for line in asm.splitlines():
        match = re.fullmatch(r'[0-9a-f]+ <(.+)>:',line)
        if match:
            caller = match[1]
            previous = []
        if re.search(r'\bcall\s+\w+ <tep_rt_async_alloc>$',line):
            # First integer argument uses %edi. Fail closed on unfamiliar
            # selection, long setup sequences or register-dependent sizes.
            for i,instr in enumerate(reversed(previous[-5:])):
                if not re.search(r'%(?:[re]di|di|dil)\b',instr):
                    continue
                size = re.search(r'\bmov\s+\$(0x[0-9a-f]+),%edi$',instr)
                assert size, instr
                result.append(dict(caller=caller, bytes=int(size[1],16),
                                   instructions=[x.strip() for x in previous[-i-1:] + [line]]))
                break
            else:
                raise ValueError(line)
        previous.append(line)
    assert result
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--id",default="loopback")
    args = parser.parse_args()
    assert Path(args.id).name == args.id and args.id not in ("base","","..",".")
    dest = LAB / "net" / args.id
    inputs = json.loads((dest / "build.json").read_text())
    result = {}
    for lang in ("dev5","tep"):
        binary = dest / lang
        sha = digest(binary)
        assert sha == inputs["builds"][lang]["sha256"]
        result[lang] = dict(sha256=sha, sites=sites(binary))
    (dest / "frames.json").write_text(json.dumps(result,indent=2)+"\n")
