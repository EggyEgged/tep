//! Bootstrap the embedded prelude with the very same resolver, inference,
//! ownership and cleanup passes that check user code. The host build of this
//! module has no embedded data. Only the final library gets tep_embedded.
#[path = "src/lib.rs"]
mod compiler;
use bincode::Options;
pub use compiler::*;
use std::{collections::BTreeSet, path::PathBuf};
use tep_frontend::{Kind, Source, ast::Module};

fn main() {
    println!("cargo:rustc-cfg=tep_embedded");
    println!("cargo:rerun-if-changed=src");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let config = Config {
        executable: false,
        ..Config::default()
    };
    let mut program = check(Module::default(), config).expect("invalid embedded prelude");
    // If a future prelude generates standalone instances or warnings,
    // they must become part of the snapshot before enabling lazy loading.
    assert!(program.functions.is_empty() && program.warnings.is_empty());
    let mut syntax = Vec::new();
    let mut ranges = Vec::new();
    for (name, item) in &mut program.world.items {
        if let tep_frontend::ast::ItemKind::Function(f) = &mut item.kind
            && let Some(statements) = f.body.take()
        {
            let start = syntax.len();
            bincode::DefaultOptions::new()
                .serialize_into(&mut syntax, &*statements)
                .unwrap();
            ranges.push((name.clone(), start..syntax.len()));
        }
    }
    std::fs::write(out.join("bodies.bin"), syntax).unwrap();
    let data = bincode::DefaultOptions::new()
        .serialize(&(program.world, ranges))
        .unwrap();
    std::fs::write(out.join("prelude.bin"), data).unwrap();

    // A declaration or import could change a lookup in a checked body.
    // Include local names too, deliberately allowing false invalidations.
    let mut names = BTreeSet::new();
    for path in [
        "core/prelude",
        "core/scalar",
        "core/outcomes",
        "core/text",
        "core/strings",
        "alloc/vec",
    ] {
        let file = format!("../../library/{path}.tep");
        println!("cargo:rerun-if-changed={file}");
        let text = std::fs::read_to_string(&file).unwrap();
        let src = Source::new(0, file, text);
        let (tokens, errors) = tep_frontend::lex(&src);
        assert!(errors.is_empty());
        for (i, token) in tokens.iter().enumerate() {
            if token.kind == Kind::Name {
                // Associated type labels in constraints and definitions are
                // in a separate namespace from top-level values and types.
                if i > 0
                    && (tokens[i - 1].raw == "type"
                        || (i >= 2 && tokens[i - 2].raw == "Self" && tokens[i - 1].raw == ".")
                        || (tokens[i - 1].raw == "[" && tokens[i + 1].raw == "="))
                {
                    continue;
                }
                names.insert(token.raw.clone());
            }
        }
    }
    std::fs::write(
        out.join("names.rs"),
        format!("&{:?}", names.into_iter().collect::<Vec<_>>()),
    )
    .unwrap();
}
