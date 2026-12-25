use std::{fs, path::Path, process::Command};

fn tep() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tep"))
}

#[test]
fn conditional_imports_and_cache_follow_flags() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("flags.tep");
    fs::write(
        &src,
        r#"
@cfg("target_os=none")
import unused.embedded
@cfg("wide")
const SIZE: usize = 8
@cfg_not("wide")
const SIZE: usize = 4
const_assert(cfg("target_os=linux"))
fn main():
    print(SIZE)
"#,
    )
    .unwrap();
    for (args, output) in [
        (&[][..], "4\n"),
        (&["--cfg", "wide"][..], "8\n"),
        (&[], "4\n"),
    ] {
        let build = tep().arg("build").arg(&src).args(args).output().unwrap();
        assert!(build.status.success(), "{build:?}");
        let run = Command::new(d.path().join("flags")).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, output.as_bytes());
    }
    let spoof = tep()
        .arg("check")
        .arg(src)
        .args(["--cfg", "target_os=none"])
        .output()
        .unwrap();
    assert!(!spoof.status.success());
    assert!(String::from_utf8_lossy(&spoof.stderr).contains("reserved"));
}

#[test]
fn bmp_parser_checks_extents_and_counts_pixels_without_padding() {
    let d = tempfile::tempdir().unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/systems/binary.tep");
    let input = d.path().join("image.bmp");
    let mut bmp = [0u8; 62];
    bmp[..2].copy_from_slice(b"BM");
    for (offset, value) in [
        (2, 62u32),
        (10, 54),
        (14, 40),
        (18, 1),
        (22, 2),
        (26, 0x00180001),
        (34, 8),
    ] {
        bmp[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    // One white pixel, one colored pixel, and a padding byte per row.
    bmp[54..].copy_from_slice(&[255, 255, 255, 0, 255, 0, 255, 0]);
    for release in [false, true] {
        let mut build = tep();
        build.arg("build").arg(&src).arg("--out-dir").arg(d.path());
        if release {
            build.arg("--release");
        }
        let result = build.output().unwrap();
        assert!(result.status.success(), "{result:?}");
        let run = |data: &[u8]| {
            fs::write(&input, data).unwrap();
            Command::new(d.path().join("binary"))
                .arg(&input)
                .output()
                .unwrap()
        };
        let valid = run(&bmp);
        assert!(valid.status.success(), "{valid:?}");
        assert_eq!(valid.stdout, b"1x2 nonwhite=1\n");
        for size in [0, 1, 53, 54, 61] {
            let truncated = run(&bmp[..size]);
            assert_eq!(truncated.status.code(), Some(1), "{truncated:?}");
        }
        for (at, bad) in [
            (0, 0),
            (10, 53),
            (14, 12),
            (18, 0),
            (22, 255),
            (25, 255),
            (28, 32),
            (30, 1),
            (34, 4),
        ] {
            let mut malformed = bmp;
            malformed[at] = bad;
            let invalid = run(&malformed);
            assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
            assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid or unsupported"));
        }
    }
}
