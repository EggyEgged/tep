//! Driver-level checks include the same bundled sources as user programs.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn tep() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tep"))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn library_examples_agree_across_backends() {
    let work = tempfile::tempdir().unwrap();
    for (name, expected) in [
        ("collections", "25\n0\n26\n2\n27\nowned\n40\n"),
        ("numeric", "12\n6\n60\n13679457532755275413\n1\n9\n"),
        ("ordered", "new\n3\n5\n7\n1\n9\n"),
        ("queues", "a\nβ\n1\n2\n2\n4\n8\nβ\n"),
        ("stored", "4\n8\n12\nb\n3\n"),
        ("reductions", "9\n11\n9\n17\n8\n2\n1\n1\n2\n"),
        (
            "words",
            "HÉLLO, TEP!\n3\n4\nλab\nhihi\n世界世界\n-9223372036854775808\n255\n",
        ),
        ("vector_ops", "1\n5\n3\n1\na\nab\n"),
    ] {
        let src = work.path().join(format!("{name}.tep"));
        fs::copy(root().join(format!("examples/{name}.tep")), &src).unwrap();
        for args in [&["interpret"][..], &["run"], &["run", "--release"]] {
            let out = tep().args(args).arg(&src).output().unwrap();
            assert!(
                out.status.success(),
                "{name} {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(out.stdout, expected.as_bytes(), "{name} {args:?}");
            assert!(
                out.stderr.is_empty(),
                "{name}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}

#[test]
fn collections_enforce_key_constraints_and_borrowed_results() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("bad.tep");
    for (code, text) in [
        ("E0501", include_str!("../../../tests/reject/badkey.tep")),
        ("E0410", include_str!("../../../tests/reject/badmap.tep")),
    ] {
        fs::write(&src, text).unwrap();
        let out = tep().arg("check").arg(&src).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains(code));
    }
}

#[test]
fn hosted_operations_are_isolated_and_fallible() {
    let dir = tempfile::tempdir().unwrap();
    for (name, expected) in [
        ("host", "sample\nname? λ!\n1\n"),
        ("process", "literal * $(echo no) 🐍\n"),
    ] {
        let src = root().join(format!("tests/runtime/{name}.tep"));
        let exe = dir.path().join(name);
        let build = tep()
            .arg("build")
            .arg(src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let mut child = Command::new(&exe)
            .current_dir(dir.path())
            .env("TEP_FIXTURE", "test")
            .arg("sample")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if name == "host" {
            child
                .stdin
                .take()
                .unwrap()
                .write_all("λ\r\n".as_bytes())
                .unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stdout, expected.as_bytes());
        assert!(!dir.path().join("work").exists());
        if name == "host" {
            let eof = Command::new(&exe)
                .current_dir(dir.path())
                .arg("sample")
                .output()
                .unwrap();
            assert_eq!(eof.status.code(), Some(1));
            assert!(!eof.stderr.is_empty());
        }
    }
}

#[test]
fn mixed_operations_match_rust_collections() {
    use std::collections::{BTreeMap, VecDeque};
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("model.tep");
    fs::write(
        &src,
        r#"import alloc.collections.TreeMap
import alloc.collections.HashMap
import alloc.collections.Deque

fn main():
    var tree: TreeMap[i32, i32] = TreeMap.new()
    var hash: HashMap[i32, i32] = HashMap.new()
    var q: Deque[i32] = Deque.new()
    var state: i32 = 17
    for i in 0..2000:
        state = (state * 251 + 29) % 65521
        let key = (state % 127) * 32
        if state % 4 < 2:
            print(tree.insert(key, i).unwrap_or(-1))
            print(hash.insert(key, i).unwrap_or(-1))
            if state % 4 == 0:
                q.push_front(i)
            else:
                q.push_back(i)
        elif state % 4 == 2:
            print(tree.remove(&key).unwrap_or(-1))
            print(hash.remove(&key).unwrap_or(-1))
            print(q.pop_back().unwrap_or(-1))
        else:
            print(tree.get(&key).is_some())
            print(hash.contains_key(&key))
            print(q.pop_front().unwrap_or(-1))
        assert(tree.len() == hash.len())
    for (k, v) in tree.iter():
        print(k)
        print(v)
    for value in q.iter():
        print(value)
"#,
    )
    .unwrap();
    let mut map = BTreeMap::new();
    let mut queue = VecDeque::new();
    let mut state = 17;
    let mut expected = String::new();
    for i in 0..2000 {
        state = (state * 251 + 29) % 65521;
        let k = (state % 127) * 32;
        match state % 4 {
            0 | 1 => {
                let old = map.insert(k, i).unwrap_or(-1);
                expected.push_str(&format!("{old}\n{old}\n"));
                if state % 4 == 0 {
                    queue.push_front(i);
                } else {
                    queue.push_back(i);
                }
            }
            2 => {
                let old = map.remove(&k).unwrap_or(-1);
                expected.push_str(&format!(
                    "{old}\n{old}\n{}\n",
                    queue.pop_back().unwrap_or(-1)
                ));
            }
            _ => {
                let present = map.contains_key(&k);
                expected.push_str(&format!(
                    "{present}\n{present}\n{}\n",
                    queue.pop_front().unwrap_or(-1)
                ));
            }
        }
    }
    for (key, val) in map {
        expected.push_str(&format!("{key}\n{val}\n"));
    }
    for item in queue {
        expected.push_str(&format!("{item}\n"));
    }
    let out = tep().arg("run").arg(&src).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let actual = String::from_utf8(out.stdout).unwrap();
    for (line, (x, y)) in actual.lines().zip(expected.lines()).enumerate() {
        assert_eq!(x, y, "line {line}");
    }
    assert_eq!(actual.len(), expected.len());
}

#[test]
fn colliding_keys_keep_the_original_owner_through_growth() {
    let source = root().join("tests/runtime/hash_probe.tep");
    for args in [&["interpret"][..], &["run", "--release"]] {
        let out = tep().args(args).arg(&source).output().unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        assert_eq!(
            out.stdout,
            b"99\n0\n10\n1\n11\n2\n12\n3\n13\n4\n14\n5\n15\n6\n16\n"
        );
    }
}

#[test]
fn string_and_decimal_boundaries_agree() {
    for name in ["text_boundaries", "decimal"] {
        let source = root().join(format!("tests/runtime/{name}.tep"));
        for args in [&["interpret"][..], &["run"], &["run", "--release"]] {
            let out = tep().args(args).arg(&source).output().unwrap();
            assert!(
                out.status.success(),
                "{name} {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}
