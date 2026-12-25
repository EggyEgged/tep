#!/usr/bin/env python3
"""Cross-build a development compiler on Linux. Requires local toolchains."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess

TARGETS = {
    "x86_64-pc-windows-gnu": "x86_64-windows-gnu",
    "aarch64-apple-darwin": "aarch64-macos",
}

# Zig supplies its own startup files and C runtime. Rust's GNU defaults
# name GCC libraries. Use Zig's unwind implementation and MinGW import lib.
WRAPPER = '''#!/usr/bin/env python3
import os, sys
target = os.environ["TEP_DRIVER_TARGET"]
args = [a for a in sys.argv[1:] if not a.startswith(("--target=", "-mmacosx-version-min="))]
if target == "x86_64-windows-gnu":
    defaults = ("-Wl,-Bdynamic", "-Wl,-Bstatic", "-lmsvcrt", "-lgcc", "-l:libpthread.a",
                "-nodefaultlibs", "-lmingwex", "-lmingw32", "-fno-use-linker-plugin")
    replace = {"-lsynchronization": "-lapi-ms-win-core-synch-l1-2-0", "-lgcc_eh": "-lunwind"}
    args = [replace.get(a, a) for a in args if a not in defaults]
else:
    # No iconv references in this driver. Zig provides libSystem stubs.
    args = [a for a in args if a not in ("-liconv", "-nodefaultlibs")]
zig = os.environ["TEP_ZIG"]
os.execv(zig, [zig, "cc", "-target", target, *args])
'''

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("--sysroot", type=Path, help="unpacked Rust target sysroot")
    opts = parser.parse_args()
    zig = shutil.which(os.environ.get("TEP_ZIG", "zig"))
    if not zig:
        parser.error("set TEP_ZIG to Zig 0.15.2")
    root = Path(__file__).resolve().parents[1]
    target = opts.target
    tools = root / "target/cross-driver" / target
    tools.mkdir(parents=True, exist_ok=True)
    cc, ar = tools / "cc", tools / "zig-ar"
    cc.write_text(WRAPPER)
    ar.write_text('#!/bin/sh\nexec "$TEP_ZIG" ar "$@"\n')
    for tool in [cc, ar]:
        tool.chmod(0o755)
    if "windows" in target:
        dlltool = shutil.which("llvm-dlltool")
        if not dlltool:
            parser.error("install LLVM dlltool for Windows import libraries")
        tool = tools / "x86_64-w64-mingw32-dlltool"
        if not tool.is_symlink():
            tool.symlink_to(dlltool)
    key = "CARGO_TARGET_" + target.upper().replace("-", "_")
    env = {**os.environ, "TEP_ZIG": str(Path(zig).absolute()),
           "TEP_DRIVER_TARGET": TARGETS[target], "TEP_CLANG": str(cc),
           "CC_" + target: str(cc), "AR_" + target: str(ar), key + "_LINKER": str(cc),
           "PATH": str(tools) + os.pathsep + os.environ["PATH"]}
    if opts.sysroot:
        env[key + "_RUSTFLAGS"] = "--sysroot=" + str(opts.sysroot.resolve(strict=True))
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "tep",
                    "--target", target], cwd=root, env=env, check=True)

if __name__ == "__main__":
    main()
