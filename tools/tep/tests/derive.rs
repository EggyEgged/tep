use std::{fs, path::Path, process::Command};

fn run(source: &str, cmd: &str, args: &[&str]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("derive.tep");
    fs::write(&path, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg(cmd)
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{cmd}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn json_roundtrip_matches_native_and_interpreter() {
    let source = include_str!("../../../examples/metaprogramming/json.tep");
    let expected = r#"[{"Joined":[{"displayName":"Ana \"A\"","age":31,"contact":null}]},{"Left":["Ana \"A\""]},{"Closed":[]}]
"#;
    for (cmd, args) in [
        ("interpret", &[][..]),
        ("run", &[][..]),
        ("run", &["--release"][..]),
    ] {
        assert_eq!(run(source, cmd, args), expected);
    }
}

#[test]
fn configuration_file_defaults_and_errors() {
    let source = include_str!("../../../examples/metaprogramming/config.tep");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/metaprogramming/config.json");
    assert_eq!(
        run(source, "run", &["--", path.to_str().unwrap()]),
        "{\"server\":\"localhost\",\"port\":8080,\"log\":\"access.log\"}\n"
    );
}

#[test]
fn decoding_checks_input_shape_ranges_and_nested_paths() {
    let source = r#"
import std.json as codec

@derive(Serialize, Deserialize)
struct Limits:
    @rename("rate\\\"limit")
    rate: u8 = 20
    note: Option[String]
    @ignore
    cache: usize

@derive(Serialize, Deserialize)
enum Command:
    Set(Vec[Limits])
    Clear

fn parse(input: &str) -> Result[Command, codec.Error]:
    return codec.decode(input)

fn main():
    let settings: Limits = codec.decode("{\"cache\":42}").expect("defaults")
    assert(settings.cache == 0 and settings.rate == 20 and settings.note.is_none())
    print(codec.encode(&settings).expect("encode"))
    assert(parse("null").is_err())
    assert(parse("{}").is_err())
    assert(parse("{\"Set\":[]}").is_err())
    assert(parse("{\"Clear\":null}").is_err())
    assert(parse("{\"Clear\":[],\"Clear\":[]}").is_err())
    assert(parse("{\"Wrong\":[]}").is_err())
    let result: Result[u8, codec.Error] = codec.decode("256")
    assert(result.is_err())
    let max: u64 = codec.decode("18446744073709551615").expect("u64")
    assert(max == u64.MAX)
    print(codec.encode(&max).expect("encode u64"))
    let bad = parse("{\"Set\":[[{\"note\":false}]]}")
    match bad:
        case Ok(_):
            panic("accepted wrong member type")
        case Err(error):
            print(error)
    let nested: Option[Option[u32]] = Some(None)
    assert(codec.encode(&nested).is_err())
"#;
    let expected = r#"{"rate\\\"limit":20,"note":null}
18446744073709551615
1:1: Set[0]: [0]: note: expected a string
"#;
    for cmd in ["interpret", "run"] {
        assert_eq!(run(source, cmd, &[]), expected);
    }
}

#[test]
fn duplicate_wire_keys_are_a_source_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("duplicate.tep");
    fs::write(
        &path,
        r#"
import std.json
@derive(Serialize)
struct Duplicate:
    @rename("second")
    first: i32
    second: i32

fn main():
    pass
"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg("check")
        .arg(path)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("duplicate serialized member name"));
}

#[test]
fn generated_headers_and_implicit_imports_are_visible_to_tools() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("public.tep");
    fs::write(
        &path,
        r#"
import std.json as codec
import alloc.collections.HashMap
import alloc.collections.HashSet

## The public schema.
@derive(Clone, Serialize, Deserialize)
pub struct Retry:
    @rename("count")
    pub attempts: u16 = 3

fn main():
    let map = {i: i + 1 for i in 0..4}
    let keys = {1, 2, 3}
    print(map.len())
    print(keys.len())
"#,
    )
    .unwrap();
    let output = dir.path().join("doc");
    let status = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg("doc")
        .arg(&path)
        .arg("--out-dir")
        .arg(&output)
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
    let html = fs::read_to_string(output.join("index.html")).unwrap();
    assert!(html.contains("impl codec.Serialize for Retry"));
    assert!(html.contains("fn clone(&amp;self) -&gt; Self"));
    assert!(html.contains("@rename(&quot;count&quot;) attempts: u16 = 3"));
    let lint = Command::new(env!("CARGO_BIN_EXE_tep"))
        .arg("lint")
        .arg(&path)
        .output()
        .unwrap();
    assert!(lint.status.success() && lint.stderr.is_empty(), "{lint:?}");
}
