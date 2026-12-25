//! Conservative code actions. Refactorings run candidate source through the
//! same import, type and ownership checks as unsaved diagnostics.
use super::*;
use features::{offset, selection};
use index::{pretty_ty, uri_for_source};
use tep_frontend::{
    Kind, Span,
    ast::{ItemKind, TypeKind, dotted},
    lexer,
};

type Edits = BTreeMap<PathBuf, String>;

impl CheckedUnit {
    pub(super) fn edited(&self, changes: &Edits) -> Option<Self> {
        let root = &self.db.0.first()?.path;
        let mut overlays: BTreeMap<_, _> = self
            .db
            .0
            .iter()
            .filter(|s| !self.library_files.contains(&s.id))
            .map(|s| (s.path.clone(), s.text.clone()))
            .collect();
        overlays.extend(changes.clone());
        let graph = match &self.root {
            Some(dir) => Some(Graph::inspect(dir).ok()?),
            None => None,
        };
        let (mut unit, errors) = modules::snapshot(root, graph.as_ref(), true, &overlays).ok()?;
        if graph.is_none() {
            unit.config.executable = unit.module.items.iter().any(|i| i.name.kind == "main");
        }
        let checked =
            Self::from_snapshot(self.root.clone(), self.package_name.clone(), unit, errors);
        checked.program.as_ref()?;
        Some(checked)
    }
}

impl Document {
    pub(super) fn rename_symbols(
        &self,
        active: Option<(&CheckedUnit, usize)>,
        units: &[CheckedUnit],
        method: &str,
        params: &Value,
    ) -> Result<Value, &'static str> {
        let (cu, file) = active.ok_or("no checked code here")?;
        if cu.program.is_none() {
            return Err("fix errors before renaming");
        }
        let at = offset(&self.src, &params["position"]).ok_or("invalid position")?;
        let token = self
            .tokens
            .iter()
            .find(|t| t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&at))
            .ok_or("select an identifier")?;
        let old = &token.raw;
        if old == "main" {
            return Err("cannot rename the entry point");
        }
        let all = if cu.root.is_none() {
            std::slice::from_ref(cu)
        } else {
            units
        };
        let definition = cu
            .definition(self, file, params)
            .ok_or("cannot resolve declaration")?;
        let uri = self.src.path.to_string_lossy();
        let local = cu.local_binding(file, at, old);
        if let Some((_, _, is_arg)) = local {
            let (_, Some(body)) = cu.enclosing_body(file, at).ok_or("no body")? else {
                return Err("no body");
            };
            if is_arg
                || body
                    .locals
                    .iter()
                    .filter(|l| l.name.as_ref() == Some(old))
                    .count()
                    != 1
            {
                return Err("rename only supports unshadowed local declarations");
            }
        } else if !cu.items.iter().any(|item| {
            let span = item.name.span;
            !cu.library_files.contains(&span.file)
                && matches!(&item.kind,ItemKind::Function(f) if f.abi.is_none())
                && definition["uri"] == uri_for_source(&cu.db[span.file], &uri)
                && definition["range"] == index::utf16_range(&cu.db[span.file], span)
        }) {
            return Err("select a local variable or a tep function");
        }

        let sites = index::references(all, cu, self, file, params);
        if !sites.contains(&definition) {
            return Err("could not resolve all rename sites");
        }
        if method.ends_with("prepareRename") {
            return Ok(self.range(token.span));
        }
        let name = params["newName"]
            .as_str()
            .ok_or("missing replacement name")?;
        if !lexer::valid_name(name) || name == "main" {
            return Err("choose a valid tep identifier");
        }
        let mut changes = BTreeMap::<String, Vec<Value>>::new();
        for site in sites {
            let key = site["uri"].as_str().ok_or("missing source URI")?;
            changes
                .entry(key.into())
                .or_default()
                .push(json!({"range":site["range"],"newText":name}));
        }
        let mut overlays = Edits::new();
        for (key, edits) in &changes {
            let src = all
                .iter()
                .flat_map(|unit| unit.db.0.iter())
                .find(|s| uri_for_source(s, &uri) == *key)
                .ok_or("missing source")?;
            if cu.root.is_some()
                && !all.iter().filter_map(|unit| unit.root.as_ref()).any(|r| {
                    src.path.starts_with(r.join("src")) || src.path.starts_with(r.join("tests"))
                })
            {
                return Err("cannot rename symbols outside workspace members");
            }
            if lex(src).0.iter().any(|t| t.raw == name) {
                return Err("choose an unused identifier");
            }
            let mut candidate = src.text.clone();
            for edit in edits.iter().rev() {
                let span = selection(src, &edit["range"]).ok_or("invalid edit range")?;
                if candidate.get(span.start..span.end) != Some(old) {
                    return Err("ambiguous rename sites");
                }
                candidate.replace_range(span.start..span.end, name);
            }
            overlays.insert(src.path.clone(), candidate);
        }
        for unit in all {
            if unit.db.0.iter().any(|s| overlays.contains_key(&s.path))
                && unit.edited(&overlays).is_none()
            {
                return Err("renamed program would fail checking");
            }
        }
        Ok(json!({"changes":changes}))
    }

    fn action(&self, title: &str, kind: &str, edits: Vec<Value>) -> Value {
        json!({"title":title,"kind":kind,"edit":{"changes":{(self.src.path.to_string_lossy()):edits}}})
    }

    fn edit(&self, span: Span, text: &str) -> Value {
        json!({"range":self.range(span),"newText":text})
    }

    fn whole_lines(&self, first: usize, last: usize) -> Span {
        self.src.span(
            self.src.offset(first, 0).unwrap_or(0),
            self.src.offset(last + 1, 0).unwrap_or(self.src.text.len()),
        )
    }

    fn import_actions(&self, out: &mut Vec<Value>) {
        let unused = crate::doc::unused_imports(&self.src);
        let mut sorted = vec![];
        let mut removed = vec![];
        let mut lines: Vec<usize> = vec![];
        for i in &self.module.items {
            if !matches!(&i.kind, ItemKind::Import(_))
                || i.public
                || !i.attrs.is_empty()
                || !i.doc.is_empty()
            {
                continue;
            }
            let line = self.src.line(i.name.span.start);
            let raw = self.src.line_text(line);
            if raw.contains('#') || !raw.starts_with("import ") {
                continue;
            }
            if unused.iter().any(|d| d.span == i.name.span) {
                removed.push(self.edit(self.whole_lines(line, line), ""));
            }
            if let Some(&last) = lines.last()
                && line != last + 1
            {
                self.sort_group(&lines, &mut sorted);
                lines.clear();
            }
            lines.push(line);
        }
        self.sort_group(&lines, &mut sorted);
        if !sorted.is_empty() {
            out.push(self.action("Organize imports", "source.organizeImports", sorted));
        }
        if !removed.is_empty() {
            out.push(self.action(
                "Remove unused imports",
                "source.removeUnusedImports",
                removed,
            ));
        }
    }

    fn sort_group(&self, lines: &[usize], edits: &mut Vec<Value>) {
        let mut text: Vec<_> = lines.iter().map(|&l| self.src.line_text(l)).collect();
        text.sort_unstable();
        for (&line, new) in lines.iter().zip(text) {
            let old = self.src.line_text(line);
            if old != new
                && let Some(start) = self.src.offset(line, 0)
            {
                edits.push(self.edit(self.src.span(start, start + old.len()), new));
            }
        }
    }

    pub(super) fn actions(&self, active: Option<(&CheckedUnit, usize)>, params: &Value) -> Value {
        let mut out = vec![];
        self.import_actions(&mut out);
        if let Some(range) = selection(&self.src, &params["range"]) {
            let line = self.src.line(range.start);
            if let Some((cu, file)) = active {
                for d in &cu.errors {
                    if d.span.file != file || self.src.line(d.span.start) != line {
                        continue;
                    }
                    if d.code == "E0320"
                        && let Some(witness) = d
                            .message
                            .strip_prefix("missing case '")
                            .and_then(|s| s.split_once("' for "))
                            .map(|(s, _)| s)
                        && let Some((_, last)) = self.blocks().into_iter().find(|&(s, _)| s == line)
                    {
                        let raw = self.src.line_text(line);
                        let width = raw.len() - raw.trim_start().len() + 4;
                        let at =
                            self.whole_lines(last, last).start + self.src.line_text(last).len();
                        let text = format!(
                            "\n{0}case {witness}:\n{0}    panic(\"unhandled case\")",
                            " ".repeat(width)
                        );
                        out.push(self.action(
                            &format!("Add missing case {witness}"),
                            "quickfix",
                            vec![self.edit(self.src.span(at, at), &text)],
                        ));
                    }
                    if d.code == "E0402" {
                        let start = d.span.start;
                        if let Some(id) = self
                            .tokens
                            .iter()
                            .find(|t| t.span.start == start && t.kind == Kind::Name)
                            && let Some(pair) = self.tokens.windows(2).rev().find(|p| {
                                p[1].raw == id.raw && p[1].span.start < start && p[0].raw == "let"
                            })
                        {
                            let mut candidate = self.src.text.clone();
                            candidate.replace_range(pair[0].span.start..pair[0].span.end, "var");
                            if cu
                                .edited(&Edits::from([(cu.db[file].path.clone(), candidate)]))
                                .is_some()
                            {
                                out.push(self.action(
                                    "Make binding mutable",
                                    "quickfix",
                                    vec![self.edit(pair[0].span, "var")],
                                ));
                            }
                        }
                    }
                }
                if cu.program.is_some() {
                    self.extract(cu, file, range, &mut out);
                    self.inline(cu, file, range, &mut out);
                }
            }
            self.implement_trait(line, &mut out);
            if let Some(t) = self.tokens.iter().find(|t| {
                t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&range.start)
            }) {
                for c in self.imports(active) {
                    if c["label"] == t.raw {
                        out.push(self.action(
                            c["detail"].as_str().unwrap_or("Import"),
                            "quickfix",
                            vec![c["additionalTextEdits"][0].clone()],
                        ));
                    }
                }
            }
        }
        if let Some(only) = params["context"]["only"].as_array() {
            out.retain(|a| {
                only.iter()
                    .filter_map(Value::as_str)
                    .any(|k| a["kind"].as_str().is_some_and(|v| v.starts_with(k)))
            });
        }
        Value::Array(out)
    }

    fn implement_trait(&self, line: usize, out: &mut Vec<Value>) {
        for item in &self.module.items {
            let ItemKind::Impl {
                interface: Some(interface),
                members,
                ..
            } = &item.kind
            else {
                continue;
            };
            if self.src.line(item.span.start) != line || item.attr("__derived").is_some() {
                continue;
            }
            let TypeKind::Path(path, args) = &interface.kind else {
                continue;
            };
            if !args.is_empty() {
                continue;
            }
            let Some(trait_item) = self
                .module
                .items
                .iter()
                .find(|i| i.name.kind == dotted(path))
            else {
                continue;
            };
            let ItemKind::Trait(methods) = &trait_item.kind else {
                continue;
            };
            let mut insert = String::new();
            for m in methods {
                if members.iter().any(|x| x.name.kind == m.name.kind)
                    || !matches!(&m.kind,ItemKind::Function(f) if f.body.is_none())
                {
                    continue;
                }
                let sig = crate::doc::signature(&self.src, &self.tokens, m);
                insert.push_str(&format!(
                    "\n    {sig}:\n        panic(\"implement {}\")",
                    m.name.kind
                ));
            }
            if !insert.is_empty() {
                let at = self.whole_lines(line, line).start + self.src.line_text(line).len();
                out.push(self.action(
                    "Implement missing trait methods",
                    "quickfix",
                    vec![self.edit(self.src.span(at, at), &insert)],
                ));
            }
        }
    }

    fn extract(&self, cu: &CheckedUnit, file: usize, range: Span, out: &mut Vec<Value>) {
        if range.start == range.end || self.src.line(range.start) != self.src.line(range.end) {
            return;
        }
        let start = self
            .whole_lines(self.src.line(range.start), self.src.line(range.start))
            .start;
        let before = &self.src.text[start..range.start];
        let indent = &before[..before.len() - before.trim_start().len()];
        if indent.is_empty()
            || !(before.trim() == "return"
                || before.trim() == "print("
                || before.trim_end().ends_with('='))
        {
            return;
        }
        let expr = &self.src.text[range.start..range.end];
        let (tokens, errors) = lex(&tep_frontend::Source::new(0, "", expr));
        if !errors.is_empty()
            || tokens
                .iter()
                .any(|t| matches!(t.kind, Kind::Comment | Kind::Doc | Kind::Format))
        {
            return;
        }
        let fresh = |prefix: &str| {
            (0..)
                .map(|i| {
                    if i == 0 {
                        prefix.into()
                    } else {
                        format!("{prefix}{i}")
                    }
                })
                .find(|name| !self.tokens.iter().any(|t| t.raw == *name))
                .unwrap()
        };
        let variable = fresh("extracted");
        let insert = format!("let {variable} = {expr}\n{indent}");
        let mut candidate = self.src.text.clone();
        candidate.replace_range(range.start..range.end, &variable);
        let pos = start + indent.len();
        candidate.insert_str(pos, &insert);
        let path = cu.db[file].path.clone();
        let Some(checked) = cu.edited(&Edits::from([(path.clone(), candidate)])) else {
            return;
        };
        out.push(self.action(
            "Extract variable",
            "refactor.extract.variable",
            vec![
                self.edit(self.src.span(pos, pos), &insert),
                self.edit(range, &variable),
            ],
        ));
        let Some(fid) = checked.file_for_path(&path) else {
            return;
        };
        let Some((ty, _, _)) = checked.local_binding(fid, pos + 4, &variable) else {
            return;
        };
        let mut args = BTreeMap::new();
        for t in tokens {
            if t.kind == Kind::Name
                && let Some((arg, _, _)) = cu.local_binding(file, range.start, &t.raw)
            {
                args.insert(t.raw, pretty_ty(&arg));
            }
        }
        let helper = fresh("extracted_fn");
        let declarations = args
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", ");
        let names = args.keys().cloned().collect::<Vec<_>>().join(", ");
        let call = format!("{helper}({names})");
        let function = format!(
            "\n\nfn {helper}({declarations}) -> {}:\n    return {expr}\n",
            pretty_ty(&ty)
        );
        let mut candidate = self.src.text.clone();
        candidate.replace_range(range.start..range.end, &call);
        let end = self.src.text.len();
        candidate.push_str(&function);
        if cu.edited(&Edits::from([(path, candidate)])).is_some() {
            out.push(self.action(
                "Extract function",
                "refactor.extract.function",
                vec![
                    self.edit(range, &call),
                    self.edit(self.src.span(end, end), &function),
                ],
            ));
        }
    }

    fn inline(&self, cu: &CheckedUnit, file: usize, range: Span, out: &mut Vec<Value>) {
        // Restrict substitution to immutable scalar literals, so moving the
        // initializer cannot repeat an effect or extend the life of a loan.
        let Some(t) = self
            .tokens
            .iter()
            .find(|t| t.kind == Kind::Name && (t.span.start..=t.span.end).contains(&range.start))
        else {
            return;
        };
        let Some((_, decl, false)) = cu.local_binding(file, range.start, &t.raw) else {
            return;
        };
        let Some(p) = self.tokens.windows(5).find(|p| {
            p[1].span.start == decl.start
                && p[0].raw == "let"
                && p[2].raw == "="
                && p[4].kind == Kind::Nl
        }) else {
            return;
        };
        if !matches!(p[3].kind, Kind::Integer | Kind::Float | Kind::Char)
            && !matches!(p[3].raw.as_str(), "true" | "false")
        {
            return;
        }
        let Some((_, Some(body))) = cu.enclosing_body(file, range.start) else {
            return;
        };
        if body
            .locals
            .iter()
            .filter(|l| l.name.as_ref() == Some(&t.raw))
            .count()
            != 1
        {
            return;
        }
        let line = self.src.line(decl.start);
        let remove = self.whole_lines(line, line);
        let mut edits = vec![self.edit(remove, "")];
        let mut candidate = self.src.text.clone();
        let mut refs = index::references(
            std::slice::from_ref(cu),
            cu,
            self,
            file,
            &json!({"position":self.range(t.span)["start"],"context":{"includeDeclaration":false}}),
        );
        for site in refs.drain(..).rev() {
            let Some(span) = selection(&self.src, &site["range"]) else {
                return;
            };
            if span.start < remove.end {
                return;
            }
            candidate.replace_range(span.start..span.end, &p[3].raw);
            edits.push(self.edit(span, &p[3].raw));
        }
        if edits.len() < 2 {
            return;
        }
        candidate.replace_range(remove.start..remove.end, "");
        if cu
            .edited(&Edits::from([(cu.db[file].path.clone(), candidate)]))
            .is_some()
        {
            out.push(self.action("Inline variable", "refactor.inline", edits));
        }
    }
}
