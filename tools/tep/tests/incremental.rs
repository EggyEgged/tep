//! End-to-end invalidation and publication tests. All files remain private
//! to the test, including HOME, so local registrations cannot affect results.
#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::fs::symlink,
    path::Path,
    process::{Command, Output},
};

fn tep(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tep"));
    cmd.current_dir(dir)
        .env("TEP_HOME", dir.join("home"))
        .env("HOME", dir)
        .env("XDG_CACHE_HOME", dir.join("cache"));
    cmd
}

fn build(dir: &Path, args: &[&str]) -> Output {
    let out = tep(dir).args(["build", "-v"]).args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    out
}

fn output(path: &Path) -> Vec<u8> {
    let run = Command::new(path).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    run.stdout
}

#[test]
fn trivia_matches_clean_debug_output_but_code_and_line_moves_invalidate() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let src = root.join("main.tep");
    let bin = root.join("main");
    let original = "# aaa\nfn main():\n    print(42)\n";
    fs::write(&src, original).unwrap();
    build(root, &["main.tep"]);
    let first = fs::read(&bin).unwrap();
    let changed = "# bbb\nfn main():\n    print(42)\n# λ\n \n";
    fs::write(&src, changed).unwrap();
    build(root, &["main.tep"]);
    build(root, &["main.tep", "-o", "clean"]);
    assert_eq!(first, fs::read(&bin).unwrap());
    assert_eq!(first, fs::read(root.join("clean")).unwrap());
    fs::write(&src, format!("\n{changed}")).unwrap();
    build(root, &["main.tep"]);
    assert_ne!(fs::read(&bin).unwrap(), first);
    fs::write(&src, changed.replace("42", "93")).unwrap();
    build(root, &["main.tep"]);
    assert_eq!(output(&bin), b"93\n");
    for invalid in [format!("{changed}#\0\n"), changed.replace("42", "missing")] {
        fs::write(&src, invalid).unwrap();
        let bad = tep(root).args(["build", "main.tep"]).output().unwrap();
        assert!(!bad.status.success(), "{bad:?}");
    }
}

#[test]
fn simultaneous_builds_and_interrupted_cache_do_not_publish_stale_results() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let src = root.join("main.tep");
    let bin = root.join("main");
    fs::write(&src, "fn main():\n    print(1)\n").unwrap();
    let children: Vec<_> = (0..3)
        .map(|_| tep(root).args(["build", "main.tep"]).spawn().unwrap())
        .collect();
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(output(&bin), b"1\n");
    let file = fs::read_dir(root.join("cache/tep/incremental").join(tep_llvm::HOST))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .unwrap();
    fs::write(&file, "{\"fingerprint\":").unwrap();
    fs::write(&src, "fn main():\n    print(2)\n").unwrap();
    build(root, &["main.tep"]);
    assert_eq!(output(&bin), b"2\n");
    // A partial user-visible artifact must fail closed. Its integrity
    // cannot be inferred from the adjacent valid receipt alone.
    fs::write(&bin, b"partial").unwrap();
    assert!(
        !tep(root)
            .args(["build", "main.tep"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(fs::read(bin).unwrap(), b"partial");
}

#[test]
fn retargeted_and_missing_modules_cannot_reuse_a_canonical_file() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("tep.toml"),
        "[package]\nname='demo'\nversion='0.1.0'\nedition='1'\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.tep"),
        "import package.helper\nfn main():\n    print(helper.answer())\n",
    )
    .unwrap();
    for i in [1, 2] {
        fs::write(
            root.join(format!("src/v{i}.tep")),
            format!("pub fn answer() -> i32:\n    return {i}\n"),
        )
        .unwrap();
    }
    let imported = root.join("src/helper.tep");
    let bin = root.join("build").join(tep_llvm::HOST).join("dev/bin/demo");
    for i in [1, 2] {
        symlink(format!("v{i}.tep"), &imported).unwrap();
        build(root, &[]);
        assert_eq!(output(&bin), format!("{i}\n").as_bytes());
        fs::remove_file(&imported).unwrap();
    }
    assert!(!tep(root).arg("build").output().unwrap().status.success());
}

#[test]
fn opaque_driver_or_library_search_never_claims_fresh() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("main.tep"), "fn main():\n    print(3)\n").unwrap();
    build(root, &["main.tep"]);
    for _ in 0..2 {
        let build = tep(root)
            .env("LIBRARY_PATH", root)
            .args(["build", "-v", "main.tep"])
            .output()
            .unwrap();
        assert!(build.status.success(), "{build:?}");
        assert!(String::from_utf8_lossy(&build.stderr).contains("Built"));
    }
    let broken = tep(root)
        .env("TEP_CLANG", root.join("missing-clang"))
        .args(["build", "main.tep"])
        .output()
        .unwrap();
    assert!(!broken.status.success());
    assert_eq!(output(&root.join("main")), b"3\n");
}
