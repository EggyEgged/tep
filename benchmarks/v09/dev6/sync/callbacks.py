"""Check direct closure IR, dynamic dispatch, zero-sized environments and rejections."""
from pathlib import Path
import re
import subprocess as sp
import sys
import tempfile

compiler = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/release/tep")
src = "tests/concurrency/par_callbacks.tep"
for mode in ([], ["--release"]):
    ir = sp.check_output([compiler, "build", src, *mode, "--emit", "ir"], text=True)
    sp.run(["opt", "-passes=verify", "-disable-output"], input=ir, text=True, check=True)

    def body(name):
        return re.search(r"^define [^\n]+@tep\." + name + r"\(.*?^}", ir, re.M | re.S)[0]

    stateless = body("stateless")
    chunk = body(r"stateless\.__par_chunk_\w+")
    combine = body(r"stateless\.__par_combine_\w+")
    assert re.search(r"alloca \{ \{ *\}, \{ *\}, \{ *\} \}", stateless)
    assert len(re.findall(r"call i(1|32) @tep\.stateless\.__closure_", chunk)) == 3
    assert "call i32 @tep.stateless.__closure_" in combine
    assert not re.search(r"call i(1|32) %", chunk + combine)
    assert "call i32 %" in body(r"dynamic\.__par_chunk_\w+")
    assert "@llvm.smul.with.overflow.i32" in ir

reject = {
    "E0501": """fn bump(n: &mut i32) -> i32:
    *n += 1
    return *n

fn main():
    var n = 0
    let xs = [1, 2]
    print(xs.par_iter().map(|x| *x + bump(&mut n)).sum())
""",
    "E0505": """import std.sync
fn main():
    let rc = sync.Rc.new(1)
    let xs = [1, 2]
    print(xs.par_iter().map(|x| *x + *rc).sum())
""",
}
with tempfile.TemporaryDirectory() as tmp:
    for code, source in reject.items():
        path = Path(tmp) / "rejection.tep"
        path.write_text(source)
        result = sp.run([compiler, "check", path], capture_output=True, text=True)
        assert result.returncode != 0 and code in result.stderr, result.stderr
print("parallel callback IR and safety checks passed")
