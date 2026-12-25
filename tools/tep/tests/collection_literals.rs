use std::{fs, process::Command};

#[test]
fn collection_order_hash_bounds_and_closure_abi() {
    let project = tempfile::tempdir().unwrap();
    let path = project.path().join("collections.tep");
    fs::write(
        &path,
        r#"
import alloc.collections.HashMap
import alloc.collections.HashSet

fn observe(n: i32) -> i32:
    print(n)
    return n

fn main():
    let entries = [(3, 4), (1, 5)]
    let map = {observe(1): observe(2), ..entries}
    let set = {1, 2, ..[1, 3]}
    let selected = {i: i * 2 for i in 1..5 if i % 2 == 1}
    let squares = {i * i for i in -2..=2}
    let named = {"first": 3, "last": 7}
    assert(map.len() == 2)
    assert(*map.get(&1).expect("key") == 5)
    assert(*selected.get(&3).expect("key") == 6)
    assert(squares.len() == 3)
    assert(set.len() == 3)
    assert(named.len() == 2)
    let select: fn(&[i32]) -> &i32 = |xs| &xs[1]
    let values = [7, 8, 9]
    print(*select(&values))
    var a = 1
    var inc = ||:
        a += 1
        a
    print(inc())
    print(a)
"#,
    )
    .unwrap();
    for action in ["interpret", "run"] {
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .arg(action)
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stdout, b"1\n2\n8\n2\n2\n");
    }
}

#[test]
fn user_string_keys_are_never_implicitly_cloned() {
    let project = tempfile::tempdir().unwrap();
    let path = project.path().join("keys.tep");
    for (key, code) in [("name", "E0401"), ("&name", "E0501")] {
        let src = format!(
            "import alloc.collections.HashMap\nfn main():\n    let name = String.from(\"Alex\")\n    let ages = {{{key}: 25}}\n    print(&name)"
        );
        fs::write(&path, src).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && error.contains(code), "{error}");
    }
}
