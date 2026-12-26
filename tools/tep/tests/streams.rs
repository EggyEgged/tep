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

#[test]
fn text_codec_boundaries_and_owned_results() {
    compare("text_codecs", "");
}

#[test]
fn json_array_limits_preserve_serializer_error_order() {
    // The 4 MiB cases exceed the interpreter's normal work budget.
    let out = Command::new(env!("CARGO_BIN_EXE_tep"))
        .args(["run", "--release"])
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/runtime/json_array_limits.tep"
        ))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        out.stdout,
        b"JSON nesting or node limit exceeded\nelement failed\n4194304\nencoded value exceeds 4 MiB\nelement failed\n",
    );
}

#[test]
fn borrowed_words_incremental_csv_and_direct_json() {
    compare("borrowed_codecs", "");
}

#[test]
fn custom_json_callbacks_preserve_order_and_stop_on_error() {
    compare(
        "custom_json",
        "emit 0\nemit 1\nemit 1\nemit 2\naccept 1\naccept 2\naccept 4\naccept 5\n",
    );
}

#[cfg(target_os = "linux")]
#[test]
fn buffered_spans_preserve_delimiters_bad_utf8_and_consumed_bytes() {
    let work = tempfile::tempdir().unwrap();
    let data = b"a\r\nB\rC\nD\r\n\xff\ntail\r";
    std::fs::write(work.path().join("records"), data).unwrap();
    let mut expected = String::new();
    for cap in [1, 2, 3, 7, 16, 127, 8192] {
        for limit in [0, 1, 2, 5, 15, 31, usize::MAX] {
            let mut pos = 0;
            while pos < data.len() {
                let mut line = Vec::new();
                let mut overflow = false;
                while let Some(&byte) = data.get(pos) {
                    pos += 1;
                    if byte == b'\n' {
                        if line.last() == Some(&b'\r') {
                            line.pop();
                        }
                        break;
                    }
                    if line.len() == limit {
                        overflow = true;
                        if byte == b'\r' && pos < data.len() {
                            overflow = data[pos] != b'\n';
                            pos += 1;
                        }
                        break;
                    }
                    line.push(byte);
                }
                if overflow {
                    expected.push_str("error 90\n");
                } else if let Ok(text) = std::str::from_utf8(&line) {
                    expected.push_str(&format!("line {} {text}\n", line.len()));
                } else {
                    expected.push_str("error 84\n");
                }
                if cap % 2 == 0 {
                    expected.push_str(&format!("{pos}\n"));
                }
            }
        }
    }
    for profile in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tep"));
        cmd.current_dir(work.path()).arg("run");
        if profile {
            cmd.arg("--release");
        }
        let out = cmd
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/runtime/buffered_spans.tep"
            ))
            .args(["--", "records"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stdout, expected.as_bytes());
    }
}
