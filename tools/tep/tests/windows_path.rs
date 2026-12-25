//! Exercise std.path in the interpreter, independent of a Windows CRT/runner.
use std::{fs, process::Command};

#[test]
fn paths_use_the_compilation_targets_lexical_rules() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paths.tep");
    fs::write(
        &file,
        r#"
import std.path
fn main():
    let name = path.PathBuf.from("C:\\dir/file.txt")
    let child = name.join("next")
    if cfg("target_os=windows"):
        assert(name.is_absolute())
        assert(child.as_str() == "C:\\dir/file.txt\\next")
        assert(name.file_name().expect("file") == "file.txt")
        assert(name.parent().expect("dir") == "C:\\dir")
        assert(name.with_extension("rs").as_str() == "C:\\dir\\file.rs")
        assert(name.join("\\other").as_str() == "C:\\other")
        assert(name.join("D:\\new").as_str() == "D:\\new")
        assert(name.join("D:other").as_str() == "D:other")
        assert(path.PathBuf.from("C:").join("a").as_str() == "C:a")
        assert(path.PathBuf.from("D:log").is_relative())
        assert(path.PathBuf.from("\\sub").is_relative())
        assert(path.PathBuf.from("C:/x").parent().expect("root") == "C:/")
        assert(path.PathBuf.from("C:/").parent().is_none())
        assert(path.PathBuf.from("C:/./a/../../é").normalize().as_str() == "C:\\é")
        assert(path.PathBuf.from("C:foo/../bar").normalize().as_str() == "C:bar")
        assert(not name.starts_with("D:/dir"))
        assert(not name.starts_with("C:dir"))
        assert(name.strip_prefix("C:/dir").expect("matches").as_str() == "file.txt")
        let share = path.PathBuf.from("\\\\srv\\files")
        assert(share.is_absolute())
        assert(share.parent().is_none())
        assert(share.file_name().is_none())
        assert(share.join("logs").join("\\dir").as_str() == "\\\\srv\\files\\dir")
        assert(share.join("../foo").normalize().as_str() == "\\\\srv\\files\\foo")
        assert(share.join("foo").starts_with("//srv/files/"))
    else:
        assert(name.is_relative())
        assert(child.as_str() == "C:\\dir/file.txt/next")
        assert(path.PathBuf.from("ab\\cd").file_name().expect("file") == "ab\\cd")
        assert(path.PathBuf.from("/a/b").join("/foo").as_str() == "/foo")
        assert(path.PathBuf.from("/a//b/./c/../d").normalize().as_str() == "/a/b/d")
        assert(path.PathBuf.from("../../a/../b").normalize().as_str() == "../../b")
        assert(path.PathBuf.from("/a/b/c/d").strip_prefix("/a/b").expect("prefix").as_str() == "c/d")
"#,
    )
    .unwrap();
    for target in [
        "x86_64-pc-windows-gnu",
        "aarch64-pc-windows-msvc",
        "i686-unknown-linux-gnu",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(["interpret", "--target", target])
            .arg(&file)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
