use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn run(dir: &Path, args: &[&str], status: i32) -> Output {
    let result = Command::new(env!("CARGO_BIN_EXE_tep"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert_eq!(
        result.status.code(),
        Some(status),
        "{args:?}\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    result
}
#[test]
fn report_package() {
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();
    for name in [
        "tep.toml",
        "src/lib.tep",
        "src/main.tep",
        "tests/report.tep",
        "scores.txt",
    ] {
        let target = d.join(name);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/scores")
                .join(name),
            target,
        )
        .unwrap();
    }
    run(d, &["check"], 0);
    assert_eq!(
        run(d, &["test", "--frozen"], 0).stdout,
        b"4 passed, 0 failed\n"
    );
    let result = run(d, &["run", "--release"], 0);
    assert_eq!(result.stdout, b"2 of 3 passed\n");
    for (input, code, message) in [
        ("88\n\n105\n", 2, "line 3 exceeds 100\n"),
        ("0\n+1", 2, "line 2 needs an unsigned integer\n"),
        ("4294967296", 2, "line 1 needs an unsigned integer\n"),
    ] {
        fs::write(d.join("scores.txt"), input).unwrap();
        assert_eq!(run(d, &["run"], code).stderr, message.as_bytes());
    }
    fs::write(d.join("scores.txt"), [0xff]).unwrap();
    assert!(!run(d, &["run"], 1).stderr.is_empty());
    fs::remove_file(d.join("scores.txt")).unwrap();
    assert!(!run(d, &["run"], 1).stderr.is_empty());
    fs::write(
        d.join("tests/fail.tep"),
        "test \"a failure\":\n    panic(\"stop\")\ntest \"b survives\":\n    pass\n",
    )
    .unwrap();
    assert_eq!(run(d, &["test"], 1).stdout, b"5 passed, 1 failed\n");
}
#[test]
fn dependencies_and_receipts() {
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();
    run(d, &["new", "app"], 0);
    run(d, &["new", "math", "--lib"], 0);
    let app = d.join("app");
    fs::write(
        app.join("src/main.tep"),
        "import math\nfn main():\n    print(math.square(7))",
    )
    .unwrap();
    let mut manifest = fs::read_to_string(app.join("tep.toml")).unwrap();
    manifest.push_str("\n[dependencies]\nmath = { path = \"../math\", version = \"^0.1.0\" }\n");
    fs::write(app.join("tep.toml"), &manifest).unwrap();
    run(&app, &["fetch", "--offline"], 0);
    assert_eq!(run(&app, &["run", "--frozen"], 0).stdout, b"49\n");
    run(&app, &["build", "--frozen"], 0);
    let bin = app.join("build").join(tep_llvm::HOST).join("dev/bin/app");
    assert!(bin.is_file());
    fs::write(app.join("build/user-file"), "keep").unwrap();
    run(&app, &["clean"], 0);
    assert!(!bin.exists());
    assert!(app.join("build/user-file").is_file());
    let lock = fs::read_to_string(app.join("tep.lock")).unwrap();
    assert!(!lock.contains(&d.to_string_lossy().to_string()));
    fs::write(app.join("tep.toml"), manifest.replace("^0.1.0", "^0.2.0")).unwrap();
    let e = run(&app, &["build", "--frozen"], 3);
    assert!(String::from_utf8_lossy(&e.stderr).contains("P0102"));
    assert_eq!(fs::read_to_string(app.join("tep.lock")).unwrap(), lock);
}

#[test]
fn transactional_dependency_edits() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    run(root, &["new", "app"], 0);
    run(root, &["new", "math", "--lib"], 0);
    let app = root.join("app");
    let file = app.join("tep.toml");
    let lock = app.join("tep.lock");
    fs::write(
        &file,
        format!("# project note\n{}", fs::read_to_string(&file).unwrap()),
    )
    .unwrap();
    run(&app, &["fetch"], 0);
    let snapshot = || (fs::read(&file).unwrap(), fs::read(&lock).unwrap());
    let original = snapshot();
    for bad in [
        &["add", "math", "--path", "../math", "--requirement", ">=2"][..],
        &["add", "oops", "--path", "."],
        &["remove", "absent"],
    ] {
        run(&app, bad, 3);
        assert_eq!(snapshot(), original);
    }
    run(
        &app,
        &["add", "math", "--path", "../math", "--requirement", "^0.1"],
        0,
    );
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("# project note")
    );
    let added = snapshot();
    run(&app, &["add", "math", "--path", "../math"], 3);
    assert_eq!(snapshot(), added);
    fs::write(
        app.join("src/main.tep"),
        "import math\nfn main():\n    print(math.square(7))",
    )
    .unwrap();
    assert_eq!(run(&app, &["run", "--frozen"], 0).stdout, b"49\n");
    run(&app, &["remove", "math"], 0);
    assert_eq!(snapshot().1, original.1);
    run(&app, &["check", "--frozen"], 1);
}

#[test]
fn checked_public_api_only() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    run(dir, &["new", "api", "--lib"], 0);
    let root = dir.join("api");
    let lib = root.join("src/lib.tep");
    fs::write(&lib, "## A <script> & note\npub fn convert(\n    x: i32,\n) -> i32:\n    return private(x)\nfn private(x: i32) -> i32:\n    return x\npub struct Data:\n    pub size: usize\n    hidden: bool").unwrap();
    run(&root, &["doc"], 0);
    let output = root.join("build/doc/index.html");
    let html = fs::read_to_string(&output).unwrap();
    assert!(html.contains("A &lt;script&gt; &amp; note") && html.contains("size: usize"));
    assert!(html.contains("Search declarations") && html.contains("item.textContent"));
    assert!(html.contains("x: i32") && html.contains("-&gt; i32"));
    assert!(!html.contains("private") && !html.contains("hidden"));
    fs::write(lib, "pub fn invalid(x: Nope):\n    pass").unwrap();
    run(&root, &["doc"], 1);
    assert_eq!(fs::read_to_string(output).unwrap(), html);
}

#[test]
fn change_to_a_dependency_generic_body_invalidates_native_output() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    run(root, &["new", "app"], 0);
    run(root, &["new", "choice", "--lib"], 0);
    let app = root.join("app");
    run(&app, &["add", "choice", "--path", "../choice"], 0);
    let lib = root.join("choice/src/lib.tep");
    fs::write(
        app.join("src/main.tep"),
        "import choice\nfn main():\n    print(choice.select(1, 2))",
    )
    .unwrap();
    let bin = app.join("build").join(tep_llvm::HOST).join("dev/bin/app");
    for (answer, stdout) in [("left", "1\n"), ("right", "2\n")] {
        fs::write(
            &lib,
            format!("pub fn select[T](left: T, right: T) -> T:\n    return {answer}"),
        )
        .unwrap();
        run(&app, &["build", "--frozen"], 0);
        assert_eq!(
            Command::new(&bin).output().unwrap().stdout,
            stdout.as_bytes()
        );
        let repeat = run(&app, &["build", "--verbose", "--frozen"], 0);
        assert!(String::from_utf8_lossy(&repeat.stderr).contains("Fresh"));
    }
}

#[test]
fn virtual_workspace_members_selection_and_coherence() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("tep.toml"),
        "[workspace]\nmembers=['shared','app']",
    )
    .unwrap();
    for name in ["app", "shared"] {
        fs::create_dir_all(root.join(name).join("src")).unwrap();
        let deps = if name == "app" {
            "[dependencies]\ncommon={path='../shared',version='1'}"
        } else {
            ""
        };
        fs::write(
            root.join(name).join("tep.toml"),
            format!("[package]\nname='{name}'\nversion='1.0.0'\nedition='1'\n{deps}"),
        )
        .unwrap();
    }
    fs::write(root.join("shared/src/lib.tep"),"pub struct S:\n    pub n: i32\npub trait T:\n    fn number(&self) -> i32\npub fn answer() -> i32:\n    return 42").unwrap();
    let main = root.join("app/src/main.tep");
    fs::write(
        &main,
        "import common\nfn main():\n    print(common.answer())",
    )
    .unwrap();
    run(root, &["build"], 0);
    run(root, &["check", "--frozen"], 0);
    assert_eq!(
        run(root, &["run", "-p", "app", "--frozen"], 0).stdout,
        b"42\n"
    );
    let bin = root
        .join("build/app")
        .join(tep_llvm::HOST)
        .join("dev/bin/app");
    assert!(bin.is_file());
    run(root, &["run"], 3);
    run(root, &["check", "-p", "missing"], 3);
    run(root, &["clean", "-p", "app"], 0);
    assert!(!bin.exists());
    fs::write(&main,"import common\nimpl common.T for common.S:\n    fn number(&self) -> i32:\n        return self.n\nfn main():\n    pass").unwrap();
    let diagnostic = run(root, &["check", "-p", "app"], 1);
    assert!(
        String::from_utf8_lossy(&diagnostic.stderr).contains("E0502"),
        "{diagnostic:?}"
    );
    fs::write(root.join("tep.toml"), "[workspace]\nmembers=['app','app']").unwrap();
    run(root, &["build"], 3);
}

#[test]
fn doc_submodules_source_links_trait_impl_and_doc_tests() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("docs_pkg");
    run(temp.path(), &["new", "docs_pkg", "--lib"], 0);
    fs::write(
        root.join("src/helper.tep"),
        "## Double a number.\n## ```tep\n## assert(docs_pkg.twice(3) == 6)\n## ```\npub fn twice(n: i32) -> i32:\n    return n * 2\n",
    )
    .unwrap();
    fs::write(
        root.join("src/lib.tep"),
        "import package.helper\n## Printable contract.\npub trait Val:\n    ## Return integer value.\n    fn val(&self) -> i32\n## Wrapper type.\npub struct Num:\n    ## Inner integer.\n    pub n: i32\nimpl Val for Num:\n    ## Return inner value.\n    fn val(&self) -> i32:\n        return self.n\n## Re-export helper.\npub fn twice(x: i32) -> i32:\n    return helper.twice(x)\n",
    )
    .unwrap();
    run(&root, &["fetch"], 0);
    run(&root, &["doc", "--frozen"], 0);
    let doc_dir = root.join("build/doc");
    let index = fs::read_to_string(doc_dir.join("index.html")).unwrap();
    assert!(index.contains("impl Val for Num"), "{index}");
    assert!(index.contains("src/lib.html#L"), "{index}");
    assert!(index.contains("helper.html"), "{index}");
    assert!(!index.contains("private") && !index.contains("hidden"));
    assert!(doc_dir.join("helper.html").is_file());
    let src_html = fs::read_to_string(doc_dir.join("src/lib.html")).unwrap();
    assert!(src_html.contains("id=\"L1\"") && src_html.contains("import package.helper"));

    let doc_test = run(&root, &["test", "--doc", "--frozen"], 0);
    assert_eq!(doc_test.stdout, b"1 passed, 0 failed\n");

    // Stale lockfile must be rejected by both `test --frozen` and `doc --frozen`.
    fs::write(
        root.join("tep.toml"),
        "[package]\nname = 'docs_pkg'\nversion = '0.2.0'\nedition = '1'\n",
    )
    .unwrap();
    assert!(
        String::from_utf8_lossy(&run(&root, &["test", "--frozen"], 3).stderr).contains("P0102")
    );
    assert!(String::from_utf8_lossy(&run(&root, &["doc", "--frozen"], 3).stderr).contains("P0102"));
}

#[test]
fn workspace_fmt_add_remove_and_doc_index() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("tep.toml"),
        "[workspace]\nmembers = ['shared', 'app']\n",
    )
    .unwrap();
    for name in ["shared", "app"] {
        fs::create_dir_all(root.join(name).join("src")).unwrap();
        fs::write(
            root.join(name).join("tep.toml"),
            format!("[package]\nname = '{name}'\nversion = '1.0.0'\nedition = '1'\n"),
        )
        .unwrap();
    }
    fs::write(
        root.join("shared/src/lib.tep"),
        "## Return answer.\npub fn answer()->i32:\n    return 42\n",
    )
    .unwrap();
    fs::write(
        root.join("app/src/main.tep"),
        "fn main():\n    print(1+2)\n",
    )
    .unwrap();

    // `fmt` works across the workspace without creating `tep.lock`.
    run(root, &["fmt"], 0);
    assert!(
        fs::read_to_string(root.join("app/src/main.tep"))
            .unwrap()
            .contains("1 + 2")
    );
    assert!(!root.join("tep.lock").exists());
    assert!(!root.join("shared/tep.lock").exists());
    assert!(!root.join("app/tep.lock").exists());

    // `add` without `-p` fails with exit code 3 in a workspace.
    run(root, &["add", "common", "--path", "shared"], 3);
    run(root, &["add", "common", "--path", "shared", "-p", "app"], 0);
    run(root, &["remove", "common", "-p", "app"], 0);

    // Workspace `doc` produces a top-level index linking member docs.
    run(root, &["doc"], 0);
    let ws_index = fs::read_to_string(root.join("build/doc/index.html")).unwrap();
    assert!(ws_index.contains("../app/doc/index.html"), "{ws_index}");
    assert!(ws_index.contains("../shared/doc/index.html"), "{ws_index}");
}

#[test]
fn incremental_cache_hits_and_cleans_preserving_user_file() {
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();
    run(d, &["new", "cached"], 0);
    let app = d.join("cached");
    run(&app, &["build", "--verbose"], 0);
    let inc = app
        .join("build")
        .join(tep_llvm::HOST)
        .join("dev/incremental");
    assert!(inc.is_dir());
    let json_files: Vec<_> = fs::read_dir(&inc)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|s| s == "json"))
        .collect();
    assert_eq!(json_files.len(), 1);
    let repeat = run(&app, &["build", "--verbose"], 0);
    if env!("TEP_SYSTEM_SNAPSHOT").is_empty() {
        // An unknown native installation cannot prove the host link inputs.
        assert!(String::from_utf8_lossy(&repeat.stderr).contains("Built"));
        let object = &["build", "--verbose", "--emit", "obj"];
        run(&app, object, 0);
        assert!(String::from_utf8_lossy(&run(&app, object, 0).stderr).contains("Fresh"));
    } else {
        assert!(String::from_utf8_lossy(&repeat.stderr).contains("Fresh"));
    }
    fs::write(app.join("build/user-file"), "keep").unwrap();
    run(&app, &["clean"], 0);
    assert!(!json_files[0].exists());
    assert!(app.join("build/user-file").is_file());
}
