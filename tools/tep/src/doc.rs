//! Local API reference, doc-test extraction, and static lints. Extract signatures
//! from checked source with the lexer so multiline headers survive and non-public
//! bodies never enter generated reference pages.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use tep_compiler::{
    Config, Program,
    mir::{Op, Rvalue, Term},
};
use tep_frontend::{
    Kind, Source, Token,
    ast::{Item, ItemKind, TypeKind, dotted},
    lexer::{FormatPart, format_parts},
};

pub struct DocExample {
    pub name: String,
    pub line: usize,
    pub code: String,
    pub ignore: bool,
    pub no_run: bool,
}

pub fn signature<'a>(src: &'a Source, tokens: &[Token], item: &'a Item) -> &'a str {
    if let Some(header) = item.attr("__derived") {
        return header;
    }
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

// Treat user HTML as text. Links use CommonMark’s safe URL handling.
// Suppress external image loads on locally opened documentation pages.
fn markdown(text: &str) -> String {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd, html};
    let events = Parser::new(text).filter_map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Some(Event::Text(raw)),
        Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => None,
        other => Some(other),
    });
    let mut result = String::new();
    html::push_html(&mut result, events);
    result
}
fn module_label(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let rel = rel.strip_prefix("src").unwrap_or(rel);
    let mut parts: Vec<_> = rel
        .with_extension("")
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        parts.push("module".into());
    }
    parts.join(".")
}

fn module_slug(label: &str) -> String {
    let mut slug = String::new();
    for ch in label.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
            slug.push(ch);
        } else {
            slug.push('_');
        }
    }
    if slug.is_empty() {
        "module".into()
    } else {
        slug
    }
}

fn render_source_html(src: &Source, title: &str) -> Result<String> {
    let mut body = String::new();
    for (idx, line) in src.text.lines().enumerate() {
        let n = idx + 1;
        writeln!(
            body,
            "<span class=\"line\" id=\"L{n}\"><a class=\"ln\" href=\"#L{n}\">{n}</a>{}</span>",
            escape(line)
        )?;
    }
    let back = "<a href=\"../index.html\">Back to API index</a>";
    let entries = format!("<pre class=\"source\">{body}</pre>");
    Ok(include_str!("reference.html")
        .replacen("{{title}}", &escape(title), 2)
        .replacen("{{index}}", back, 1)
        .replacen("{{entries}}", &entries, 1))
}

fn render_module_sections(
    config: &Config,
    src: &Source,
    src_href: &str,
    mod_prefix: Option<&str>,
    start_id: usize,
) -> Result<(String, String, usize)> {
    let (tokens, _) = lex(src);
    let (mut module, _) = parse(src, &tokens);
    module.items.retain(|i| config.enabled(i));
    let mut index = String::new();
    let mut entries = String::new();
    let mut count = start_id;
    let public_names: BTreeSet<&str> = module
        .items
        .iter()
        .filter(|i| i.public && !matches!(i.kind, ItemKind::Import(_) | ItemKind::Impl { .. }))
        .map(|i| i.name.kind.as_str())
        .collect();
    for item in module.items.iter().filter(|i| i.public) {
        if matches!(item.kind, ItemKind::Import(_)) {
            continue;
        }
        let name = escape(&item.name.kind);
        let display_name = match mod_prefix {
            Some(prefix) => format!("{}.{name}", escape(prefix)),
            None => name.clone(),
        };
        let sig = escape(signature(src, &tokens, item));
        let doc = markdown(&item.doc);
        let line = src.line(item.name.span.start) + 1;
        writeln!(index, "<a href=\"#api{count}\">{display_name}</a>")?;
        writeln!(
            entries,
            "<article id=\"api{count}\"><a class=\"src\" href=\"{src_href}#L{line}\">[src]</a><small>Line {line}</small><h2>{display_name}</h2><pre>{sig}</pre>{doc}"
        )?;
        let detail = |entries: &mut String, label: &str, text: &str| {
            writeln!(
                entries,
                "<div><code>{}</code>{}</div>",
                escape(label),
                markdown(text)
            )
        };
        match &item.kind {
            ItemKind::Struct(fields) => {
                for f in fields.iter().filter(|f| f.public) {
                    let end = f.default.as_ref().map_or(f.ty.span.end, |e| e.span.end);
                    let label = src.text.get(f.name.span.start..end).unwrap_or(&f.name.kind);
                    let label = if let Some(key) = &f.rename {
                        format!("@rename({key:?}) {label}")
                    } else if f.ignore {
                        format!("@ignore {label}")
                    } else {
                        label.to_owned()
                    };
                    detail(&mut entries, &label, &f.doc)?;
                }
            }
            ItemKind::Enum(variants) => {
                for v in variants {
                    let end = v.fields.last().map_or(v.name.span.end, |t| t.span.end);
                    let mut label = src.text[v.name.span.start..end].to_string();
                    if !v.fields.is_empty() {
                        label.push(')')
                    }
                    detail(&mut entries, &label, &v.doc)?;
                }
            }
            ItemKind::Trait(methods) => {
                for m in methods {
                    detail(&mut entries, signature(src, &tokens, m), &m.doc)?;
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
                    detail(&mut entries, signature(src, &tokens, method), &method.doc)?;
                }
            }
        }
        for block in &module.items {
            if let ItemKind::Impl {
                interface: Some(iface),
                target,
                members,
            } = &block.kind
                && let TypeKind::Path(path, _) = &target.kind
                && dotted(path) == item.name.kind
                && public_names.contains(item.name.kind.as_str())
            {
                let header = if let Some(header) = block.attr("__derived") {
                    escape(header)
                } else {
                    let iface_text = escape(&src.text[iface.span.start..iface.span.end]);
                    let target_text = escape(&item.name.kind);
                    format!("impl {iface_text} for {target_text}")
                };
                writeln!(entries, "<div class=\"impl-block\"><h3>{header}</h3>")?;
                for method in members {
                    detail(&mut entries, signature(src, &tokens, method), &method.doc)?;
                }
                entries.push_str("</div>");
            }
        }
        entries.push_str("</article>\n");
        count += 1;
    }
    Ok((index, entries, count))
}

fn render_page(title: &str, nav: &str, entries: &str) -> String {
    let entries = if entries.is_empty() {
        "<p>This module has no public declarations.</p>"
    } else {
        entries
    };
    include_str!("reference.html")
        .replacen("{{title}}", &escape(title), 2)
        .replacen("{{index}}", nav, 1)
        .replacen("{{entries}}", entries, 1)
}

pub fn render_workspace_index(
    root: &Path,
    members: &[(String, PathBuf)],
    selected: Option<Target>,
) -> Result<PathBuf> {
    let mut nav = String::from("<div class=\"mod-nav\"><strong>Workspace members</strong>");
    let mut entries = String::new();
    let explicit = selected.filter(|t| t.triple != HOST);
    for (name, member) in members {
        let escaped = escape(name);
        let triple = if let Some(t) = selected {
            t
        } else {
            package::default_target(Some(member))?
        }
        .triple;
        let prefix = if explicit.is_some() { "../.." } else { ".." };
        let component = if triple == HOST {
            String::new()
        } else {
            format!("{triple}/")
        };
        let href = format!("{prefix}/{}/{component}doc/index.html", escape(name));
        writeln!(nav, "<a href=\"{href}\">{escaped}</a>")?;
        writeln!(
            entries,
            "<article id=\"pkg-{escaped}\"><h2><a href=\"{href}\">{escaped}</a></h2></article>\n"
        )?;
    }
    nav.push_str("</div>");
    let html = render_page("Workspace API", &nav, &entries);
    let key = blake3::hash(html.as_bytes()).to_hex();
    let path = root
        .join("build")
        .join(explicit.map_or("", |t| t.triple))
        .join("doc/index.html");
    artifact::build(&path, &key, |file| Ok(fs::write(file, html)?))?;
    Ok(path)
}

pub fn generate(opts: &Common, dir: Option<PathBuf>, preview: &preview::Preview) -> Result<i32> {
    if opts.file.is_some()
        && (opts.project.manifest_path.is_some()
            || opts.project.package.is_some()
            || opts.project.locked
            || opts.project.frozen)
    {
        eprintln!("error: manifest and lockfile options require project mode");
        return Ok(2);
    }
    let graph = if opts.file.is_none() {
        Some(opts.project.graph()?)
    } else {
        None
    };
    let (root, files, title) = if let Some(g) = &graph {
        let mut files = g.targets()?;
        if opts.lib {
            files.retain(|f| f.ends_with("lib.tep"));
        }
        (
            g.root.clone(),
            files,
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
            vec![file],
            title,
        )
    };
    if files.is_empty() {
        eprintln!("error: no matching target");
        return Ok(2);
    }
    let title = if opts.spec().triple == HOST {
        title
    } else {
        format!("{title} · {}", opts.spec().triple)
    };
    let out_dir = dir.unwrap_or_else(|| {
        if opts.spec().triple != HOST {
            return opts
                .project
                .workspace_output
                .clone()
                .unwrap_or_else(|| root.join("build"))
                .join(opts.spec().triple)
                .join("doc");
        }
        opts.project
            .workspace_output
            .as_ref()
            .map(|p| p.join("doc"))
            .unwrap_or_else(|| root.join("build/doc"))
    });
    let out_dir = if preview.versioned {
        out_dir.join(
            &graph
                .as_ref()
                .context("versioned docs require a package")?
                .node()
                .version,
        )
    } else {
        out_dir
    };
    let mut dependencies = BTreeMap::<String, (String, String, usize)>::new();
    let mut dep_sources = Vec::new();
    let mut local_sources: Vec<(String, String, String, String)> = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in files {
        let Some(mut unit) = modules::load(&entry, graph.as_ref(), false, opts)? else {
            return Ok(1);
        };
        unit.config.executable = false;
        if let Err(errors) = check(unit.module, unit.config.clone()) {
            for err in errors {
                opts.diagnostic(&unit.db, &err);
            }
            return Ok(1);
        }
        for (file_id, src) in unit.db.0.iter().enumerate() {
            if unit.config.library_files.contains(&file_id) || !seen.insert(src.path.clone()) {
                continue;
            }
            if unit.config.packages.get(&file_id).copied().unwrap_or(0) != 0 {
                if let Some(g) = &graph
                    && let Some((base, node)) = g
                        .nodes
                        .iter()
                        .find(|(base, _)| src.path.starts_with(base.join("src")))
                {
                    let key = format!("{}-{}", node.name, node.version);
                    let (nav, entries, count) = dependencies.entry(key.clone()).or_default();
                    let label = module_label(base, &src.path);
                    let href = format!("src/{}.html", dep_sources.len());
                    let (links, items, total) =
                        render_module_sections(&unit.config, src, &href, Some(&label), *count)?;
                    nav.push_str(&links);
                    entries.push_str(&items);
                    *count = total;
                    dep_sources.push((
                        out_dir.join("deps").join(href),
                        render_source_html(src, &label)?,
                    ));
                }
                continue;
            }
            let label = module_label(&root, &src.path);
            let slug = module_slug(&label);
            let src_html = render_source_html(src, &label)?;
            local_sources.push((label, slug, src.text.clone(), src_html));
        }
    }
    local_sources.sort_by(|a, b| a.0.cmp(&b.0));

    // Write escaped source HTML pages.
    let mut used_slugs = BTreeMap::<String, usize>::new();
    let mut unique_sources = Vec::with_capacity(local_sources.len());
    for (label, slug, text, src_html) in local_sources {
        let n = used_slugs.entry(slug.clone()).or_insert(0);
        let unique = if *n == 0 { slug } else { format!("{slug}_{n}") };
        *n += 1;
        let src_path = out_dir.join("src").join(format!("{unique}.html"));
        let key = blake3::hash(src_html.as_bytes()).to_hex();
        artifact::build(&src_path, &key, |file| Ok(fs::write(file, &src_html)?))?;
        unique_sources.push((label, unique, text));
    }

    let multi = unique_sources.len() > 1;
    let mut mod_nav = if multi {
        let mut s = String::from("<div class=\"mod-nav\"><strong>Modules</strong>");
        s.push_str("<a href=\"index.html\">All modules</a>");
        for (label, slug, _) in &unique_sources {
            writeln!(s, "<a href=\"{}.html\">{}</a>", escape(slug), escape(label))?;
        }
        s.push_str("</div>");
        s
    } else {
        String::new()
    };

    if !dependencies.is_empty() {
        mod_nav.push_str("<div class=mod-nav><strong>Dependencies</strong>");
        for (key, (nav, entries, _)) in dependencies {
            let html = render_page(
                &key,
                &format!("<a href=\"../index.html\">Back to package</a>{nav}"),
                &entries,
            );
            writeln!(mod_nav, "<a href=\"deps/{key}.html\">{key}</a>")?;
            dep_sources.push((out_dir.join("deps").join(format!("{key}.html")), html));
        }
        mod_nav.push_str("</div>");
        for (path, html) in dep_sources {
            artifact::build(&path, &blake3::hash(html.as_bytes()).to_hex(), |file| {
                Ok(fs::write(file, html)?)
            })?;
        }
    }
    let mut all_index = String::new();
    let mut all_entries = String::new();
    let mut next_id = 0usize;
    for (idx, (label, slug, text)) in unique_sources.iter().enumerate() {
        let src = Source::new(idx, Path::new(label), text.clone());
        let src_href = format!("src/{slug}.html");
        let (mod_index, mod_entries, new_id) = render_module_sections(
            &opts.config()?,
            &src,
            &src_href,
            multi.then_some(label.as_str()),
            next_id,
        )?;
        next_id = new_id;
        all_index.push_str(&mod_index);
        all_entries.push_str(&mod_entries);
        if multi {
            let (page_index, page_entries, _) =
                render_module_sections(&opts.config()?, &src, &src_href, None, 0)?;
            let page_html = render_page(
                &format!("{title} · {label}"),
                &format!("{mod_nav}{page_index}"),
                &page_entries,
            );
            let page_path = out_dir.join(format!("{slug}.html"));
            let key = blake3::hash(page_html.as_bytes()).to_hex();
            artifact::build(&page_path, &key, |file| Ok(fs::write(file, page_html)?))?;
        }
    }

    let html = render_page(&title, &format!("{mod_nav}{all_index}"), &all_entries);
    let key = blake3::hash(html.as_bytes()).to_hex();
    let path = out_dir.join("index.html");
    artifact::build(&path, &key, |file| Ok(fs::write(file, html)?))?;
    if opts.message_format == "json" {
        println!("{}", serde_json::json!({"artifact":path}));
    } else {
        println!("{}", path.display());
    }
    preview.show(&path, None, false)?;
    Ok(0)
}

pub fn missing(src: &Source) -> Vec<Diagnostic> {
    let (tokens, _) = lex(src);
    let (module, _) = parse(src, &tokens);
    let mut warnings = vec![];
    let mut check_doc = |span: tep_frontend::Span, doc: &str, what: &str, name: &str| {
        if doc.trim().is_empty() {
            warnings.push(
                Diagnostic::new(
                    "W0902",
                    span,
                    format!("missing documentation for {what} '{name}'"),
                )
                .help("add a ## comment above the declaration"),
            );
        }
    };
    for item in &module.items {
        match &item.kind {
            ItemKind::Import(_) => {}
            ItemKind::Impl { members, .. } => {
                for member in members {
                    if member.public {
                        check_doc(
                            member.name.span,
                            &member.doc,
                            "public declaration",
                            &member.name.kind,
                        );
                    }
                }
            }
            _ => {
                if !item.public {
                    continue;
                }
                check_doc(
                    item.name.span,
                    &item.doc,
                    "public declaration",
                    &item.name.kind,
                );
                match &item.kind {
                    ItemKind::Struct(fields) => {
                        for f in fields {
                            if f.public {
                                check_doc(f.name.span, &f.doc, "public field", &f.name.kind);
                            }
                        }
                    }
                    ItemKind::Enum(variants) => {
                        for v in variants {
                            check_doc(v.name.span, &v.doc, "public enum variant", &v.name.kind);
                        }
                    }
                    ItemKind::Trait(methods) => {
                        for m in methods {
                            check_doc(m.name.span, &m.doc, "public trait member", &m.name.kind);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    warnings
}

pub fn lint(
    db: &Sources,
    config: &Config,
    program: &Program,
    missing_docs: bool,
    extra_lints: bool,
) -> Vec<Diagnostic> {
    let mut warnings = Vec::new();
    let local_files: BTreeSet<usize> = (0..db.0.len())
        .filter(|id| {
            !config.library_files.contains(id) && config.packages.get(id).copied().unwrap_or(0) == 0
        })
        .collect();
    if missing_docs {
        for &id in &local_files {
            warnings.extend(missing(&db[id]));
        }
    }
    if extra_lints {
        for &id in &local_files {
            warnings.extend(unused_imports(&db[id]));
        }
        warnings.extend(local_var_lints(program, &local_files));
    }
    warnings
}

pub(crate) fn unused_imports(src: &Source) -> Vec<Diagnostic> {
    let (tokens, errors) = lex(src);
    if !errors.is_empty() {
        return vec![];
    }
    let (module, errors) = parse(src, &tokens);
    if !errors.is_empty() {
        return vec![];
    }
    let mut import_ranges = Vec::new();
    let mut imports = Vec::new();
    for item in &module.items {
        if matches!(item.kind, ItemKind::Import(_)) {
            import_ranges.push((item.span.start, item.span.end));
            if !item.public && !item.name.kind.starts_with('_') {
                imports.push((item.name.kind.clone(), item.name.span));
            }
        }
    }
    if imports.is_empty() {
        return vec![];
    }
    let mut used = BTreeSet::new();
    // Derives use the imported codec's local name, including an alias.
    for item in &module.items {
        if item.attr("__derived").is_some()
            && let ItemKind::Impl {
                interface: Some(interface),
                ..
            } = &item.kind
            && let TypeKind::Path(path, _) = &interface.kind
            && path.len() > 1
        {
            used.insert(path[0].kind.clone());
        }
    }
    collection_imports(&tokens, &mut used);
    for t in &tokens {
        if import_ranges
            .iter()
            .any(|&(s, e)| t.span.start >= s && t.span.end <= e)
        {
            continue;
        }
        match t.kind {
            Kind::Name => {
                used.insert(t.raw.clone());
            }
            Kind::Format => {
                if let Some(parts) = format_parts(t.value()) {
                    for part in parts {
                        if let FormatPart::Expr(raw, _) = part {
                            let sub = Source::new(0, "<fmt>", &raw);
                            let (sub_tokens, _) = lex(&sub);
                            collection_imports(&sub_tokens, &mut used);
                            for st in sub_tokens {
                                if st.kind == Kind::Name {
                                    used.insert(st.raw);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    imports
        .into_iter()
        .filter(|(name, _)| !used.contains(name))
        .map(|(name, span)| {
            Diagnostic::new("W0903", span, format!("unused import '{name}'"))
                .help("remove the import or prefix it with '_'")
        })
        .collect()
}

// A colon inside a nested literal belongs only to that literal. Empty
// braces and literals containing only spreads use the dictionary builder.
fn collection_imports(tokens: &[Token], used: &mut BTreeSet<String>) {
    let mut groups: Vec<Option<&str>> = Vec::new();
    let mut entry = false;
    for t in tokens {
        if matches!(t.kind, Kind::Comment | Kind::Doc) {
            continue;
        }
        match t.raw.as_str() {
            "}" => {
                if let Some(Some(builder)) = groups.pop() {
                    used.insert(builder.to_string());
                }
                entry = false;
            }
            ")" | "]" => {
                groups.pop();
                entry = false;
            }
            "," => entry = true,
            _ => {
                if let Some(Some(builder)) = groups.last_mut() {
                    if t.raw == ":" {
                        *builder = "HashMap";
                    } else if entry && t.raw != ".." {
                        *builder = "HashSet";
                    }
                }
                entry = t.raw == "{";
                match t.raw.as_str() {
                    "{" => groups.push(Some("HashMap")),
                    "(" | "[" => groups.push(None),
                    _ => {}
                }
            }
        }
    }
}

fn local_var_lints(program: &Program, local_files: &BTreeSet<usize>) -> Vec<Diagnostic> {
    let mut warnings = Vec::new();
    let mut seen_spans = BTreeSet::new();
    for body in program.functions.values() {
        // Embedded helpers use synthetic source file zero. They are never
        // declarations in the user's first input file.
        if body.name.starts_with("__core.") {
            continue;
        }
        if program
            .world
            .items
            .get(&body.name)
            .is_some_and(|item| item.attr("__derived").is_some())
        {
            continue;
        }
        let mut writes = vec![0usize; body.locals.len()];
        let mut mutated = vec![false; body.locals.len()];
        let mut reads = vec![false; body.locals.len()];
        for block in &body.blocks {
            for instr in &block.stmts {
                match &instr.kind {
                    Op::Set(place, rv) => {
                        writes[place.base] += 1;
                        if !place.path.is_empty() || writes[place.base] > 1 {
                            mutated[place.base] = true;
                        }
                        for p in &place.path {
                            if let tep_compiler::mir::Projection::Index(idx) = p {
                                reads[*idx] = true;
                            }
                        }
                        match rv {
                            Rvalue::Borrow(true, p)
                            | Rvalue::Object(true, p, _)
                            | Rvalue::Slice(true, p, _) => {
                                mutated[p.base] = true;
                            }
                            _ => {}
                        }
                        for id in rv.inputs() {
                            reads[id] = true;
                        }
                    }
                    Op::Reserve(place) => {
                        mutated[place.base] = true;
                        for id in place.used() {
                            reads[id] = true;
                        }
                    }
                    Op::Bounds(place, idx) => {
                        for id in place.used() {
                            reads[id] = true;
                        }
                        reads[*idx] = true;
                    }
                    Op::End(_) | Op::Flag(_, _) | Op::Destroy(_, _) | Op::Release(_) => {}
                }
            }
            match &block.term {
                Term::If(cond, _, _) => reads[*cond] = true,
                Term::Return(local) => reads[*local] = true,
                Term::Open | Term::Goto(_) | Term::Unreachable => {}
            }
        }
        for (id, decl) in body.locals.iter().enumerate() {
            if id < body.args || decl.cursor || !local_files.contains(&decl.span.file) {
                continue;
            }
            let Some(name) = decl.name.as_deref() else {
                continue;
            };
            if name.starts_with('_') || name == "self" {
                continue;
            }
            if !seen_spans.insert((decl.span, name.to_owned())) {
                continue;
            }
            if !reads[id] && !mutated[id] {
                warnings.push(
                    Diagnostic::new("W0904", decl.span, format!("unused variable '{name}'"))
                        .help("prefix with '_' if this binding is intentionally unused"),
                );
            } else if decl.mutable && !mutated[id] {
                warnings.push(
                    Diagnostic::new(
                        "W0905",
                        decl.span,
                        format!("variable '{name}' does not need to be mutable"),
                    )
                    .help("replace 'var' with 'let'"),
                );
            }
        }
    }
    warnings
}

fn raw_doc_above(src: &Source, span: tep_frontend::Span) -> String {
    let line = src.line(span.start);
    let mut lines = Vec::new();
    for i in (0..line).rev() {
        let Some(rest) = src.line_text(i).trim_start().strip_prefix("##") else {
            break;
        };
        lines.push(rest.strip_prefix(' ').unwrap_or(rest));
    }
    lines.reverse();
    lines.join("\n")
}

pub fn examples(src: &Source) -> Vec<DocExample> {
    let (tokens, _) = lex(src);
    let (module, _) = parse(src, &tokens);
    let mut out = Vec::new();
    let mut collect = |name: &str, span: tep_frontend::Span, doc: &str| {
        if doc.trim().is_empty() {
            return;
        }
        let base_line = src.line(span.start) + 1;
        let mut lines = doc.lines().peekable();
        let mut idx = 0usize;
        while let Some(line) = lines.next() {
            let trimmed = line.trim();
            if let Some(info) = trimmed.strip_prefix("```tep")
                && (info.is_empty() || info.starts_with([' ', ',', '\t']))
            {
                let flags: Vec<_> = info
                    .split([' ', ',', '\t'])
                    .filter(|s| !s.is_empty())
                    .collect();
                let ignore = flags.contains(&"ignore");
                let no_run = flags.contains(&"no_run");
                let mut code = String::new();
                for code_line in lines.by_ref() {
                    if code_line.trim() == "```" {
                        break;
                    }
                    code.push_str(code_line);
                    code.push('\n');
                }
                let ex_name = if idx == 0 {
                    name.to_owned()
                } else {
                    format!("{name}#{idx}")
                };
                out.push(DocExample {
                    name: ex_name,
                    line: base_line,
                    code,
                    ignore,
                    no_run,
                });
                idx += 1;
            }
        }
    };
    for item in &module.items {
        match &item.kind {
            ItemKind::Import(_) | ItemKind::Test(_) => {}
            ItemKind::Impl { .. } if item.attr("__derived").is_some() => {}
            ItemKind::Impl { members, .. } => {
                for m in members {
                    let doc = raw_doc_above(src, m.span);
                    collect(&m.name.kind, m.name.span, &doc);
                }
            }
            _ => {
                let doc = raw_doc_above(src, item.span);
                collect(&item.name.kind, item.name.span, &doc);
                match &item.kind {
                    ItemKind::Struct(fields) => {
                        for f in fields {
                            let fdoc = raw_doc_above(src, f.name.span);
                            collect(
                                &format!("{}.{}", item.name.kind, f.name.kind),
                                f.name.span,
                                &fdoc,
                            );
                        }
                    }
                    ItemKind::Enum(variants) => {
                        for v in variants {
                            let vdoc = raw_doc_above(src, v.name.span);
                            collect(
                                &format!("{}.{}", item.name.kind, v.name.kind),
                                v.name.span,
                                &vdoc,
                            );
                        }
                    }
                    ItemKind::Trait(methods) => {
                        for m in methods {
                            let mdoc = raw_doc_above(src, m.span);
                            collect(
                                &format!("{}.{}", item.name.kind, m.name.kind),
                                m.name.span,
                                &mdoc,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}
