//! Local API reference. Extract signatures from checked source with the lexer,
//! so multiline headers survive and private bodies never enter the output.
use super::*;
use std::fmt::Write;
use tep_frontend::{
    Kind, Source, Token,
    ast::{Item, ItemKind, TypeKind, dotted},
};

pub fn signature<'a>(src: &'a Source, tokens: &[Token], item: &Item) -> &'a str {
    let start = item.span.start;
    let first = tokens.partition_point(|t| t.span.start < item.name.span.start);
    let end = tokens[first..]
        .iter()
        .find(|t| matches!(t.kind, Kind::Nl | Kind::Eof | Kind::Comment))
        .map_or(item.span.end, |t| t.span.start);
    src.text[start..end.max(start)]
        .trim_end()
        .trim_end_matches(':')
}
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn render(src: &Source, title: &str) -> Result<String> {
    let (tokens, _) = lex(src);
    let (module, _) = parse(src, &tokens);
    let mut index = String::new();
    let mut entries = String::new();
    let mut count = 0;
    for item in module.items.iter().filter(|i| i.public) {
        let name = escape(&item.name.kind);
        let sig = escape(signature(src, &tokens, item));
        let doc = escape(&item.doc);
        let line = src.line(item.name.span.start) + 1;
        writeln!(index, "<a href=\"#api{count}\">{name}</a>")?;
        writeln!(
            entries,
            "<article id=\"api{count}\"><small>Line {line}</small><h2>{name}</h2><pre>{sig}</pre><p>{doc}</p>"
        )?;
        let mut detail = |label: &str, text: &str| {
            writeln!(
                entries,
                "<div><code>{}</code><p>{}</p></div>",
                escape(label),
                escape(text)
            )
        };
        match &item.kind {
            ItemKind::Struct(fields) => {
                for f in fields.iter().filter(|f| f.public) {
                    detail(&src.text[f.name.span.start..f.ty.span.end], &f.doc)?;
                }
            }
            ItemKind::Enum(variants) => {
                for v in variants {
                    let end = v.fields.last().map_or(v.name.span.end, |t| t.span.end);
                    let mut label = src.text[v.name.span.start..end].to_string();
                    if !v.fields.is_empty() {
                        label.push(')')
                    }
                    detail(&label, &v.doc)?;
                }
            }
            ItemKind::Trait(methods) => {
                for m in methods {
                    detail(signature(src, &tokens, m), &m.doc)?;
                }
            }
            _ => {}
        }
        for block in &module.items {
            if let ItemKind::Impl {
                interface: None,
                target,
                members,
            } = &block.kind
                && let TypeKind::Path(path, _) = &target.kind
                && dotted(path) == item.name.kind
            {
                for method in members.iter().filter(|m| m.public) {
                    detail(signature(src, &tokens, method), &method.doc)?;
                }
            }
        }
        entries.push_str("</article>\n");
        count += 1;
    }
    if count == 0 {
        entries.push_str("<p>This module has no public declarations.</p>");
    }
    Ok(include_str!("reference.html")
        .replacen("{{title}}", &escape(title), 2)
        .replacen("{{index}}", &index, 1)
        .replacen("{{entries}}", &entries, 1))
}

pub fn generate(opts: &Common, dir: Option<PathBuf>) -> Result<i32> {
    let graph = if opts.file.is_none() {
        Some(opts.project.graph()?)
    } else {
        None
    };
    let (root, file, title) = if let Some(g) = &graph {
        let file = g.targets()?.into_iter().next().context("missing source")?;
        (
            g.root.clone(),
            file,
            format!("{} {}", g.node().name, g.node().version),
        )
    } else {
        let file = opts.file.clone().unwrap();
        let title = file
            .file_stem()
            .context("expected a source name")?
            .to_string_lossy()
            .into_owned();
        (
            file.parent().unwrap_or(Path::new(".")).to_path_buf(),
            file,
            title,
        )
    };
    let Some(mut unit) = modules::load(&file, graph.as_ref(), false, opts)? else {
        return Ok(1);
    };
    unit.config.executable = false;
    if let Err(errors) = check(unit.module, unit.config) {
        for err in errors {
            opts.diagnostic(&unit.db, &err);
        }
        return Ok(1);
    }
    let html = render(&unit.db[0], &title)?;
    let key = blake3::hash(html.as_bytes()).to_hex();
    let path = dir
        .unwrap_or_else(|| {
            opts.project
                .workspace_output
                .as_ref()
                .map(|p| p.join("doc"))
                .unwrap_or_else(|| root.join("build/doc"))
        })
        .join("index.html");
    artifact::build(&path, &key, |file| Ok(fs::write(file, html)?))?;
    if opts.message_format == "json" {
        println!("{}", serde_json::json!({"artifact":path}));
    } else {
        println!("{}", path.display());
    }
    Ok(0)
}

pub fn missing(src: &Source) -> Vec<Diagnostic> {
    let (tokens, _) = lex(src);
    let (module, _) = parse(src, &tokens);
    let mut warnings = vec![];
    let mut inspect = |item: &Item| {
        if item.public && item.doc.trim().is_empty() && !matches!(item.kind, ItemKind::Import(_)) {
            warnings.push(
                Diagnostic::new(
                    "W0902",
                    item.name.span,
                    format!(
                        "missing documentation for public declaration '{}'",
                        item.name.kind
                    ),
                )
                .help("add a ## comment above the declaration"),
            );
        }
    };
    for item in &module.items {
        if let ItemKind::Impl { members, .. } = &item.kind {
            for member in members {
                inspect(member);
            }
        } else {
            inspect(item);
        }
    }
    warnings
}
