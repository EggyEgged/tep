//! Read-only checked workspace & module index powering cross-file/cross-package
//! definition, hover, references, workspace/symbol, and dot completion in LSP.
use super::*;
use crate::doc::signature;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use tep_compiler::{Program, mir::Body, types::Ty};
use tep_frontend::{
    FileId, Kind, Source, Span, Token,
    ast::{Item, ItemKind, TypeKind, dotted},
};

pub(super) fn file_uri(path: &Path) -> String {
    let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut out = String::from("file://");
    for b in canon.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(*b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

pub(super) fn uri_for_source(src: &Source, fallback_uri: &str) -> String {
    if src.path.is_absolute() {
        let s = src.path.to_string_lossy();
        if s.starts_with("file://") {
            s.into_owned()
        } else if src.path.exists() {
            file_uri(&src.path)
        } else {
            format!("file://{s}")
        }
    } else if src.id == 0 {
        fallback_uri.to_owned()
    } else {
        src.path.to_string_lossy().into_owned()
    }
}

pub(super) fn utf16_range(src: &Source, s: Span) -> Value {
    let pos = |i| {
        let (line, character) = src.utf16(i);
        json!({"line": line, "character": character})
    };
    json!({"start": pos(s.start), "end": pos(s.end)})
}

pub(super) fn unmangle(name: &str) -> String {
    if let Some(rest) = name
        .strip_prefix("__m")
        .or_else(|| name.strip_prefix("__lib"))
        && let Some((_, tail)) = rest.split_once('_')
    {
        return tail.to_owned();
    }
    if let Some(tail) = name.strip_prefix("__core.") {
        return tail.to_owned();
    }
    name.to_owned()
}

pub(super) fn pretty_ty(ty: &Ty) -> String {
    match ty {
        Ty::Unit => "()".into(),
        Ty::Never => "!".into(),
        Ty::Bool => "bool".into(),
        Ty::Char => "char".into(),
        Ty::Int(n) => n.to_string(),
        Ty::Float(n) => format!("f{n}"),
        Ty::Dyn(name) => format!("dyn {}", unmangle(name)),
        Ty::Str => "str".into(),
        Ty::Ref(m, t) => format!("&{}{}", if *m { "mut " } else { "" }, pretty_ty(t)),
        Ty::Raw(m, t) => format!("*{} {}", if *m { "mut" } else { "const" }, pretty_ty(t)),
        Ty::Slice(t) => format!("[{}]", pretty_ty(t)),
        Ty::Array(t, n) => format!("[{}; {n}]", pretty_ty(t)),
        Ty::Tuple(ts) => {
            let inner: Vec<_> = ts.iter().map(pretty_ty).collect();
            if inner.len() == 1 {
                format!("({},)", inner[0])
            } else {
                format!("({})", inner.join(", "))
            }
        }
        Ty::Adt(n, ts) => {
            let head = unmangle(n);
            if ts.is_empty() {
                head
            } else {
                let args: Vec<_> = ts.iter().map(pretty_ty).collect();
                format!("{head}[{}]", args.join(", "))
            }
        }
        Ty::Fn(args, r) => {
            let inner: Vec<_> = args.iter().map(pretty_ty).collect();
            format!("fn({}) -> {}", inner.join(", "), pretty_ty(r))
        }
        Ty::Closure(env) => format!("{} closure", env.capability()),
        Ty::Future(info) => format!("Future[{}]", pretty_ty(&info.output)),
        Ty::Param(n) => n
            .rsplit("::")
            .next()
            .unwrap_or(n)
            .trim_start_matches('#')
            .to_owned(),
        Ty::Const(n) => n.to_string(),
        Ty::BoundArray(t, n) => format!("[{}; {}]", pretty_ty(t), pretty_ty(n)),
        Ty::Var(_) => "_".into(),
    }
}

fn peel_ref(ty: &Ty) -> &Ty {
    let mut cur = ty;
    while let Ty::Ref(_, inner) = cur {
        cur = inner;
    }
    cur
}

fn type_owner_name(ty: &Ty) -> Option<String> {
    match peel_ref(ty) {
        Ty::Adt(name, _) => Some(name.clone()),
        Ty::Int(i) => Some(i.to_string()),
        Ty::Str => Some("str".into()),
        Ty::Dyn(name) => Some(name.clone()),
        _ => None,
    }
}

pub(super) struct CheckedUnit {
    pub root: Option<PathBuf>,
    pub package_name: Option<String>,
    pub db: Sources,
    pub dependencies: Vec<String>,
    lexed: Vec<std::cell::OnceCell<Vec<Token>>>,
    pub names: BTreeMap<FileId, BTreeMap<String, String>>,
    pub library_files: BTreeSet<FileId>,
    pub items: Vec<Item>,
    pub program: Option<Program>,
    pub errors: Vec<Diagnostic>,
}

impl CheckedUnit {
    pub fn from_snapshot(
        root: Option<PathBuf>,
        package_name: Option<String>,
        unit: modules::Unit,
        mut errors: Vec<Diagnostic>,
    ) -> Self {
        let names = unit.config.names.clone();
        let library_files = unit.config.library_files.clone();
        let items = unit.module.items.clone();
        let program = if errors.is_empty() {
            match interactive::check(unit.module, unit.config) {
                Ok(p) => {
                    errors = p.warnings.clone();
                    Some(p)
                }
                Err(errs) => {
                    errors = errs;
                    None
                }
            }
        } else {
            None
        };
        let errors = errors.iter().map(|d| d.with_origins(&unit.db)).collect();
        Self {
            root,
            package_name,
            dependencies: Vec::new(),
            lexed: (0..unit.db.0.len())
                .map(|_| std::cell::OnceCell::new())
                .collect(),
            db: unit.db,
            names,
            library_files,
            items,
            program,
            errors,
        }
    }

    fn tokens(&self, file: FileId) -> &[Token] {
        self.lexed[file].get_or_init(|| lex(&self.db[file]).0)
    }

    pub fn file_for_path(&self, path: &Path) -> Option<FileId> {
        self.db.0.iter().position(|s| s.path == path)
    }

    pub fn canonical(&self, file: FileId, name: &str) -> String {
        if let Some(map) = self.names.get(&file) {
            let mut end = name.len();
            loop {
                if let Some(resolved) = map.get(&name[..end]) {
                    return format!("{resolved}{}", &name[end..]);
                }
                let Some(dot) = name[..end].rfind('.') else {
                    break;
                };
                end = dot;
            }
        }
        name.to_owned()
    }

    pub fn render_diagnostics(&self, file: FileId, fallback_uri: &str) -> Value {
        let local: Vec<_> = self.errors.iter().filter(|d| d.span.file == file).collect();
        self.render_slice(&local, fallback_uri)
    }

    pub fn render_slice(&self, problems: &[&Diagnostic], fallback_uri: &str) -> Value {
        Value::Array(
            problems
                .iter()
                .map(|d| {
                    let mut text = d.message.clone();
                    if let Some(hint) = &d.help {
                        text.push('\n');
                        text.push_str(hint);
                    }
                    let primary_src = &self.db[d.span.file];
                    let related: Vec<_> = d
                        .labels
                        .iter()
                        .filter_map(|(s, label)| {
                            let target_src = self.db.0.get(s.file)?;
                            let uri = uri_for_source(target_src, fallback_uri);
                            Some(json!({
                                "location": {
                                    "uri": uri,
                                    "range": utf16_range(target_src, *s),
                                },
                                "message": label,
                            }))
                        })
                        .collect();
                    json!({
                        "range": utf16_range(primary_src, d.span),
                        "code": d.code,
                        "source": "tep",
                        "severity": if d.warning() { 2 } else { 1 },
                        "message": text,
                        "relatedInformation": related,
                    })
                })
                .collect(),
        )
    }

    pub(super) fn item_source_sig(&self, item: &Item) -> String {
        let Some(src) = self.db.0.get(item.name.span.file) else {
            return unmangle(&item.name.kind);
        };
        let sig = signature(src, self.tokens(src.id), item);
        if sig.is_empty() {
            unmangle(&item.name.kind)
        } else {
            sig.to_owned()
        }
    }

    fn item_location(&self, item: &Item, fallback_uri: &str) -> Option<Value> {
        let src = self.db.0.get(item.name.span.file)?;
        Some(json!({
            "uri": uri_for_source(src, fallback_uri),
            "range": utf16_range(src, item.name.span),
        }))
    }

    fn span_location(&self, span: Span, fallback_uri: &str) -> Option<Value> {
        let src = self.db.0.get(span.file)?;
        Some(json!({
            "uri": uri_for_source(src, fallback_uri),
            "range": utf16_range(src, span),
        }))
    }

    pub(super) fn enclosing_body(&self, file: FileId, at: usize) -> Option<(&Item, Option<&Body>)> {
        let program = self.program.as_ref();
        for item in &self.items {
            if item.span.file != file || !(item.span.start..=item.span.end).contains(&at) {
                continue;
            }
            match &item.kind {
                ItemKind::Function(_) | ItemKind::Test(_) => {
                    let body = program.and_then(|p| p.functions.get(&item.name.kind));
                    return Some((item, body));
                }
                ItemKind::Impl { members, .. } => {
                    for m in members {
                        if m.span.file == file && (m.span.start..=m.span.end).contains(&at) {
                            let body = program.and_then(|p| {
                                p.functions.values().find(|b| {
                                    p.world
                                        .items
                                        .get(&b.name)
                                        .is_some_and(|wi| wi.name.span == m.name.span)
                                })
                            });
                            return Some((m, body));
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub(super) fn local_binding(
        &self,
        file: FileId,
        at: usize,
        name: &str,
    ) -> Option<(Ty, Span, bool)> {
        let (_, Some(body)) = self.enclosing_body(file, at)? else {
            return None;
        };
        body.locals
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.name.as_deref() == Some(name) && l.span.file == file && l.span.start <= at
            })
            .max_by_key(|(_, l)| l.span.start)
            .map(|(id, l)| (l.ty.clone(), l.span, id < body.args))
    }

    pub(super) fn resolve_chain_ty(&self, file: FileId, at: usize, parts: &[&str]) -> Option<Ty> {
        let (&first, rest) = parts.split_first()?;
        let (mut ty, _, _) = self.local_binding(file, at, first)?;
        let world = &self.program.as_ref()?.world;
        for &field in rest {
            let Ty::Adt(adt, args) = peel_ref(&ty) else {
                return None;
            };
            let def = world.defs.get(adt)?;
            let member = def.fields.iter().find(|f| f.name == field)?;
            let subst = def.subst(args);
            ty = member.ty.substitute(&subst);
        }
        Some(ty)
    }

    pub(super) fn find_method_key(&self, ty: &Ty, method: &str) -> Option<String> {
        let world = &self.program.as_ref()?.world;
        let owner = type_owner_name(ty)?;
        for (key, target) in &world.methods {
            if let Some(item) = world.items.get(key)
                && item.name.kind == method
                && type_owner_name(target).as_deref() == Some(owner.as_str())
            {
                return Some(key.clone());
            }
        }
        if let Some(map) = world
            .traits
            .methods
            .get(&(owner.clone(), method.to_owned()))
            && let Some(key) = map.values().next()
        {
            return Some(key.clone());
        }
        if let Ty::Dyn(trait_name) = peel_ref(ty)
            && let Some(Item {
                kind: ItemKind::Trait(methods),
                ..
            }) = world.items.get(trait_name)
            && methods.iter().any(|m| m.name.kind == method)
        {
            return Some(trait_name.clone());
        }
        None
    }

    fn find_field_doc(&self, adt: &str, field_name: &str) -> Option<(Span, String)> {
        let world = &self.program.as_ref()?.world;
        let item = world.items.get(adt)?;
        let ItemKind::Struct(fields) = &item.kind else {
            return None;
        };
        let f = fields.iter().find(|f| f.name.kind == field_name)?;
        Some((f.name.span, f.doc.clone()))
    }

    fn methods_for_type(&self, ty: &Ty, file: FileId) -> Vec<(String, String, String)> {
        let Some(program) = &self.program else {
            return vec![];
        };
        let world = &program.world;
        let Some(owner) = type_owner_name(ty) else {
            return vec![];
        };
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        if let Ty::Dyn(trait_name) = peel_ref(ty)
            && let Some(Item {
                kind: ItemKind::Trait(methods),
                ..
            }) = world.items.get(trait_name)
        {
            for m in methods {
                if seen.insert(m.name.kind.clone()) {
                    out.push((m.name.kind.clone(), self.item_source_sig(m), m.doc.clone()));
                }
            }
            return out;
        }
        for (key, target) in &world.methods {
            if type_owner_name(target).as_deref() != Some(owner.as_str()) {
                continue;
            }
            let Some(item) = world.items.get(key) else {
                continue;
            };
            let is_same_file = item.name.span.file == file;
            if !item.public
                && !is_same_file
                && !world
                    .traits
                    .methods
                    .contains_key(&(owner.clone(), item.name.kind.clone()))
            {
                continue;
            }
            if seen.insert(item.name.kind.clone()) {
                out.push((
                    item.name.kind.clone(),
                    self.item_source_sig(item),
                    item.doc.clone(),
                ));
            }
        }
        out
    }

    fn import_target_location(
        &self,
        doc_tokens: &[Token],
        idx: usize,
        file: FileId,
        fallback_uri: &str,
    ) -> Option<Value> {
        // Walk back to see if we're inside an `import ...` line on the same statement.
        let src = self.db.0.get(file)?;
        let line = src.line(doc_tokens[idx].span.start);
        let line_tokens: Vec<&Token> = doc_tokens
            .iter()
            .filter(|t| {
                src.line(t.span.start) == line
                    && !matches!(t.kind, Kind::Comment | Kind::Doc | Kind::Nl)
            })
            .collect();
        if line_tokens.first()?.raw != "import"
            && !(line_tokens.len() > 1
                && line_tokens[0].raw == "pub"
                && line_tokens[1].raw == "import")
        {
            return None;
        }
        let import_start = if line_tokens[0].raw == "pub" { 2 } else { 1 };
        let path_parts: Vec<&str> = line_tokens[import_start..]
            .iter()
            .filter(|t| t.kind == Kind::Name)
            .map(|t| t.raw.as_str())
            .collect();
        if path_parts.is_empty() {
            return None;
        }
        let alias = *path_parts.last()?;
        // First try resolving direct alias -> item (for `import dep.sym` or `import package.mod.sym`).
        if let Some(key) = self.names.get(&file).and_then(|m| m.get(alias))
            && let Some(item) = self.program.as_ref().and_then(|p| p.world.items.get(key))
        {
            return self.item_location(item, fallback_uri);
        }
        // Otherwise look for any imported symbol under `{alias}.*` and jump to top of its source file!
        let prefix = format!("{alias}.");
        if let Some((_, key)) = self
            .names
            .get(&file)?
            .iter()
            .find(|(k, _)| k.starts_with(&prefix))
            && let Some(item) = self.program.as_ref().and_then(|p| p.world.items.get(key))
        {
            let target_src = self.db.0.get(item.name.span.file)?;
            return Some(json!({
                "uri": uri_for_source(target_src, fallback_uri),
                "range": utf16_range(target_src, target_src.span(0, 0)),
            }));
        }
        // If importing a package/dep directly with empty exports, locate its file via graph.
        if let Some(root) = &self.root
            && let Ok(graph) = package::Graph::inspect(root)
        {
            if path_parts[0] == "package" {
                let mut base = root.join("src");
                for part in path_parts.iter().skip(1) {
                    base.push(part);
                    let cand = base.with_extension("tep");
                    if cand.is_file() {
                        return Some(json!({
                            "uri": file_uri(&cand),
                            "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}},
                        }));
                    }
                }
            } else {
                let node = graph.node();
                let dep_dir = if path_parts[0] == node.name {
                    Some(root.clone())
                } else {
                    node.deps.get(path_parts[0]).cloned()
                };
                if let Some(dir) = dep_dir {
                    let lib = dir.join("src/lib.tep");
                    if lib.is_file() {
                        return Some(json!({
                            "uri": file_uri(&lib),
                            "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}},
                        }));
                    }
                }
            }
        }
        None
    }

    pub fn definition(&self, doc: &Document, file: FileId, params: &Value) -> Option<Value> {
        let pos = &params["position"];
        let at = doc.src.offset(
            pos["line"].as_u64()? as usize,
            pos["character"].as_u64()? as usize,
        )?;
        let index = doc
            .tokens
            .iter()
            .position(|t| t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&at))?;
        let token = &doc.tokens[index];

        if let Some(origin) = self.db[file]
            .origins
            .iter()
            .find(|o| o.call.start == token.span.start && o.name == token.raw)
        {
            return self.span_location(origin.definition, &doc.src.path.to_string_lossy());
        }
        // 1. Import path target.
        if let Some(loc) =
            self.import_target_location(&doc.tokens, index, file, &doc.src.path.to_string_lossy())
        {
            return Some(loc);
        }

        let fallback_uri = doc.src.path.to_string_lossy();
        let chain = dotted_chain_at(&doc.tokens, index);
        let full_chain = chain.join(".");

        // 2. Qualified module/item path (`dep.func`, `sub.Type`, etc.).
        if chain.len() > 1
            && let Some(key) = self.names.get(&file).and_then(|m| m.get(&full_chain))
            && let Some(item) = self.find_item_by_key(key)
        {
            return self.item_location(item, &fallback_uri);
        }

        // 3. Field or method access after `.` (`x.field`, `x.method()`, `Type.method`).
        if chain.len() > 1 {
            let prefix = &chain[..chain.len() - 1];
            let member = chain[chain.len() - 1];
            // Check `Type.method`
            if let Some(ty_key) = self.names.get(&file).and_then(|m| m.get(&prefix.join(".")))
                && let Some(mkey) = self.find_method_key(&Ty::Adt(ty_key.clone(), vec![]), member)
                && let Some(item) = self.find_item_by_key(&mkey)
            {
                return self.item_location(item, &fallback_uri);
            }
            if let Some(ty) = self.resolve_chain_ty(file, at, prefix) {
                if let Ty::Adt(adt, _) = peel_ref(&ty)
                    && let Some((fspan, _)) = self.find_field_doc(adt, member)
                {
                    return self.span_location(fspan, &fallback_uri);
                }
                if let Some(mkey) = self.find_method_key(&ty, member)
                    && let Some(item) = self.find_item_by_key(&mkey)
                {
                    return self.item_location(item, &fallback_uri);
                }
            }
            return None;
        }

        // 4. Local binding or parameter inside enclosing function.
        if let Some((_, decl_span, _)) = self.local_binding(file, at, &token.raw) {
            return self.span_location(decl_span, &fallback_uri);
        }

        // 5. Top-level item (local or imported).
        let canonical = self.canonical(file, &token.raw);
        if let Some(item) = self.find_item_by_key(&canonical) {
            return self.item_location(item, &fallback_uri);
        }
        // Fallback: if clicking an import alias directly, jump to imported module.
        let prefix = format!("{}.", token.raw);
        if let Some((_, key)) = self
            .names
            .get(&file)?
            .iter()
            .find(|(k, _)| k.starts_with(&prefix))
            && let Some(item) = self.find_item_by_key(key)
        {
            let target_src = self.db.0.get(item.name.span.file)?;
            return Some(json!({
                "uri": uri_for_source(target_src, &fallback_uri),
                "range": utf16_range(target_src, target_src.span(0, 0)),
            }));
        }
        None
    }

    pub fn hover(&self, doc: &Document, file: FileId, params: &Value) -> Option<Value> {
        let pos = &params["position"];
        let at = doc.src.offset(
            pos["line"].as_u64()? as usize,
            pos["character"].as_u64()? as usize,
        )?;
        let index = doc
            .tokens
            .iter()
            .position(|t| t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&at))?;
        let token = &doc.tokens[index];
        let chain = dotted_chain_at(&doc.tokens, index);
        let full_chain = chain.join(".");

        let hover_value = |text: String| {
            json!({
                "range": utf16_range(&doc.src, token.span),
                "contents": {"kind": "plaintext", "value": text.trim()},
            })
        };

        // Qualified module/item path.
        if chain.len() > 1
            && let Some(key) = self.names.get(&file).and_then(|m| m.get(&full_chain))
            && let Some(item) = self.find_item_by_key(key)
        {
            let sig = self.item_source_sig(item);
            return Some(hover_value(format!("{sig}\n\n{}", item.doc)));
        }

        // Field or method hover after `.`.
        if chain.len() > 1 {
            let prefix = &chain[..chain.len() - 1];
            let member = chain[chain.len() - 1];
            if let Some(ty_key) = self.names.get(&file).and_then(|m| m.get(&prefix.join(".")))
                && let Some(mkey) = self.find_method_key(&Ty::Adt(ty_key.clone(), vec![]), member)
                && let Some(item) = self.find_item_by_key(&mkey)
            {
                let sig = self.item_source_sig(item);
                return Some(hover_value(format!("{sig}\n\n{}", item.doc)));
            }
            if let Some(ty) = self.resolve_chain_ty(file, at, prefix) {
                if let Ty::Adt(adt, args) = peel_ref(&ty)
                    && let Some(world) = self.program.as_ref().map(|p| &p.world)
                    && let Some(def) = world.defs.get(adt)
                    && let Some(f) = def.fields.iter().find(|f| f.name == member)
                {
                    let fty = pretty_ty(&f.ty.substitute(&def.subst(args)));
                    let doc_text = self
                        .find_field_doc(adt, member)
                        .map(|(_, d)| d)
                        .unwrap_or_default();
                    return Some(hover_value(format!("{member}: {fty}\n\n{doc_text}")));
                }
                if let Some(mkey) = self.find_method_key(&ty, member)
                    && let Some(item) = self.find_item_by_key(&mkey)
                {
                    let sig = self.item_source_sig(item);
                    return Some(hover_value(format!("{sig}\n\n{}", item.doc)));
                }
            }
            return None;
        }

        // Local binding / parameter hover.
        if let Some((ty, _, is_arg)) = self.local_binding(file, at, &token.raw) {
            let label = if is_arg { "" } else { "let " };
            return Some(hover_value(format!(
                "{label}{}: {}",
                token.raw,
                pretty_ty(&ty)
            )));
        }

        // Top-level item hover.
        let canonical = self.canonical(file, &token.raw);
        if let Some(item) = self.find_item_by_key(&canonical) {
            let sig = self.item_source_sig(item);
            return Some(hover_value(format!("{sig}\n\n{}", item.doc)));
        }
        None
    }

    pub fn dot_completion(
        &self,
        doc: &Document,
        file: FileId,
        params: &Value,
    ) -> Option<Vec<Value>> {
        let pos = &params["position"];
        let at = doc.src.offset(
            pos["line"].as_u64()? as usize,
            pos["character"].as_u64()? as usize,
        )?;
        let before = &doc.src.text[..at];
        // Find if cursor is right after `.` or typing an identifier right after `.`.
        let trimmed = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
        if !trimmed.ends_with('.') {
            return None;
        }
        let dot_pos = trimmed.len() - 1;
        // Build the chain ending right before `.`
        let expr_before = trimmed[..dot_pos].trim_end();
        let chain_raw: String = expr_before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if chain_raw.is_empty() {
            return Some(vec![]);
        }
        let parts: Vec<&str> = chain_raw.split('.').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return Some(vec![]);
        }
        let prefix = parts.join(".");
        let mut results = Vec::new();
        let mut seen = BTreeSet::new();

        // 1. Imported module alias (`dep.`, `std.fs.`, `sample.`).
        let mod_prefix = format!("{prefix}.");
        if let Some(map) = self.names.get(&file) {
            for (alias, key) in map {
                if let Some(rest) = alias.strip_prefix(&mod_prefix) {
                    let head = rest.split('.').next().unwrap_or(rest);
                    if !seen.insert(head.to_owned()) {
                        continue;
                    }
                    let (kind, detail, documentation) =
                        if let Some(item) = self.find_item_by_key(key) {
                            let k = completion_kind(&item.kind);
                            (k, self.item_source_sig(item), item.doc.clone())
                        } else {
                            (9, String::new(), String::new())
                        };
                    results.push(json!({
                        "label": head,
                        "kind": kind,
                        "detail": detail,
                        "documentation": documentation,
                    }));
                }
            }
        }
        if !results.is_empty() {
            return Some(results);
        }

        // 2. Type name (`io.BufReader.`, `MyType.`).
        if let Some(ty_key) = self.names.get(&file).and_then(|m| m.get(&prefix))
            && self.find_item_by_key(ty_key).is_some_and(|i| {
                matches!(
                    i.kind,
                    ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Trait(_)
                )
            })
        {
            for (name, sig, doc_text) in
                self.methods_for_type(&Ty::Adt(ty_key.clone(), vec![]), file)
            {
                if seen.insert(name.clone()) {
                    results.push(json!({
                        "label": name,
                        "kind": 2,
                        "detail": sig,
                        "documentation": doc_text,
                    }));
                }
            }
            return Some(results);
        }

        // 3. Value / local / field chain (`reader.`, `s.`).
        if let Some(ty) = self.resolve_chain_ty(file, at, &parts) {
            if let Ty::Adt(adt, args) = peel_ref(&ty)
                && let Some(world) = self.program.as_ref().map(|p| &p.world)
                && let Some(def) = world.defs.get(adt)
            {
                let subst = def.subst(args);
                let same_file = def.span.file == file;
                for f in &def.fields {
                    if !f.public && !same_file {
                        continue;
                    }
                    if seen.insert(f.name.clone()) {
                        let doc_text = self
                            .find_field_doc(adt, &f.name)
                            .map(|(_, d)| d)
                            .unwrap_or_default();
                        results.push(json!({
                            "label": f.name,
                            "kind": 5,
                            "detail": format!("{}: {}", f.name, pretty_ty(&f.ty.substitute(&subst))),
                            "documentation": doc_text,
                        }));
                    }
                }
            }
            for (name, sig, doc_text) in self.methods_for_type(&ty, file) {
                if seen.insert(name.clone()) {
                    results.push(json!({
                        "label": name,
                        "kind": 2,
                        "detail": sig,
                        "documentation": doc_text,
                    }));
                }
            }
        }
        Some(results)
    }

    pub fn local_completions(&self, file: FileId, at: usize) -> Vec<Value> {
        let Some((_, Some(body))) = self.enclosing_body(file, at) else {
            return vec![];
        };
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for l in &body.locals {
            if l.span.file != file || l.span.start > at {
                continue;
            }
            let Some(name) = &l.name else {
                continue;
            };
            if name.starts_with('_') || !seen.insert(name.clone()) {
                continue;
            }
            out.push(json!({
                "label": name,
                "kind": 6,
                "detail": pretty_ty(&l.ty),
            }));
        }
        out
    }

    pub(super) fn find_item_by_key(&self, key: &str) -> Option<&Item> {
        if let Some(p) = &self.program
            && let Some(item) = p.world.items.get(key)
        {
            return Some(item);
        }
        self.items.iter().find(|i| i.name.kind == key)
    }
}

pub(super) fn dotted_chain_at(tokens: &[Token], index: usize) -> Vec<&str> {
    let mut parts = vec![tokens[index].raw.as_str()];
    let mut i = index;
    while i >= 2 && tokens[i - 1].raw == "." && tokens[i - 2].kind == Kind::Name {
        parts.push(tokens[i - 2].raw.as_str());
        i -= 2;
    }
    parts.reverse();
    parts
}

pub(super) fn completion_kind(kind: &ItemKind) -> u32 {
    match kind {
        ItemKind::Function(_) => 3,
        ItemKind::Struct(_) => 22,
        ItemKind::Enum(_) => 13,
        ItemKind::Constant(..) => 21,
        ItemKind::Trait(_) => 8,
        ItemKind::Import(_) => 9,
        _ => 7,
    }
}

pub(super) fn symbol_kind(kind: &ItemKind) -> u32 {
    match kind {
        ItemKind::Function(_) => 12,
        ItemKind::Struct(_) => 23,
        ItemKind::Enum(_) => 10,
        ItemKind::Constant(..) => 14,
        ItemKind::Trait(_) => 11,
        ItemKind::Import(_) => 2,
        _ => 5,
    }
}

// Direct imports refer to the exported item before any local alias.
// Renaming the export must update the import path and preserve the alias.
fn import_key(unit: &CheckedUnit, file: FileId, tokens: &[Token], i: usize) -> Option<String> {
    if tokens.get(i + 1).is_some_and(|t| t.raw == ".")
        || !tokens[..i]
            .iter()
            .rev()
            .take_while(|t| t.kind != Kind::Nl)
            .any(|t| t.raw == "import")
    {
        return None;
    }
    let binding = if tokens.get(i + 1).is_some_and(|t| t.raw == "as") {
        tokens.get(i + 2)?
    } else {
        &tokens[i]
    };
    unit.names.get(&file)?.get(&binding.raw).cloned()
}

pub(super) fn references(
    units: &[CheckedUnit],
    active: &CheckedUnit,
    doc: &Document,
    file: FileId,
    params: &Value,
) -> Vec<Value> {
    let include_decl = params["context"]["includeDeclaration"]
        .as_bool()
        .unwrap_or(true);
    let Some(pos) = params.get("position") else {
        return vec![];
    };
    let (Some(line), Some(character)) = (pos["line"].as_u64(), pos["character"].as_u64()) else {
        return vec![];
    };
    let Some(at) = doc.src.offset(line as usize, character as usize) else {
        return vec![];
    };
    let Some(index) = doc
        .tokens
        .iter()
        .position(|t| t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&at))
    else {
        return vec![];
    };
    let token = &doc.tokens[index];
    let chain = dotted_chain_at(&doc.tokens, index);
    let fallback_uri = doc.src.path.to_string_lossy();

    // Case 1: local variable / parameter -> search strictly inside enclosing function.
    if chain.len() == 1
        && let Some((_, decl_span, _)) = active.local_binding(file, at, &token.raw)
        && let Some((encl, _)) = active.enclosing_body(file, at)
    {
        let mut results = Vec::new();
        for (i, t) in doc.tokens.iter().enumerate() {
            if t.kind != Kind::Name
                || t.raw != token.raw
                || t.span.start < encl.span.start
                || t.span.end > encl.span.end
            {
                continue;
            }
            if i > 0 && doc.tokens[i - 1].raw == "." {
                continue;
            }
            if !include_decl && t.span.start == decl_span.start {
                continue;
            }
            if active
                .local_binding(file, t.span.start, &t.raw)
                .is_none_or(|(_, s, _)| s != decl_span)
            {
                continue;
            }
            results.push(json!({
                "uri": fallback_uri,
                "range": utf16_range(&doc.src, t.span),
            }));
        }
        return results;
    }

    // Case 2: determine canonical key (top-level item, qualified item, or method).
    let target_key = if chain.len() > 1 {
        let full = chain.join(".");
        if let Some(key) = import_key(active, file, &doc.tokens, index) {
            Some(key)
        } else if let Some(k) = active.names.get(&file).and_then(|m| m.get(&full)) {
            Some(k.clone())
        } else {
            let prefix = &chain[..chain.len() - 1];
            let member = chain[chain.len() - 1];
            active
                .resolve_chain_ty(file, at, prefix)
                .and_then(|ty| active.find_method_key(&ty, member))
                .or_else(|| {
                    active
                        .names
                        .get(&file)
                        .and_then(|m| m.get(&prefix.join(".")))
                        .and_then(|ty_key| {
                            active.find_method_key(&Ty::Adt(ty_key.clone(), vec![]), member)
                        })
                })
        }
    } else {
        let canonical = active.canonical(file, &token.raw);
        active.find_item_by_key(&canonical).map(|_| canonical)
    };

    let Some(target_key) = target_key else {
        return vec![];
    };
    let Some(target_item) = active.find_item_by_key(&target_key) else {
        return vec![];
    };
    let Some(target_src) = active.db.0.get(target_item.name.span.file) else {
        return vec![];
    };
    // Match by canonical declaration (path, start, end) so references work across
    // different CheckedUnits whose unit-local `__m{id}_` mangling IDs differ.
    let target_decl = (
        target_src.path.clone(),
        target_item.name.span.start,
        target_item.name.span.end,
    );
    let short_name = unmangle(&target_item.name.kind);

    let mut seen_locs = BTreeSet::new();
    let mut results = Vec::new();
    for unit in units {
        for (fid, src) in unit.db.0.iter().enumerate() {
            if unit.library_files.contains(&fid) {
                continue;
            }
            let tokens = unit.tokens(fid);
            for (i, t) in tokens.iter().enumerate() {
                if t.kind != Kind::Name || t.raw != short_name {
                    continue;
                }
                let chain = dotted_chain_at(tokens, i);
                let resolved = if chain.len() > 1 {
                    let full = chain.join(".");
                    import_key(unit, fid, tokens, i)
                        .or_else(|| unit.names.get(&fid).and_then(|m| m.get(&full)).cloned())
                        .or_else(|| {
                            let prefix = &chain[..chain.len() - 1];
                            let member = chain[chain.len() - 1];
                            unit.resolve_chain_ty(fid, t.span.start, prefix)
                                .and_then(|ty| unit.find_method_key(&ty, member))
                                .or_else(|| {
                                    unit.names
                                        .get(&fid)
                                        .and_then(|m| m.get(&prefix.join(".")))
                                        .and_then(|ty_key| {
                                            unit.find_method_key(
                                                &Ty::Adt(ty_key.clone(), vec![]),
                                                member,
                                            )
                                        })
                                })
                        })
                } else {
                    if unit.local_binding(fid, t.span.start, &t.raw).is_some() {
                        continue;
                    }
                    Some(unit.canonical(fid, &t.raw))
                };
                let Some(res_key) = resolved else {
                    continue;
                };
                let Some(res_item) = unit.find_item_by_key(&res_key) else {
                    continue;
                };
                let Some(res_src) = unit.db.0.get(res_item.name.span.file) else {
                    continue;
                };
                let res_decl = (
                    res_src.path.clone(),
                    res_item.name.span.start,
                    res_item.name.span.end,
                );
                if res_decl != target_decl {
                    continue;
                }
                let is_decl = src.path == target_decl.0
                    && t.span.start == target_decl.1
                    && t.span.end == target_decl.2;
                if !include_decl && is_decl {
                    continue;
                }
                let uri = uri_for_source(src, &fallback_uri);
                if seen_locs.insert((uri.clone(), t.span.start, t.span.end)) {
                    results.push((
                        uri.clone(),
                        t.span.start,
                        json!({"uri": uri, "range": utf16_range(src, t.span)}),
                    ));
                }
            }
        }
    }
    results.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    results.into_iter().map(|(_, _, v)| v).collect()
}

pub(super) fn workspace_symbols(units: &[CheckedUnit], query: &str) -> Vec<Value> {
    let needle = query.to_lowercase();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for unit in units {
        let pkg = unit.package_name.as_deref().unwrap_or("");
        for item in &unit.items {
            if unit.library_files.contains(&item.name.span.file) {
                continue;
            }
            if matches!(item.kind, ItemKind::Import(_) | ItemKind::Test(_)) {
                continue;
            }
            let Some(src) = unit.db.0.get(item.name.span.file) else {
                continue;
            };
            let uri = uri_for_source(src, &src.path.to_string_lossy());
            match &item.kind {
                ItemKind::Impl {
                    target, members, ..
                } => {
                    let container = match &target.kind {
                        TypeKind::Path(path, _) => unmangle(&dotted(path)),
                        _ => pkg.to_owned(),
                    };
                    for m in members {
                        let name = unmangle(&m.name.kind);
                        if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                            continue;
                        }
                        if seen.insert((uri.clone(), name.clone(), m.name.span.start)) {
                            out.push(json!({
                                "name": name,
                                "kind": 6,
                                "location": {
                                    "uri": uri,
                                    "range": utf16_range(src, m.name.span),
                                },
                                "containerName": container,
                            }));
                        }
                    }
                }
                _ => {
                    let name = unmangle(&item.name.kind);
                    if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    if seen.insert((uri.clone(), name.clone(), item.name.span.start)) {
                        out.push(json!({
                            "name": name,
                            "kind": symbol_kind(&item.kind),
                            "location": {
                                "uri": uri,
                                "range": utf16_range(src, item.name.span),
                            },
                            "containerName": pkg,
                        }));
                    }
                }
            }
        }
    }
    out
}
