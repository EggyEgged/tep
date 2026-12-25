"""Build the exact same out-of-tree phase probe against two compiler trees."""
from pathlib import Path
import shutil
import subprocess


def build_probe(root, dest, semantic=False):
    dest.mkdir(parents=True, exist_ok=True)
    probe = Path(__file__).with_suffix(".rs")
    name = "probe"
    target = dest / "target"
    if semantic:
        name = "semantic"
        probe = probe.with_name("semantics.rs")
        dest = dest / "semantics"
        dest.mkdir(exist_ok=True)
        shutil.copyfile(root / "compiler/tep_compiler/src/infer.rs", dest / "infer.rs")
    if not (dest / "probe.rs").exists() or (dest / "probe.rs").read_bytes() != probe.read_bytes():
        shutil.copyfile(probe, dest / "probe.rs")
    crates = ["tep_frontend", "tep_compiler"]
    if not semantic:
        crates.append("tep_llvm")
    deps = "".join(f'{crate} = {{ path = "{root}/compiler/{crate}" }}\n' for crate in crates)
    (dest / "Cargo.toml").write_text(
        f'[workspace]\n[package]\nname="{name}"\nversion="0.0.0"\nedition="2024"\n'
        f'[[bin]]\nname="{name}"\npath="probe.rs"\n[profile.release]\nlto="thin"\n'
        '[dependencies]\n' + deps)
    shutil.copyfile(root / "Cargo.lock", dest / "Cargo.lock")
    subprocess.run(["cargo", "build", "--release", "--offline", "--target-dir", target], cwd=dest, check=True)
    return target / "release" / name


if __name__ == "__main__":
    import sys
    print(build_probe(*[Path(x).resolve() for x in sys.argv[1:]]))
