//! Recursive descent with sibling-level recovery and a binding-power expression parser.
mod collection;
mod derive;
mod expr;
mod items;
mod macros;
pub use macros::{MacroOrigin, MacroScope, expanded_source, macro_imports};
mod spec;
mod stmt;

use crate::{DResult, Diagnostic, Source, Span, ast::*, lexer::*};

pub fn parse(src: &Source, tokens: &[Token]) -> (Module, Vec<Diagnostic>) {
    let expanded;
    let tokens = if tokens
        .iter()
        .any(|t| matches!(t.raw.as_str(), "macro" | "!"))
    {
        expanded = match macros::expand(src, tokens) {
            Ok((t, _, _)) => t,
            Err(e) => return (Module::default(), vec![e]),
        };
        &expanded
    } else {
        tokens
    };
    parse_expanded(src, tokens)
}

/// Package loaders record macro templates and provenance for later compiler
/// diagnostics and editor requests. The parser itself performs no file I/O.
pub fn parse_recording(src: &mut Source, tokens: &[Token]) -> (Module, Vec<Diagnostic>) {
    if !tokens
        .iter()
        .any(|t| matches!(t.raw.as_str(), "macro" | "!"))
    {
        return parse_expanded(src, tokens);
    }
    let (expanded, macros, origins) = match macros::expand(src, tokens) {
        Ok(parts) => parts,
        Err(e) => return (Module::default(), vec![e]),
    };
    src.macros = macros;
    src.origins = origins;
    parse_expanded(src, &expanded)
}

fn parse_expanded(src: &Source, tokens: &[Token]) -> (Module, Vec<Diagnostic>) {
    let _phase = crate::profile::scope("parse");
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
    let mut module = Module::default();
    let mut seen_decl = false;
    while !p.is(Kind::Eof) && p.errors.len() < 50 {
        let start = p.pos;
        match p.item(Context::Module) {
            Ok(item) => {
                if matches!(item.kind, ItemKind::Import(_)) {
                    if seen_decl {
                        p.errors.push(Diagnostic::new(
                            "E0103",
                            item.span,
                            "imports must precede declarations",
                        ));
                    }
                } else {
                    seen_decl = true
                }
                module.items.push(item)
            }
            Err(err) => {
                p.errors.push(err);
                p.recover(start, true);
            }
        }
    }
    if p.errors.is_empty() {
        derive::expand(&mut module, &mut p.errors);
    }
    (module, p.errors)
}

pub fn frontend(src: &Source) -> (Module, Vec<Diagnostic>) {
    let (t, errors) = lex(src);
    if errors.is_empty() {
        parse(src, &t)
    } else {
        (Module::default(), errors)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Context {
    Module,
    Impl,
    Trait,
}

struct Parser<'a> {
    src: &'a Source,
    tokens: Vec<&'a Token>,
    pos: usize,
    errors: Vec<Diagnostic>,
    depth: usize,
}
impl<'a> Parser<'a> {
    fn token(&self) -> &'a Token {
        self.tokens[self.pos]
    }
    fn look(&self, n: usize) -> &'a Token {
        self.tokens[(self.pos + n).min(self.tokens.len() - 1)]
    }
    fn span(&self) -> Span {
        self.token().span
    }
    fn since(&self, start: Span) -> Span {
        start.join(self.tokens[self.pos.saturating_sub(1)].span)
    }
    fn raw(&self) -> &'a str {
        &self.token().raw
    }
    fn is(&self, kind: Kind) -> bool {
        self.token().kind == kind
    }
    fn at(&self, s: &str) -> bool {
        self.raw() == s
    }
    fn bump(&mut self) -> &'a Token {
        let t = self.token();
        if t.kind != Kind::Eof {
            self.pos += 1;
        }
        t
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.at(s) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn expected(&self, msg: &str) -> Diagnostic {
        let got = match self.token().kind {
            Kind::Nl => "end of line".into(),
            Kind::Indent => "indentation".into(),
            Kind::Dedent => "end of block".into(),
            Kind::Eof => "end of file".into(),
            _ => format!("'{}'", self.raw()),
        };
        Diagnostic::new("E0103", self.span(), format!("expected {msg}, found {got}"))
    }
    fn require(&mut self, s: &str) -> DResult<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.expected(&format!("'{s}'")))
        }
    }
    fn take(&mut self, kind: Kind, what: &str) -> DResult<&'a Token> {
        if self.is(kind) {
            Ok(self.bump())
        } else {
            Err(self.expected(what))
        }
    }
    fn nl(&mut self) -> DResult<()> {
        self.take(Kind::Nl, "a newline")?;
        Ok(())
    }
    fn start_suite(&mut self) -> DResult<()> {
        if !self.eat(":") {
            let err = Diagnostic::new("E0102", self.span(), "missing ':' before an indented block")
                .help("end the header with ':'");
            if self.is(Kind::Nl) && self.look(1).kind == Kind::Indent {
                self.errors.push(err)
            } else {
                return Err(err);
            }
        }
        self.nl()?;
        self.take(Kind::Indent, "an indented block")?;
        Ok(())
    }
    fn end_suite(&mut self) -> DResult<()> {
        self.take(Kind::Dedent, "the end of a block")?;
        Ok(())
    }
    fn done(&self) -> bool {
        self.is(Kind::Dedent) || self.is(Kind::Eof)
    }
    fn name(&mut self) -> DResult<Name> {
        if self.at("_") {
            return Err(self.expected("a name other than the discard pattern"));
        }
        let t = self.take(Kind::Name, "a name")?;
        Ok(Name::new(t.raw.clone(), t.span))
    }
    fn path(&mut self) -> DResult<Path> {
        let mut path = vec![self.name()?];
        while self.eat(".") {
            path.push(self.name()?);
        }
        Ok(path)
    }
    fn comma_list<T>(
        &mut self,
        end: &str,
        mut f: impl FnMut(&mut Self) -> DResult<T>,
    ) -> DResult<Vec<T>> {
        let mut out = vec![];
        while !self.at(end) {
            out.push(f(self)?);
            if !self.eat(",") {
                break;
            }
        }
        self.require(end)?;
        Ok(out)
    }
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> DResult<T>) -> DResult<T> {
        if self.depth >= 80 {
            return Err(Diagnostic::new(
                "E0103",
                self.span(),
                "syntax nesting limit exceeded",
            ));
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }
    fn recover(&mut self, start: usize, top: bool) {
        if self.pos == start && !self.is(Kind::Eof) {
            self.bump();
        }
        while !self.is(Kind::Eof) && !self.is(Kind::Nl) && !self.is(Kind::Dedent) {
            self.bump();
        }
        if self.is(Kind::Nl) || (top && self.is(Kind::Dedent)) {
            self.bump();
        }
        if self.is(Kind::Indent) {
            let mut depth = 0;
            while !self.is(Kind::Eof) {
                match self.bump().kind {
                    Kind::Indent => depth += 1,
                    Kind::Dedent => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    fn doc(&self) -> String {
        let line = self.src.line(self.span().start);
        let mut lines = vec![];
        for i in (0..line).rev() {
            let Some(text) = self.src.line_text(i).trim_start().strip_prefix("##") else {
                break;
            };
            lines.push(text.trim_start())
        }
        lines.reverse();
        lines.join("\n")
    }
}
