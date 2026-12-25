//! One WASI instance per request. No native code generation or host modules.
use serde_json::{Value, json};
use std::io::{self, Read};
use tep_frontend::{Diagnostic, Sources};
fn evaluate(input: &str) -> Value {
    let (mode, code) = input.split_once('\n').unwrap_or(("run", input));
    let mut sources = Sources::default();
    let id = sources.add("main.tep", code);
    let source = &sources[id];
    let errors = |ds: Vec<Diagnostic>| json!({"diagnostics":ds.iter().map(|d|d.render(&sources,false)).collect::<String>()});
    if mode == "format" {
        return match tep_frontend::format::format_with_width(source, 96) {
            Ok(text) => json!({"formatted":text}),
            Err(ds) => errors(ds),
        };
    }
    let (module, ds) = tep_frontend::parser::frontend(source);
    if !ds.is_empty() {
        return errors(ds);
    }
    match tep_compiler::check(module, Default::default()) {
        Ok(program) => match tep_compiler::interpreter::interpret(&program, 1_000_000) {
            Ok(out) => {
                json!({"stdout":out.stdout,"stderr":out.stderr,"status":out.status,"diagnostics":errors(program.warnings)["diagnostics"]})
            }
            Err(d) => errors(vec![d]),
        },
        Err(ds) => errors(ds),
    }
}
fn main() {
    let mut buf = String::new();
    io::stdin().take(65536).read_to_string(&mut buf).unwrap();
    println!("{}", evaluate(&buf))
}
#[test]
fn sandbox_programs() {
    assert_eq!(
        evaluate("run\nfn main():\n    print(6 * 7)")["stdout"],
        "42\n"
    );
    assert!(evaluate("run\nfn main():\n    print(missing)")["diagnostics"].is_string());
    assert!(
        evaluate("format\nfn main():\n    let a=5")["formatted"]
            .as_str()
            .unwrap()
            .contains("a = 5")
    );
}
