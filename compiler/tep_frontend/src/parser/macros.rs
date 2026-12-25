//! File-local syntax templates. The parser validates captured fragments before
//! substitution. Fresh names cannot be spelled by source tokens.
use super::*;
use std::collections::BTreeMap;

struct Rule {
    selector: Option<Literal>,
    params: Vec<(Name, String)>,
    repeat: bool,
    expression: bool,
    body: Vec<Token>,
    site: Span,
}

fn error(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new("E0111", span, message)
}

impl Parser<'_> {
    fn rule(&mut self) -> DResult<(Name, Rule)> {
        let site = self.bump().span;
        let name = self.name()?;
        self.require("(")?;
        let selector = self.literal();
        if selector.is_some() && !self.at(")") {
            self.require(",")?;
        }
        let mut repeat = false;
        let mut names = std::collections::BTreeSet::new();
        let params = self.comma_list(")", |p| {
            if repeat {
                return Err(error(p.span(), "a repeated fragment must come last"));
            }
            repeat = p.eat("..");
            let n = p.name()?;
            if !names.insert(n.kind.clone()) {
                return Err(error(n.span, "duplicate macro parameter"));
            }
            p.require(":")?;
            let kind = p.bump();
            if !matches!(kind.raw.as_str(), "expr" | "ident" | "type" | "literal") {
                return Err(error(kind.span, "expected expr, ident, type or literal"));
            }
            Ok((n, kind.raw.clone()))
        })?;
        let expression = self.eat("=");
        if expression && repeat {
            return Err(error(
                site,
                "repetition requires a statement or declaration template",
            ));
        }
        if !expression {
            self.start_suite()?;
        }
        let mut body = vec![];
        let mut level = 0;
        while !self.is(Kind::Eof) {
            if level == 0
                && (if expression {
                    self.is(Kind::Nl)
                } else {
                    self.is(Kind::Dedent)
                })
            {
                break;
            }
            let t = self.bump();
            if matches!(t.raw.as_str(), "unsafe" | "import" | "extern" | "self")
                || t.kind == Kind::Format
            {
                return Err(error(
                    t.span,
                    "unsafe, extern, import, self and interpolated templates are not supported in macros",
                ));
            }
            match t.kind {
                Kind::Indent => level += 1,
                Kind::Dedent => level -= 1,
                _ => {}
            }
            body.push(t.clone());
        }
        if expression {
            self.nl()?;
        } else {
            self.end_suite()?;
        }
        if body.is_empty() {
            return Err(error(site, "empty macro template"));
        }
        Ok((
            name,
            Rule {
                selector,
                params,
                repeat,
                expression,
                body,
                site,
            },
        ))
    }
}

struct Expander<'a> {
    src: &'a Source,
    rules: BTreeMap<String, Vec<Rule>>,
    serial: usize,
    remaining: usize,
}

fn symbol(s: &str, span: Span) -> Token {
    Token {
        raw: s.into(),
        kind: Kind::Symbol,
        span,
        decoded: None,
    }
}

impl Expander<'_> {
    fn charge(&mut self, tokens: &[Token], span: Span) -> DResult<()> {
        for t in tokens {
            self.remaining = self
                .remaining
                .checked_sub(t.raw.len() + 64)
                .ok_or_else(|| error(span, "macro expansion size limit exceeded"))?;
        }
        Ok(())
    }

    fn expand(&mut self, input: &[Token], depth: usize) -> DResult<Vec<Token>> {
        let mut out = vec![];
        let mut i = 0;
        while i < input.len() {
            let t = &input[i];
            if t.kind != Kind::Name || !input.get(i + 1).is_some_and(|x| x.raw == "!") {
                out.push(t.clone());
                i += 1;
                continue;
            }
            if depth >= 32 {
                return Err(error(t.span, "macro expansion depth limit exceeded"));
            }
            if input.get(i + 2).is_none_or(|x| x.raw != "(") {
                return Err(error(t.span, "expected '(' after macro name and '!'"));
            }
            let mut start = i + 3;
            let mut end = start;
            let mut nesting = 0;
            let mut args = vec![];
            loop {
                let Some(token) = input.get(end) else {
                    return Err(error(t.span, "unclosed macro invocation"));
                };
                match token.raw.as_str() {
                    "(" | "[" | "{" => nesting += 1,
                    ")" | "," if nesting == 0 => {
                        if start < end {
                            args.push(self.expand(&input[start..end], depth + 1)?);
                        } else if token.raw == "," {
                            return Err(error(token.span, "missing macro argument"));
                        }
                        start = end + 1;
                        if token.raw == ")" {
                            break;
                        }
                    }
                    ")" | "]" | "}" => nesting -= 1,
                    _ => {}
                }
                end += 1;
            }
            let span = t.span.join(input[end].span);
            let Some(rules) = self.rules.remove(&t.raw) else {
                return Err(error(span, format!("unknown macro '{}'", t.raw)));
            };
            let literal = if let Some(arg) = args.first()
                && arg.len() == 1
            {
                let mut p = Parser {
                    src: self.src,
                    tokens: arg.iter().collect(),
                    pos: 0,
                    depth: 0,
                    errors: vec![],
                };
                p.literal()
            } else {
                None
            };
            let Some(rule) = rules
                .iter()
                .find(|rule| rule.selector.is_none() || rule.selector == literal)
            else {
                return Err(error(span, "no macro pattern matches this literal")
                    .label(rules[0].site, "first pattern"));
            };
            let skip = usize::from(rule.selector.is_some());
            let generated = self
                .render(rule, &args[skip..], span)
                .map_err(|e| e.label(rule.site, "macro defined here"))?;
            let expression = rule.expression;
            let site = rule.site;
            self.rules.insert(t.raw.clone(), rules);
            if !expression
                && (input.get(end + 1).is_none_or(|x| x.kind != Kind::Nl)
                    || (i > 0
                        && !matches!(input[i - 1].kind, Kind::Indent | Kind::Dedent | Kind::Nl)))
            {
                return Err(error(span, "a suite macro must occupy a whole line")
                    .label(site, "defined here"));
            }
            out.extend(
                self.expand(&generated, depth + 1)
                    .map_err(|e| e.label(site, format!("while expanding '{}!'", t.raw)))?,
            );
            i = end + 1 + usize::from(!expression);
        }
        Ok(out)
    }

    fn render(&mut self, rule: &Rule, args: &[Vec<Token>], span: Span) -> DResult<Vec<Token>> {
        let fixed = rule.params.len() - usize::from(rule.repeat);
        if args.len() < fixed || (!rule.repeat && args.len() != fixed) {
            return Err(error(
                span,
                format!(
                    "expected {fixed}{} macro arguments, found {}",
                    if rule.repeat { " or more" } else { "" },
                    args.len()
                ),
            ));
        }
        let eof = Token {
            kind: Kind::Eof,
            ..symbol("", span)
        };
        for (i, arg) in args.iter().enumerate() {
            let (name, kind) = &rule.params[i.min(fixed)];
            let mut p = Parser {
                src: self.src,
                tokens: arg.iter().chain([&eof]).collect(),
                pos: 0,
                errors: vec![],
                depth: 0,
            };
            let valid = match kind.as_str() {
                "expr" => p.expr().is_ok(),
                "ident" => p.name().is_ok(),
                "type" => p.ty().is_ok(),
                _ => p.literal().is_some(),
            };
            if !valid || !p.is(Kind::Eof) || !p.errors.is_empty() {
                return Err(error(
                    arg[0].span,
                    format!("expected {kind} fragment for '{}'", name.kind),
                ));
            }
        }
        let mut output = vec![];
        let count = if rule.repeat { args.len() - fixed } else { 1 };
        let slots: BTreeMap<_, _> = rule
            .params
            .iter()
            .enumerate()
            .map(|(i, (n, _))| (n.kind.as_str(), i))
            .collect();
        for r in 0..count {
            self.serial += 1;
            self.charge(&rule.body, span)?;
            if rule.expression {
                output.push(symbol("(", span));
            }
            for (j, t) in rule.body.iter().enumerate() {
                if let Some(&index) = slots.get(t.raw.as_str()) {
                    let arg = &args[if index == fixed { fixed + r } else { index }];
                    self.charge(arg, span)?;
                    let group = rule.params[index].1 == "expr";
                    if group {
                        output.push(symbol("(", span));
                    }
                    output.extend_from_slice(arg);
                    if group {
                        output.push(symbol(")", span));
                    }
                } else {
                    let mut token = t.clone();
                    token.span = span;
                    if t.kind == Kind::Name
                        && t.raw != "_"
                        && !(j > 0 && rule.body[j - 1].raw == ".")
                        && !rule.body.get(j + 1).is_some_and(|x| x.raw == "!")
                    {
                        token.raw = match t.raw.as_str() {
                            "assert" | "drop" => format!("core.mem.{}", t.raw),
                            "bool" | "char" | "str" | "usize" | "isize" | "i8" | "i16" | "i32"
                            | "i64" | "i128" | "u8" | "u16" | "u32" | "u64" | "u128" | "f32"
                            | "f64" => t.raw.clone(),
                            _ => format!("__macro{}_{}", self.serial, t.raw),
                        };
                    }
                    output.push(token);
                }
            }
            if rule.expression {
                output.push(symbol(")", span));
            }
        }
        Ok(output)
    }
}

pub(super) fn expand(src: &Source, tokens: &[Token]) -> DResult<Vec<Token>> {
    let mut p = Parser {
        src,
        tokens: tokens
            .iter()
            .filter(|t| !matches!(t.kind, Kind::Doc | Kind::Comment))
            .collect(),
        pos: 0,
        errors: vec![],
        depth: 0,
    };
    let mut e = Expander {
        src,
        rules: BTreeMap::new(),
        serial: 0,
        remaining: 8 * 1024 * 1024,
    };
    let mut input = vec![];
    let mut level = 0;
    while !p.is(Kind::Eof) {
        if level == 0
            && p.at("macro")
            && p.look(1).kind == Kind::Name
            && input
                .last()
                .is_none_or(|t: &Token| matches!(t.kind, Kind::Nl | Kind::Dedent))
        {
            let (name, rule) = p.rule()?;
            let rules = e.rules.entry(name.kind).or_default();
            if rules.len() >= 128 {
                return Err(error(name.span, "too many macro patterns"));
            }
            if let Some(first) = rules.iter().find(|r| {
                r.selector.is_none() || rule.selector.is_none() || r.selector == rule.selector
            }) {
                return Err(error(name.span, "overlapping macro patterns")
                    .label(first.site, "previous definition"));
            }
            rules.push(rule);
        } else {
            let t = p.bump();
            match t.kind {
                Kind::Indent => level += 1,
                Kind::Dedent => level -= 1,
                _ => {}
            }
            input.push(t.clone());
        }
    }
    if let Some(err) = p.errors.pop() {
        return Err(err);
    }
    input.push(p.token().clone());
    e.expand(&input, 0)
}

/// Render logical lines with explicit token boundaries, preserving literal spellings.
pub fn expanded_source(src: &Source, tokens: &[Token]) -> DResult<String> {
    let mut source = String::new();
    // Print valid source using a fresh, user-spellable prefix. Compiled tokens
    // retain reserved names so inspection cannot change their resolution.
    let used: std::collections::BTreeSet<_> = tokens
        .iter()
        .filter_map(|t| {
            t.raw
                .strip_prefix("_tep_macro")?
                .split_once('_')?
                .0
                .parse::<usize>()
                .ok()
        })
        .collect();
    let prefix = format!("_tep_macro{}_", (0..).find(|n| !used.contains(n)).unwrap());
    let mut depth = 0usize;
    let mut start = true;
    for t in expand(src, tokens)? {
        match t.kind {
            Kind::Indent => depth += 1,
            Kind::Dedent => depth = depth.saturating_sub(1),
            Kind::Nl => {
                source.push('\n');
                start = true;
            }
            Kind::Eof => {}
            _ => {
                if start {
                    source.push_str(&"    ".repeat(depth));
                    start = false;
                } else {
                    source.push(' ');
                }
                if let Some(suffix) = t.raw.strip_prefix("__macro") {
                    source.push_str(&prefix);
                    source.push_str(suffix);
                } else {
                    source.push_str(&t.raw);
                }
            }
        }
    }
    let rendered = Source::new(src.id, &src.path, &source);
    Ok(crate::format::format_source(&rendered).unwrap_or(source))
}
