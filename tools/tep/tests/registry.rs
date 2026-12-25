//! These end-to-end checks run exclusively against disposable local registries.
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
struct Local {
    temp: tempfile::TempDir,
    token: String,
}
impl Local {
    fn new() -> Self {
        let mut local = Self {
            temp: tempfile::tempdir().unwrap(),
            token: String::new(),
        };
        local.token = local.run("", &["registry", "init"], 0);
        assert_eq!(local.token.len(), 64);
        local
    }
    fn root(&self) -> &Path {
        self.temp.path()
    }
    fn command(&self, dir: &str) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tep"));
        cmd.current_dir(self.root().join(dir))
            .env("TEP_HOME", self.root().join("home"))
            .env("TEP_REGISTRY", self.root().join("registry"))
            .env("TEP_REGISTRY_LAB", self.root().join("lab"))
            .env("TEP_TOKEN", &self.token);
        cmd
    }
    fn run(&self, dir: &str, args: &[&str], code: i32) -> String {
        let output = self.command(dir).args(args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(code),
            "tep {args:?}\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(if code == 0 {
            output.stdout
        } else {
            output.stderr
        })
        .unwrap()
        .trim()
        .into()
    }
    fn package(&self, name: &str, version: &str, extra: &str, lib: &str) {
        let path = self.root().join(name);
        fs::create_dir_all(path.join("src")).unwrap();
        fs::write(path.join("tep.toml"),format!("[package]\nname='{name}'\nversion='{version}'\nedition='1'\nlicense='MIT'\ndescription='{name} demo'\n{extra}")).unwrap();
        fs::write(path.join("src/lib.tep"), lib).unwrap();
        fs::write(
            path.join("README.md"),
            format!("How to use {name} <script>bad()</script>"),
        )
        .unwrap();
    }
    fn lib(&self, name: &str, version: &str, extra: &str) {
        self.package(
            name,
            version,
            extra,
            "pub fn answer() -> i32:\n    return 42\n",
        );
        self.run(name, &["publish"], 0);
    }
    fn write(&self, file: &str, text: &str) {
        fs::write(self.root().join(file), text).unwrap();
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root().join(file)).unwrap()
    }
}

#[test]
fn package_ownership_versions_and_withdrawal() {
    let mut l = Local::new();
    l.run("", &["registry", "init"], 3);
    let admin = l.token.clone();
    let other = l.run("", &["registry", "token", "alice"], 0);
    assert!(!l.read("registry/index.json").contains(&other));
    l.package(
        "count",
        "1.0.0",
        "",
        "pub fn count() -> i32:\n    return 2\n",
    );
    l.write("count/.env", "SECRET=123");
    assert_eq!(
        l.run("count", &["package", "--list"], 0),
        "README.md\nsrc/lib.tep\ntep.toml"
    );
    let index = l.read("registry/index.json");
    l.run("count", &["publish", "--dry-run"], 0);
    assert_eq!(index, l.read("registry/index.json"));
    let archive = l.read("count/build/package/count-1.0.0.tepkg");
    l.token = "wrong".into();
    l.run("count", &["publish"], 3);
    l.token = admin.clone();
    l.run("count", &["publish"], 0);
    assert_eq!(archive, l.read("count/build/package/count-1.0.0.tepkg"));
    l.run("count", &["publish"], 3);
    assert!(l.run("", &["search", "demo"], 0).contains("count 1.0.0"));
    l.run("", &["new", "app"], 0);
    l.run("app", &["add", "count"], 0);
    assert!(l.run("", &["info", "count"], 0).contains("1 downloads"));
    let lock = l.read("app/tep.lock");
    assert!(lock.contains("checksum") && !lock.contains(l.root().to_str().unwrap()));
    l.token = other;
    l.package(
        "count",
        "1.2.0",
        "",
        "pub fn count() -> i32:\n    return 3\n",
    );
    assert!(l.run("count", &["publish"], 3).contains("only admin"));
    l.run("", &["withdraw", "count", "1.0.0"], 3);
    l.token = admin;
    l.run("count", &["publish"], 0);
    l.run("app", &["fetch"], 0);
    assert_eq!(l.read("app/tep.lock"), lock);
    l.run("app", &["update"], 0);
    assert!(l.read("app/tep.lock").contains("1.2.0"));
    l.run("", &["withdraw", "count", "1.2.0"], 0);
    l.run("app", &["fetch", "--locked"], 0);
    l.run("app", &["update"], 0);
    assert_eq!(l.read("app/tep.lock"), lock);
}

#[test]
fn backtrack_conflicts_and_vendor_integrity() {
    let l = Local::new();
    l.lib("base", "1.0.0", "");
    l.lib("base", "1.5.0", "");
    l.lib("bridge", "1.0.0", "[dependencies]\nbase='>=1, <1.2'");
    l.lib("high", "1.0.0", "[dependencies]\nbase='^1.5'");
    l.run("", &["new", "app"], 0);
    l.run("app", &["add", "base", "--requirement", "1"], 0);
    assert!(l.run("app", &["tree"], 0).contains("base 1.5.0"));
    l.run("app", &["add", "bridge"], 0);
    assert!(l.run("app", &["tree"], 0).contains("base 1.0.0"));
    let lock = l.read("app/tep.lock");
    let conflict = l.run("app", &["add", "high"], 3);
    assert!(
        conflict.contains("version conflict")
            && conflict.contains("high")
            && conflict.contains("base"),
        "{conflict}"
    );
    assert_eq!(l.read("app/tep.lock"), lock);
    assert!(!l.read("app/tep.toml").contains("high"));
    l.write(
        "app/src/main.tep",
        "import base\nfn main():\n    print(base.answer())\n",
    );
    l.run("app", &["vendor"], 0);
    for p in ["registry", "home/cache"] {
        fs::remove_dir_all(l.root().join(p)).unwrap();
    }
    assert_eq!(l.run("app", &["run", "--frozen"], 0), "42");
    fn first(p: PathBuf) -> PathBuf {
        fs::read_dir(p).unwrap().next().unwrap().unwrap().path()
    }
    let vendored = first(first(l.root().join("app/vendor")));
    fs::write(vendored.join("src/lib.tep"), "bad").unwrap();
    assert!(
        l.run("app", &["fetch", "--frozen"], 3)
            .contains("integrity")
    );
    fs::remove_dir_all(vendored).unwrap();
    assert!(
        l.run("app", &["fetch", "--offline"], 3)
            .contains("missing cached")
    );
}

#[test]
fn feature_scope_optional_dev_and_named_registry() {
    let mut l = Local::new();
    l.token = l.run("", &["registry", "init", "--registry", "lab"], 0);
    l.package(
        "factor",
        "1.0.0",
        "[features]\nwide=[]",
        r#"@cfg("feature=wide")
pub fn n() -> i32:
    return 20
@cfg_not("feature=wide")
pub fn n() -> i32:
    return 10
"#,
    );
    l.run("factor", &["publish", "--registry", "lab"], 0);
    l.run("", &["new", "app"], 0);
    l.run(
        "app",
        &["add", "factor", "--registry", "lab", "--optional"],
        0,
    );
    assert!(!l.run("app", &["tree"], 0).contains("factor"));
    let manifest = l.read("app/tep.toml");
    l.write(
        "app/tep.toml",
        &format!("{manifest}\n[features]\ndefault=['fast']\nfast=['dep:factor','factor/wide']\n"),
    );
    l.write(
        "app/src/main.tep",
        r#"@cfg("feature=fast")
import factor
@cfg("feature=fast")
fn main():
    print(factor.n())
@cfg_not("feature=fast")
fn main():
    print(5)
"#,
    );
    assert_eq!(l.run("app", &["run"], 0), "20");
    assert!(
        l.run("app", &["tree", "--frozen"], 0)
            .contains("factor 1.0.0 [wide]")
    );
    assert_eq!(l.run("app", &["run", "--no-default-features"], 0), "5");
    l.run("app", &["fetch", "--features", "mistake"], 3);
    l.run("app", &["remove", "factor"], 3);
    l.run("", &["new", "fixture", "--lib"], 0);
    l.run(
        "app",
        &["add", "fixture", "--path", "../fixture", "--dev"],
        0,
    );
    l.write("app/src/main.tep","import fixture\nfn main():\n    print(fixture.square(3))\n\ntest \"fixture\":\n    assert(fixture.square(2) == 4)\n");
    l.run("app", &["check", "--frozen"], 1);
    assert_eq!(l.run("app", &["test", "--frozen"], 0), "1 passed, 0 failed");
    l.run("app", &["remove", "fixture", "--dev"], 0);
}
#[test]
fn git_branch_lock_and_offline() {
    let l = Local::new();
    l.package("helper", "1.0.0", "", "pub fn n() -> i32:\n    return 1\n");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=Local",
                "-c",
                "user.email=local@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(l.root().join("helper"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    git(&["init", "-b", "test"]);
    git(&["add", "."]);
    git(&["commit", "-m", "first"]);
    l.run("", &["new", "app"], 0);
    l.run(
        "app",
        &["add", "helper", "--git", "../helper", "--rev", "test"],
        0,
    );
    let lock = l.read("app/tep.lock");
    assert!(lock.contains("commit =") && !lock.contains(l.root().to_str().unwrap()));
    l.write("helper/src/lib.tep", "pub fn n() -> i32:\n    return 2\n");
    git(&["commit", "-am", "second"]);
    l.run("app", &["fetch"], 0);
    assert_eq!(lock, l.read("app/tep.lock"));
    l.run("app", &["update"], 0);
    assert_ne!(lock, l.read("app/tep.lock"));
    fs::remove_dir_all(l.root().join("helper")).unwrap();
    l.write(
        "app/src/main.tep",
        "import helper\nfn main():\n    print(helper.n())\n",
    );
    assert_eq!(l.run("app", &["run", "--frozen"], 0), "2");
}

#[test]
fn registry_view_is_local_and_escapes_readmes() {
    let l = Local::new();
    l.lib("demo", "1.0.0", "");
    let mut child = l
        .command("")
        .args(["registry", "serve", "--port", "0"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut url = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut url)
        .unwrap();
    let mut client = TcpStream::connect(
        url.trim()
            .trim_start_matches("http://")
            .trim_end_matches('/'),
    )
    .unwrap();
    client.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
    let mut response = String::new();
    let result = client.read_to_string(&mut response);
    child.kill().unwrap();
    child.wait().unwrap();
    result.unwrap();
    assert!(url.starts_with("http://127.0.0.1:"));
    assert!(response.contains("How to use demo &lt;script&gt;bad()"));
    assert!(!response.contains("<script>bad()"));
}

#[test]
fn incompatible_versions_keep_distinct_library_identities() {
    let l = Local::new();
    for n in [1, 2] {
        l.package(
            "maths",
            &format!("{n}.0.0"),
            "",
            &format!("pub fn answer() -> i32:\n    return {n}\n"),
        );
        l.run("maths", &["publish"], 0);
    }
    l.run("", &["new", "app"], 0);
    l.run(
        "app",
        &["add", "maths", "--rename", "previous", "--requirement", "1"],
        0,
    );
    l.run("app", &["add", "maths", "--requirement", "2"], 0);
    l.write("app/src/main.tep","import previous\nimport maths\nfn main():\n    print(previous.answer() * 10 + maths.answer())\n");
    assert_eq!(l.run("app", &["run", "--frozen"], 0), "12");
}

#[test]
fn archive_roundtrip_integrity_and_safe_extraction() {
    let l = Local::new();
    l.package(
        "model",
        "1.0.0",
        "",
        "pub fn version() -> i32:\n    return 1\n",
    );
    l.write("model/src/version.snap", "model output");
    let result = l.run("model", &["package"], 0);
    let digest = result.split_whitespace().next().unwrap();
    let archive = "model/build/package/model-1.0.0.tepkg";
    l.run("", &["unpack", archive, "copy", "--checksum", digest], 0);
    assert_eq!(l.read("copy/src/version.snap"), "model output");
    l.run("", &["unpack", archive, "copy"], 3);
    l.run(
        "",
        &["unpack", archive, "bad", "--checksum", &"0".repeat(64)],
        3,
    );
    assert!(!l.root().join("bad").exists());
    l.write(
        "bad.tepkg",
        r#"{"src/../../outside.tep":"evil","tep.toml":""}"#,
    );
    l.run("", &["unpack", "bad.tepkg", "bad"], 3);
    assert!(!l.root().join("outside.tep").exists() && !l.root().join("bad").exists());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("../tep.toml", l.root().join("model/src/leak.tep")).unwrap();
        assert!(l.run("model", &["package"], 3).contains("symlink"));
    }
}
