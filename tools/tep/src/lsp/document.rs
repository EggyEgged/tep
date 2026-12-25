use super::*;
use crate::doc::signature;
use index::{CheckedUnit, completion_kind, symbol_kind, utf16_range};
use tep_frontend::{
    Kind, Source, Span, Token,
    ast::{Item, ItemKind, Module, TypeKind, dotted},
    format::format_source,
    lexer,
};

pub(super) struct Document {
    pub version: i64,
    pub(super) src: Source,
    pub(super) tokens: Vec<Token>,
    module: Module,
    problems: Vec<Diagnostic>,
    pub(super) checked: Option<CheckedUnit>,
}

impl Document {
    pub fn new(uri: &str, text: &str, version: i64) -> Self {
        let src = Source::new(0, uri, text);
        let (tokens, mut problems) = lex(&src);
        let (module, errors) = parse(&src, &tokens);
        problems.extend(errors);
        // Standalone buffers can use the same bundled modules as the CLI.
        // Leave package names to the overlay pass, which has a path graph.
        let local = module.items.iter().all(|i| match &i.kind {
            ItemKind::Import(path) => matches!(path[0].kind.as_str(), "std" | "alloc" | "core"),
            _ => true,
        });
        let mut checked = None;
        if problems.is_empty() && local {
            let executable = module
                .items
                .iter()
                .any(|i| i.name.kind == "main" && matches!(i.kind, ItemKind::Function(_)));
            let overlays = BTreeMap::from([(src.path.clone(), src.text.clone())]);
            if let Ok((mut unit, errors)) = modules::snapshot(&src.path, None, false, &overlays) {
                unit.config.executable = executable;
                let cu = CheckedUnit::from_snapshot(None, None, unit, errors);
                problems = cu
                    .errors
                    .iter()
                    .filter(|d| d.span.file == 0)
                    .cloned()
                    .collect();
                checked = Some(cu);
            }
        }
        Self {
            src,
            tokens,
            module,
            problems,
            version,
            checked,
        }
    }
    fn range(&self, s: Span) -> Value {
        utf16_range(&self.src, s)
    }
    pub fn diagnostics(&self) -> Value {
        if let Some(cu) = &self.checked {
            cu.render_diagnostics(0, &self.src.path.to_string_lossy())
        } else {
            self.render(&self.problems)
        }
    }
    pub fn render(&self, problems: &[Diagnostic]) -> Value {
        Value::Array(
            problems
                .iter()
                .map(|d| {
                    let mut text = d.message.clone();
                    if let Some(hint) = &d.help {
                        text.push('\n');
                        text.push_str(hint)
                    }
                    let related: Vec<_> = d
                        .labels
                        .iter()
                        .filter(|(s, _)| s.file == d.span.file)
                        .map(|(s, label)| {
                            json!({"location":{"uri":self.src.path,"range":self.range(*s)},"message":label})
                        })
                        .collect();
                    json!({"range":self.range(d.span),"code":d.code,"source":"tep","severity":if d.warning(){2}else{1},"message":text,"relatedInformation":related})
                })
                .collect(),
        )
    }
    fn items(&self) -> impl Iterator<Item = &Item> {
        self.module
            .items
            .iter()
            .filter(|i| !matches!(i.kind, ItemKind::Test(_) | ItemKind::Impl { .. }))
    }
    fn locate(&self, params: &Value) -> Option<(&Item, Span)> {
        let pos = &params["position"];
        let at = self.src.offset(
            pos["line"].as_u64()? as usize,
            pos["character"].as_u64()? as usize,
        )?;
        let index = self
            .tokens
            .iter()
            .position(|t| t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&at))?;
        let t = &self.tokens[index];
        if index > 0 && self.tokens[index - 1].raw == "." {
            return None;
        }
        let item = self.items().find(|i| i.name.kind == t.raw)?;
        if t.span != item.name.span
            && matches!(item.kind, ItemKind::Function(_))
            && self.tokens.get(index + 1)?.raw != "("
        {
            return None;
        }
        Some((item, t.span))
    }
    fn document_symbols(&self) -> Value {
        let mut results = Vec::new();
        let mut inherent_methods = BTreeMap::<String, Vec<Value>>::new();
        let declared_types: std::collections::BTreeSet<String> = self
            .items()
            .filter(|i| matches!(i.kind, ItemKind::Struct(_) | ItemKind::Enum(_)))
            .map(|i| i.name.kind.clone())
            .collect();
        for item in &self.module.items {
            if let ItemKind::Impl {
                interface: None,
                target,
                members,
            } = &item.kind
                && let TypeKind::Path(path, _) = &target.kind
            {
                let name = dotted(path);
                if declared_types.contains(&name) {
                    let children = inherent_methods.entry(name).or_default();
                    for m in members {
                        children.push(json!({
                            "name": m.name.kind,
                            "kind": 6,
                            "detail": signature(&self.src, &self.tokens, m),
                            "range": self.range(m.span),
                            "selectionRange": self.range(m.name.span),
                        }));
                    }
                }
            }
        }
        for i in &self.module.items {
            match &i.kind {
                ItemKind::Test(_) => continue,
                ItemKind::Impl {
                    interface,
                    target,
                    members,
                } => {
                    let target_name = match &target.kind {
                        TypeKind::Path(path, _) => dotted(path),
                        _ => continue,
                    };
                    if interface.is_none() && declared_types.contains(&target_name) {
                        continue;
                    }
                    let label = match interface {
                        Some(iface) => {
                            format!(
                                "impl {} for {target_name}",
                                &self.src.text[iface.span.start..iface.span.end]
                            )
                        }
                        None => format!("impl {target_name}"),
                    };
                    let label = i.attr("__derived").unwrap_or(&label);
                    let children: Vec<_> = members
                        .iter()
                        .map(|m| {
                            json!({
                                "name": m.name.kind,
                                "kind": 6,
                                "detail": signature(&self.src, &self.tokens, m),
                                "range": self.range(m.span),
                                "selectionRange": self.range(m.name.span),
                            })
                        })
                        .collect();
                    results.push(json!({
                        "name": label,
                        "kind": if interface.is_some() { 11 } else { 5 },
                        "detail": label,
                        "range": self.range(i.span),
                        "selectionRange": self.range(target.span),
                        "children": children,
                    }));
                }
                _ => {
                    let mut children = Vec::new();
                    match &i.kind {
                        ItemKind::Struct(fields) => {
                            for f in fields {
                                children.push(json!({
                                    "name": f.name.kind,
                                    "kind": 8,
                                    "detail": &self.src.text[f.ty.span.start..f.default.as_ref().map_or(f.ty.span.end,|e|e.span.end).max(f.ty.span.start)],
                                    "range": self.range(f.name.span.join(f.ty.span)),
                                    "selectionRange": self.range(f.name.span),
                                }));
                            }
                            if let Some(methods) = inherent_methods.remove(&i.name.kind) {
                                children.extend(methods);
                            }
                        }
                        ItemKind::Enum(variants) => {
                            for v in variants {
                                let end = v.fields.last().map_or(v.name.span.end, |t| t.span.end);
                                let mut detail = self.src.text[v.name.span.start..end].to_string();
                                if !v.fields.is_empty() {
                                    detail.push(')');
                                }
                                children.push(json!({
                                    "name": v.name.kind,
                                    "kind": 22,
                                    "detail": detail,
                                    "range": self.range(v.name.span.join(Span {
                                        file: v.name.span.file,
                                        start: v.name.span.start,
                                        end,
                                    })),
                                    "selectionRange": self.range(v.name.span),
                                }));
                            }
                            if let Some(methods) = inherent_methods.remove(&i.name.kind) {
                                children.extend(methods);
                            }
                        }
                        ItemKind::Trait(methods) => {
                            for m in methods {
                                let kind = if matches!(m.kind, ItemKind::Associated(_)) {
                                    7
                                } else {
                                    6
                                };
                                children.push(json!({
                                    "name": m.name.kind,
                                    "kind": kind,
                                    "detail": signature(&self.src, &self.tokens, m),
                                    "range": self.range(m.span),
                                    "selectionRange": self.range(m.name.span),
                                }));
                            }
                        }
                        _ => {}
                    }
                    let detail = signature(&self.src, &self.tokens, i);
                    let mut obj = json!({
                        "name": i.name.kind,
                        "kind": symbol_kind(&i.kind),
                        "detail": detail,
                        "range": self.range(i.span),
                        "selectionRange": self.range(i.name.span),
                    });
                    if !children.is_empty() {
                        obj["children"] = Value::Array(children);
                    }
                    results.push(obj);
                }
            }
        }
        Value::Array(results)
    }
    pub fn request(
        &self,
        method: &str,
        params: &Value,
        indexed: Option<(&CheckedUnit, usize)>,
        all_units: &[CheckedUnit],
    ) -> Result<Value, &'static str> {
        let active = indexed.or_else(|| self.checked.as_ref().map(|cu| (cu, 0)));
        match method {
            "textDocument/formatting" => {
                let Ok(text) = format_source(&self.src) else {
                    return Ok(json!([]));
                };
                if text == self.src.text {
                    return Ok(json!([]));
                }
                return Ok(
                    json!([{"range":self.range(self.src.span(0,self.src.text.len())),"newText":text}]),
                );
            }
            "textDocument/documentSymbol" => {
                return Ok(self.document_symbols());
            }
            "textDocument/completion" => {
                if let Some((cu, file)) = active
                    && let Some(dot_items) = cu.dot_completion(self, file, params)
                {
                    return Ok(Value::Array(dot_items));
                }
                // Keep top-level items first to preserve completion ordering contracts.
                let mut results: Vec<_> = self
                    .items()
                    .map(|i| {
                        let detail = signature(&self.src, &self.tokens, i);
                        json!({"label":i.name.kind,"kind":completion_kind(&i.kind),"detail":detail,"documentation":i.doc})
                    })
                    .collect();
                if let Some((cu, file)) = active
                    && let Some(pos) = params.get("position")
                    && let (Some(line), Some(character)) =
                        (pos["line"].as_u64(), pos["character"].as_u64())
                    && let Some(at) = self.src.offset(line as usize, character as usize)
                {
                    results.extend(cu.local_completions(file, at));
                }
                for pair in self.tokens.windows(2) {
                    if pair[0].raw == "macro" && pair[1].kind == Kind::Name {
                        results.push(json!({"label":format!("{}!",pair[1].raw),"kind":3,"detail":self.src.line_text(self.src.line(pair[0].span.start)).trim()}));
                    }
                }
                results.extend(lexer::KEYWORDS.iter().map(|k| json!({"label":k,"kind":14})));
                return Ok(Value::Array(results));
            }
            "textDocument/references" => {
                let Some((cu, file)) = active else {
                    return Ok(json!([]));
                };
                let slice: &[CheckedUnit] = if all_units.is_empty() {
                    std::slice::from_ref(cu)
                } else {
                    all_units
                };
                return Ok(Value::Array(index::references(
                    slice, cu, self, file, params,
                )));
            }
            "textDocument/definition" => {
                if let Some((cu, file)) = active
                    && let Some(loc) = cu.definition(self, file, params)
                {
                    return Ok(loc);
                }
            }
            "textDocument/hover" => {
                if let Some((cu, file)) = active
                    && let Some(info) = cu.hover(self, file, params)
                {
                    return Ok(info);
                }
            }
            _ => {}
        }
        let Some((item, span)) = self.locate(params) else {
            return Ok(Value::Null);
        };
        match method {
            "textDocument/definition" => {
                Ok(json!({"uri":self.src.path,"range":self.range(item.name.span)}))
            }
            "textDocument/hover" => {
                let sig = signature(&self.src, &self.tokens, item);
                let contents = format!("{sig}\n\n{}", item.doc);
                Ok(
                    json!({"range":self.range(span),"contents":{"kind":"plaintext","value":contents.trim()}}),
                )
            }
            _ => self.rename(item, span, method, params),
        }
    }
    fn rename(
        &self,
        item: &Item,
        span: Span,
        method: &str,
        params: &Value,
    ) -> Result<Value, &'static str> {
        let old = &item.name.kind;
        if item.public
            || old == "main"
            || !matches!(&item.kind,ItemKind::Function(f) if f.abi.is_none())
            || self
                .module
                .items
                .iter()
                .any(|i| matches!(i.kind, ItemKind::Import(_) | ItemKind::Test(_)))
            || self.problems.iter().any(|p| !p.warning())
        {
            return Err("rename requires a checked private function in a standalone file");
        }
        let mut sites = vec![];
        for (i, t) in self.tokens.iter().enumerate() {
            if t.kind != Kind::Name || t.raw != *old {
                continue;
            }
            if t.span != item.name.span
                && (self.tokens.get(i + 1).is_none_or(|next| next.raw != "(")
                    || (i > 0 && matches!(self.tokens[i - 1].raw.as_str(), "." | "fn" | "@")))
            {
                return Err("cannot disambiguate every use of this name");
            }
            sites.push(t.span);
        }
        if method.ends_with("prepareRename") {
            return Ok(self.range(span));
        }
        let name = params["newName"]
            .as_str()
            .ok_or("missing replacement name")?;
        if !lexer::valid_name(name) || name == "main" || self.tokens.iter().any(|t| t.raw == name) {
            return Err("choose an unused tep identifier");
        }
        let mut candidate = self.src.text.clone();
        for site in sites.iter().rev() {
            candidate.replace_range(site.start..site.end, name)
        }
        if Self::new("rename.tep", &candidate, 0)
            .problems
            .iter()
            .any(|d| !d.warning())
        {
            return Err("the renamed program would fail checking");
        }
        let edits: Vec<_> = sites
            .iter()
            .map(|s| json!({"range":self.range(*s),"newText":name}))
            .collect();
        Ok(json!({"changes":{(self.src.path.to_string_lossy()):edits}}))
    }
}
