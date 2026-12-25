//! Presentation requests on an immutable compiler snapshot. Offsets inside
//! a snapshot are UTF-8 byte positions. Only the protocol uses UTF-16.
use super::*;
use index::{dotted_chain_at, pretty_ty, unmangle, uri_for_source, utf16_range};
use tep_frontend::{
    Kind, Source, Span,
    ast::{Item, ItemKind, TypeKind, dotted},
};

pub(super) const TYPES: &[&str] = &[
    "namespace",
    "type",
    "struct",
    "enum",
    "interface",
    "function",
    "method",
    "property",
    "parameter",
    "variable",
    "macro",
    "typeParameter",
    "enumMember",
];

pub(super) fn offset(source: &Source, position: &Value) -> Option<usize> {
    source.offset(
        position["line"].as_u64()? as usize,
        position["character"].as_u64()? as usize,
    )
}

pub(super) fn selection(source: &Source, range: &Value) -> Option<Span> {
    let start = offset(source, &range["start"])?;
    let end = offset(source, &range["end"])?;
    (start <= end).then_some(source.span(start, end))
}

fn kind(item: &Item) -> usize {
    match item.kind {
        ItemKind::Import(_) => 0,
        ItemKind::Struct(_) => 2,
        ItemKind::Enum(_) => 3,
        ItemKind::Trait(_) => 4,
        ItemKind::Function(_) => 5,
        ItemKind::Constant(..) => 9,
        _ => 1,
    }
}

fn declarations(item: &Item, types: &mut BTreeMap<Span, usize>, member: bool) {
    if !matches!(item.kind, ItemKind::Impl { .. } | ItemKind::Test(_)) {
        types.insert(item.name.span, if member { 6 } else { kind(item) });
    }
    types.extend(item.params.iter().map(|p| (p.name.span, 11)));
    match &item.kind {
        ItemKind::Impl { members, .. } | ItemKind::Trait(members) => {
            for m in members {
                declarations(m, types, true);
            }
        }
        ItemKind::Function(f) => types.extend(f.args.iter().map(|(n, _)| (n.span, 8))),
        ItemKind::Struct(fields) => types.extend(fields.iter().map(|f| (f.name.span, 7))),
        ItemKind::Enum(variants) => types.extend(variants.iter().map(|v| (v.name.span, 12))),
        _ => {}
    }
}

impl Document {
    /// Apply a batch atomically. Each change addresses the previous one's
    /// result. Reject invalid ranges, including split surrogate pairs.
    pub(super) fn apply_changes(&self, changes: &Value) -> Option<String> {
        let mut contents = self.src.text.clone();
        for change in changes.as_array()? {
            let text = change["text"].as_str()?;
            if let Some(range) = change.get("range") {
                let mut scratch = Source::new(0, "", contents);
                let span = selection(&scratch, range)?;
                scratch.text.replace_range(span.start..span.end, text);
                contents = scratch.text;
            } else {
                contents = text.to_owned();
            }
            if contents.len() > 16 * 1024 * 1024 {
                return None;
            }
        }
        Some(contents)
    }

    pub(super) fn semantic_tokens(&self, active: Option<(&CheckedUnit, usize)>) -> Value {
        let mut declarations_by_span = BTreeMap::new();
        for i in &self.module.items {
            declarations(i, &mut declarations_by_span, false);
        }
        let mut last = (0, 0);
        let mut data = Vec::new();
        for (i, t) in self.tokens.iter().enumerate() {
            if t.kind != Kind::Name {
                continue;
            }
            let prev = i
                .checked_sub(1)
                .map(|n| self.tokens[n].raw.as_str())
                .unwrap_or("");
            let next = self.tokens.get(i + 1).map(|t| t.raw.as_str()).unwrap_or("");
            let declared = declarations_by_span.get(&t.span);
            let (kind, decl) = if let Some(&k) = declared {
                (k, 1)
            } else if prev == "macro" {
                (10, 1)
            } else if next == "!" {
                (10, 0)
            } else if matches!(prev, "let" | "var") {
                (9, 1)
            } else if prev == "." {
                (if next == "(" { 6 } else { 7 }, 0)
            } else if let Some((cu, file)) = active
                && let Some((_, _, arg)) = cu.local_binding(file, t.span.start, &t.raw)
            {
                (if arg { 8 } else { 9 }, 0)
            } else if let Some((cu, file)) = active
                && let Some(item) = cu.find_item_by_key(&cu.canonical(file, &t.raw))
            {
                (kind(item), 0)
            } else if next == "(" {
                (5, 0)
            } else if tep_compiler::types::Ty::primitive(&t.raw).is_some() {
                (1, 0)
            } else {
                continue;
            };
            let (line, column) = self.src.utf16(t.span.start);
            data.extend([
                line - last.0,
                if line == last.0 {
                    column - last.1
                } else {
                    column
                },
                t.raw.len(),
                kind,
                decl,
            ]);
            last = (line, column);
        }
        json!({"data":data})
    }

    pub(super) fn inlay_hints(
        &self,
        active: Option<(&CheckedUnit, usize)>,
        params: &Value,
    ) -> Value {
        let Some((cu, file)) = active else {
            return json!([]);
        };
        let range = selection(&self.src, &params["range"])
            .unwrap_or_else(|| self.src.span(0, self.src.text.len()));
        let mut hints = vec![];
        for trio in self.tokens.windows(3) {
            if matches!(trio[0].raw.as_str(), "let" | "var")
                && trio[2].raw == "="
                && (range.start..=range.end).contains(&trio[1].span.end)
                && let Some((ty, span, _)) =
                    cu.local_binding(file, trio[1].span.start, &trio[1].raw)
                && span.start == trio[1].span.start
            {
                hints.push(json!({"position":self.range(trio[1].span)["end"],"kind":1,"label":format!(": {}",pretty_ty(&ty))}));
            }
        }
        Value::Array(hints)
    }

    pub(super) fn signature_help(
        &self,
        active: Option<(&CheckedUnit, usize)>,
        params: &Value,
    ) -> Option<Value> {
        let at = offset(&self.src, &params["position"])?;
        let mut depth = 0usize;
        let mut argument = 0;
        let mut cursor = self.tokens.partition_point(|t| t.span.start < at);
        loop {
            cursor = cursor.checked_sub(1)?;
            match self.tokens[cursor].raw.as_str() {
                ")" | "]" | "}" => depth += 1,
                "(" if depth == 0 => break,
                "(" | "[" | "{" => depth = depth.checked_sub(1)?,
                "," if depth == 0 => argument += 1,
                _ => {}
            }
        }
        let i = cursor.checked_sub(1)?;
        let parts = dotted_chain_at(&self.tokens, i);
        let name = parts.last()?;
        let found = active.and_then(|(cu, file)| {
            let item = cu
                .find_item_by_key(&cu.canonical(file, &parts.join(".")))
                .or_else(|| {
                    let ty = cu.resolve_chain_ty(file, at, &parts[..parts.len() - 1])?;
                    cu.find_item_by_key(&cu.find_method_key(&ty, name)?)
                })?;
            Some((item, cu.item_source_sig(item)))
        });
        let (item, label) = found.or_else(|| {
            let item = self.module.items.iter().find(|it| it.name.kind == *name)?;
            Some((
                item,
                crate::doc::signature(&self.src, &self.tokens, item).to_owned(),
            ))
        })?;
        let ItemKind::Function(func) = &item.kind else {
            return None;
        };
        let params: Vec<_> = func
            .args
            .iter()
            .filter(|(n, _)| n.kind != "self")
            .map(|(n, _)| json!({"label":n.kind}))
            .collect();
        Some(
            json!({"signatures":[{"label":label,"documentation": item.doc,"parameters":params}],
                    "activeSignature":0,"activeParameter":argument.min(params.len().saturating_sub(1))}),
        )
    }

    // Lexer indentation includes nested scopes while ignoring colons
    // and indentation inside strings, comments, and continuation lines.
    pub(super) fn blocks(&self) -> Vec<(usize, usize)> {
        let mut ranges = vec![];
        let mut starts = vec![];
        let mut line = 0;
        for t in &self.tokens {
            match t.kind {
                Kind::Indent => starts.push(line),
                Kind::Dedent => {
                    if let Some(start) = starts.pop()
                        && start < line
                    {
                        ranges.push((start, line));
                    }
                }
                Kind::Nl | Kind::Eof => {}
                _ => line = self.src.line(t.span.end),
            }
        }
        ranges
    }

    pub(super) fn folds(&self) -> Value {
        let mut ranges = self.blocks();
        ranges.sort_unstable();
        Value::Array(
            ranges
                .into_iter()
                .map(|(start, end)| json!({"startLine":start,"endLine":end}))
                .collect(),
        )
    }

    pub(super) fn selection_ranges(&self, params: &Value) -> Value {
        let blocks = self.blocks();
        let mut ranges = vec![];
        for pos in params["positions"].as_array().into_iter().flatten() {
            let Some(at) = offset(&self.src, pos) else {
                return Value::Null;
            };
            let line = self.src.line(at);
            let mut spans = vec![self.src.span(0, self.src.text.len())];
            let lines = |s, e| {
                self.src.span(
                    self.src.offset(s, 0).unwrap_or(0),
                    self.src.offset(e, 0).unwrap_or(0) + self.src.line_text(e).len(),
                )
            };
            spans.extend(
                blocks
                    .iter()
                    .rev()
                    .filter(|(s, e)| (*s..=*e).contains(&line))
                    .map(|&(s, e)| lines(s, e)),
            );
            spans.push(lines(line, line));
            if let Some(t) = self.tokens.iter().find(|t| {
                t.span.start <= at
                    && at < t.span.end
                    && self.src.line(t.span.start) == self.src.line(t.span.end)
            }) {
                spans.push(t.span);
            }
            spans.dedup();
            let mut result = Value::Null;
            for s in spans {
                let mut next = json!({"range":self.range(s)});
                if !result.is_null() {
                    next["parent"] = result;
                }
                result = next;
            }
            ranges.push(result);
        }
        Value::Array(ranges)
    }

    pub(super) fn implementations(
        &self,
        active: Option<(&CheckedUnit, usize)>,
        units: &[CheckedUnit],
        params: &Value,
    ) -> Value {
        let Some((active, file)) = active else {
            return json!([]);
        };
        let Some(target) = active.definition(self, file, params) else {
            return json!([]);
        };
        let all = if active.root.is_some() {
            units
        } else {
            std::slice::from_ref(active)
        };
        let mut seen = BTreeSet::new();
        let mut locations = vec![];
        let fallback = self.src.path.to_string_lossy();
        for cu in all {
            for item in &cu.items {
                let ItemKind::Impl {
                    interface,
                    target: receiver,
                    ..
                } = &item.kind
                else {
                    continue;
                };
                let file = item.span.file;
                let matches = interface.iter().chain(std::iter::once(receiver)).any(|ty| {
                    let TypeKind::Path(path, _) = &ty.kind else {
                        return false;
                    };
                    let Some(decl) = cu.find_item_by_key(&cu.canonical(file, &dotted(path))) else {
                        return false;
                    };
                    let src = &cu.db[decl.name.span.file];
                    target["uri"] == uri_for_source(src, &fallback)
                        && target["range"] == utf16_range(src, decl.name.span)
                });
                if !matches {
                    continue;
                }
                let src = &cu.db[file];
                let uri = uri_for_source(src, &fallback);
                if seen.insert((uri.clone(), item.span.start)) {
                    locations.push(json!({"uri":uri,"range":utf16_range(src,receiver.span)}));
                }
            }
        }
        Value::Array(locations)
    }

    /// A dangling dot is not a valid expression. Replace only the line
    /// under construction in a throwaway snapshot; diagnostics always
    /// refer to the original buffer. The synthetic statement never runs.
    pub(super) fn recover_dot(
        &self,
        active: Option<(&CheckedUnit, usize)>,
        params: &Value,
    ) -> Option<Vec<Value>> {
        let at = offset(&self.src, &params["position"])?;
        let before =
            self.src.text[..at].trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
        if !before.ends_with('.') {
            return None;
        }
        let line = self.src.line(at);
        let raw = self.src.line_text(line);
        let pos = self.src.offset(line, 0)?;
        let indent = raw.len() - raw.trim_start().len();
        if indent == 0 {
            return None;
        }
        let mut text = self.src.text.clone();
        let probe = format!("panic(\"{}\")", " ".repeat(raw.len() - indent));
        text.replace_range(pos + indent..pos + raw.len(), &probe);
        let repaired;
        let empty;
        let (cu, file) = if let Some((unit, file)) = active {
            repaired = unit.edited(&BTreeMap::from([(unit.db[file].path.clone(), text)]))?;
            let file = repaired.file_for_path(&unit.db[file].path)?;
            (&repaired, file)
        } else {
            empty = Document::new(&self.src.path.to_string_lossy(), &text, self.version);
            (empty.checked.as_ref()?, 0)
        };
        cu.dot_completion(self, file, params)
    }

    pub(super) fn imports(&self, active: Option<(&CheckedUnit, usize)>) -> Vec<Value> {
        let mut modules: BTreeSet<String> = [
            "std.io",
            "std.fs",
            "std.env",
            "std.time",
            "std.path",
            "std.process",
            "std.json",
            "std.csv",
            "std.codec",
            "std.math",
            "std.random",
            "std.http",
            "std.net",
            "std.tls",
            "std.dynamic",
            "std.thread",
            "std.sync",
            "std.channel",
            "std.task",
            "std.par",
            "std.memory",
            "std.ffi",
            "core.buffer",
            "core.reflect",
            "core.mmio",
            "core.simd",
            "alloc.collections.HashMap",
            "alloc.collections.HashSet",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        if let Some((cu, _)) = active {
            modules.extend(cu.dependencies.iter().cloned());
        }
        let start = self.src.span(0, 0);
        modules.into_iter().filter_map(|path| {
            let name=path.rsplit('.').next()?;
            if self.module.items.iter().any(|i|unmangle(&i.name.kind)==name) {return None;}
            Some(json!({"label":name,"kind":9,"detail":format!("import {path}"),
                "additionalTextEdits":[{"range":self.range(start),"newText":format!("import {path}\n")}]}))
        }).collect()
    }
}
