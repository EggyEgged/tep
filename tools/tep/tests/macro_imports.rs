use std::{
    fs,
    process::{Command, Output},
};

fn project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for pkg in ["example", "utilities"] {
        let root = tmp.path().join(pkg);
        fs::create_dir_all(root.join("src")).unwrap();
        let deps = if pkg == "example" {
            "[dependencies]\nutil = {path='../utilities'}\n"
        } else {
            ""
        };
        fs::write(
            root.join("tep.toml"),
            format!("[package]\nname='{pkg}'\nversion='1.0.0'\nedition='1'\n{deps}"),
        )
        .unwrap();
    }
    fs::write(
        tmp.path().join("utilities/src/lib.tep"),
        "macro add(x: expr) = x + 1\npub macro next(x: expr) = add!(x)\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("example/src/math.tep"),
        "import util.next\npub macro twice(x: expr) = next!(x) * 2\n",
    )
    .unwrap();
    tmp
}
fn tep(project: &tempfile::TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tep"))
        .current_dir(project.path().join("example"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn nested_templates_keep_definition_scope_through_packages() {
    let tmp = project();
    fs::write(tmp.path().join("example/src/main.tep"),"import package.math.twice as calculate\nmacro add(x: expr) = 123\nfn main():\n    print(calculate!(20))\n").unwrap();
    for args in [
        &["fmt"][..],
        &["fmt", "--check"],
        &["check"],
        &["expand"],
        &["interpret"],
        &["run"],
    ] {
        let output = tep(&tmp, args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        match args[0] {
            "run" | "interpret" => assert_eq!(text.trim(), "42"),
            "expand" => assert!(
                !text.contains("calculate!(") && text.contains("+ 1"),
                "{text}"
            ),
            _ => {}
        }
    }
}

#[test]
fn semantic_errors_link_caller_and_imported_macro_definitions() {
    let tmp = project();
    fs::write(
        tmp.path().join("example/src/main.tep"),
        "import package.math.twice\nfn main():\n    print(twice!(true))\n",
    )
    .unwrap();
    let output = tep(&tmp, &["check", "--message-format", "json"]);
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let d: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(d["code"], "E0301", "{text}");
    assert!(d["primary"]["file"].as_str().unwrap().ends_with("main.tep"));
    for file in ["math.tep", "lib.tep"] {
        assert!(
            d["labels"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["span"]["file"].as_str().unwrap().ends_with(file)),
            "{text}"
        );
    }
}

#[test]
fn reject_private_templates_and_cycles() {
    let tmp = project();
    let src = tmp.path().join("example/src");
    fs::write(
        src.join("main.tep"),
        "import util.add\nfn main():\n    print(add!(42))\n",
    )
    .unwrap();
    let private = tep(&tmp, &["check"]);
    assert!(!private.status.success());
    assert!(
        String::from_utf8_lossy(&private.stderr).contains("E0210"),
        "{private:?}"
    );
    fs::write(src.join("main.tep"),"import package.math.twice\npub macro call(x: expr) = twice!(x)\nfn main():\n    print(call!(1))\n").unwrap();
    fs::write(
        src.join("math.tep"),
        "import package.main.call\npub macro twice(x: expr) = call!(x)\n",
    )
    .unwrap();
    let cycle = tep(&tmp, &["check"]);
    assert!(!cycle.status.success());
    assert!(
        String::from_utf8_lossy(&cycle.stderr).contains("cyclic"),
        "{cycle:?}"
    );
}

#[test]
fn handbook_project_expands_and_runs() {
    let tmp = project();
    let mut examples = include_str!("../../../docs/reference/macros.md")
        .split("```tep,project\n")
        .skip(1);
    for file in ["math.tep", "main.tep"] {
        let source = examples.next().unwrap().split("```").next().unwrap();
        fs::write(tmp.path().join("example/src").join(file), source).unwrap();
    }
    for args in [
        &["fmt"][..],
        &["fmt", "--check"],
        &["check"],
        &["expand"],
        &["run"],
    ] {
        let output = tep(&tmp, args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        if args[0] == "run" {
            assert_eq!(output.stdout, b"42\n");
        }
    }
}
