use super::*;
use crate::doc::signature;
use tep_frontend::{
    Kind, Source, Span, Token,
    ast::{Item, ItemKind, Module},
    format::format_source,
    lexer,
};

pub(super) struct Document {
    pub version: i64,
    pub(super) src: Source,
    tokens: Vec<Token>,
    module: Module,
    problems: Vec<Diagnostic>,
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
        if problems.is_empty() && local {
            let executable = module
                .items
                .iter()
                .any(|i| i.name.kind == "main" && matches!(i.kind, ItemKind::Function(_)));
            let overlays = BTreeMap::from([(src.path.clone(), src.text.clone())]);
            if let Ok((mut unit, errors)) = modules::snapshot(&src.path, None, false, &overlays) {
                unit.config.executable = executable;
                problems = if errors.is_empty() {
                    match check(unit.module, unit.config) {
                        Ok(p) => p.warnings,
                        Err(errors) => errors,
                    }
                } else {
                    errors
                };
                problems.retain(|d| d.span.file == 0);
            }
        }
        Self {
            src,
            tokens,
            module,
            problems,
            version,
        }
    }
    fn range(&self, s: Span) -> Value {
        let pos = |i| {
            let (line, character) = self.src.utf16(i);
            json!({"line":line,"character":character})
        };
        json!({"start":pos(s.start),"end":pos(s.end)})
    }
    pub fn diagnostics(&self) -> Value {
        self.render(&self.problems)
    }
    pub fn render(&self, problems: &[Diagnostic]) -> Value {
        Value::Array(problems.iter().map(|d|{
            let mut text=d.message.clone();
            if let Some(hint)=&d.help {text.push('\n');text.push_str(hint)}
            let related:Vec<_>=d.labels.iter().filter(|(s,_)| s.file == d.span.file).map(|(s,label)|json!({"location":{"uri":self.src.path,"range":self.range(*s)},"message":label})).collect();
            json!({"range":self.range(d.span),"code":d.code,"source":"tep","severity":if d.warning(){2}else{1},"message":text,"relatedInformation":related})
        }).collect())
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
    pub fn request(&self, method: &str, params: &Value) -> Result<Value, &'static str> {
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
            "textDocument/documentSymbol" | "textDocument/completion" => {
                let completion = method.ends_with("completion");
                let mut results:Vec<_>=self.items().map(|i|{
                    let (symbol,kind)=match &i.kind {
                        ItemKind::Function(_)=>(12,3),ItemKind::Struct(_)=>(23,22),ItemKind::Enum(_)=>(10,13),
                        ItemKind::Constant(..)=>(14,21),ItemKind::Trait(_)=>(11,8),ItemKind::Import(_)=>(2,9),_=>(5,7)
                    };
                    let detail=signature(&self.src,&self.tokens,i);
                    if completion {json!({"label":i.name.kind,"kind":kind,"detail":detail,"documentation":i.doc})}
                    else {json!({"name":i.name.kind,"kind":symbol,"detail":detail,"range":self.range(i.span),"selectionRange":self.range(i.name.span)})}
                }).collect();
                if completion {
                    results.extend(lexer::KEYWORDS.iter().map(|k| json!({"label":k,"kind":14})))
                }
                return Ok(Value::Array(results));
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
