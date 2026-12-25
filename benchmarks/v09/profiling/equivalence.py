"""Differential ownership diagnostics and successful MIR, with a separate move oracle."""
import random
from pathlib import Path
import subprocess
import sys
import tempfile

rng = random.Random(90317)
with tempfile.TemporaryDirectory() as tmp:
    source = Path(tmp) / "moves.tep"
    for case in range(100):
        n = rng.choice([1, 2, 8, 17, 32, 64, 127])
        moved, read = rng.randrange(n), rng.randrange(n)
        if case % 2:
            read = moved
        field, use = rng.choice("ab"), rng.choice("ab")
        repair = rng.random() < .25
        program = ("struct Owner:\n    i: i32\nstruct Pair:\n    a: Owner\n    b: Owner\n"
                   "fn exercise(flag: bool):\n")
        for i in range(n):
            program += f"    var x{i} = Pair(a=Owner(i={i}), b=Owner(i={i+1}))\n"
        program += f"    if flag:\n        drop(x{moved}.{field})\n"
        if repair:
            program += f"        x{moved}.{field} = Owner(i=77)\n"
        program += f"    print(x{read}.{use}.i)\nfn main():\n    exercise(true)\n"
        source.write_text(program)
        outputs = []
        for tep in sys.argv[1:]:
            p = subprocess.run([tep, "build", source, "--emit", "mir", "--color", "never"],
                               capture_output=True, timeout=60)
            outputs.append((p.returncode, p.stdout, p.stderr))
        reject = read == moved and use == field and not repair
        if (len(set(outputs)) != 1 or outputs[0][0] != int(reject)
                or reject and b"E0401" not in outputs[0][2]):
            raise RuntimeError((case, program, [x[2][:500] for x in outputs]))
print("100 seeded move, branch, repair and sibling cases matched")
