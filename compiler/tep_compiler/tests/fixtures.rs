//! Small permanent case IDs from docs/project/validation.md.
use std::{fs, path::Path};
use tep_compiler::{Config, check};
use tep_frontend::{Sources, parser::frontend};

fn fixtures(dir: &str, pass: bool) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests")
        .join(dir);
    let mut count = 0;
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|s| s == "tep") {
            continue;
        }
        let mut db = Sources::default();
        let id = db.add(
            path.file_name().unwrap(),
            fs::read_to_string(&path).unwrap(),
        );
        let (m, mut diagnostics) = frontend(&db[id]);
        if diagnostics.is_empty()
            && let Err(errors) = check(m, Config::default())
        {
            diagnostics = errors
        }
        assert_eq!(diagnostics.is_empty(), pass, "{path:?} {diagnostics:?}");
        if !pass {
            let snapshot = fs::read_to_string(path.with_extension("tep.stderr")).unwrap();
            let rendered = diagnostics
                .iter()
                .map(|d| d.render(&db, false))
                .collect::<String>();
            assert_eq!(rendered, snapshot, "{path:?}");
        }
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn compile_fail_snapshots() {
    fixtures("compile_fail", false);
}
#[test]
fn compile_pass() {
    fixtures("compile_pass", true);
}
