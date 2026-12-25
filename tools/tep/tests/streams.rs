use std::process::Command;

fn compare(name: &str, expected: &str) {
    for args in [&["interpret"][..], &["run"], &["run", "--release"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_tep"))
            .args(args)
            .arg(format!(
                "{}/../../tests/runtime/{name}.tep",
                env!("CARGO_MANIFEST_DIR")
            ))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    }
}
#[test]
fn streaming_events_sink_errors_and_derived_arrays() {
    compare(
        "stream_codec",
        r#"{"name":"Θ\n\"","data":[-1,2,3]}
[{"n":12},{"n":14}]
"#,
    );
}
#[test]
fn caller_selected_queue_and_pool_storage() {
    compare("allocator_queue", "0\n");
}
