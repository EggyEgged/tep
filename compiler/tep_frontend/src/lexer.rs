use crate::{Diagnostic, Source, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Name,
    Keyword,
    Life,
    Integer,
    Float,
    Char,
    Text,
    Format,
    Symbol,
    Comment,
    Doc,
    Nl,
    Indent,
    Dedent,
    Eof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
    pub raw: String,
    pub decoded: Option<String>,
}

impl Token {
    pub fn value(&self) -> &str {
        self.decoded.as_deref().unwrap_or(&self.raw)
    }
}

// One list for completion and for the compiler-generated string dispatch.
macro_rules! keywords {
    ($($word:literal),+ $(,)?) => {
        pub const KEYWORDS: &[&str] = &[$($word),+];
        fn keyword(s: &str) -> bool { matches!(s, $($word)|+) }
    }
}
keywords!(
    "and", "as", "async", "await", "break", "case", "const", "continue", "dyn", "elif", "else",
    "enum", "extern", "false", "fn", "for", "if", "impl", "import", "in", "let", "match", "move",
    "mut", "or", "not", "pass", "pub", "return", "self", "struct", "test", "trait", "true", "type",
    "unsafe", "var", "while",
);

pub fn name_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
pub fn name_part(c: u8) -> bool {
    name_start(c) || c.is_ascii_digit()
}
pub fn valid_name(s: &str) -> bool {
    s.as_bytes().first().is_some_and(|c| name_start(*c))
        && s.bytes().all(name_part)
        && !s.starts_with("__")
        && s != "_"
        && !keyword(s)
}

pub fn lex(src: &Source) -> (Vec<Token>, Vec<Diagnostic>) {
    let _phase = crate::profile::scope("lex");
    crate::profile::count("source_bytes", src.text.len() as u64);
    Lexer {
        src,
        bytes: src.text.as_bytes(),
        i: 0,
        tokens: Vec::with_capacity((src.text.len() / 4).min(16_384)),
        errors: vec![],
        indents: vec![0],
        groups: vec![],
        logical: false,
    }
    .run()
}

struct Lexer<'a> {
    src: &'a Source,
    bytes: &'a [u8],
    i: usize,
    tokens: Vec<Token>,
    errors: Vec<Diagnostic>,
    indents: Vec<usize>,
    groups: Vec<(u8, Span)>,
    logical: bool,
}

impl Lexer<'_> {
    fn byte(&self) -> u8 {
        self.peek(0)
    }
    fn peek(&self, off: usize) -> u8 {
        self.bytes.get(self.i + off).copied().unwrap_or(0)
    }
    fn rest(&self) -> &str {
        &self.src.text[self.i..]
    }
    fn push(&mut self, k: Kind, start: usize, decoded: Option<String>) {
        self.tokens.push(Token {
            kind: k,
            span: self.src.span(start, self.i),
            raw: self.src.text[start..self.i].to_owned(),
            decoded,
        })
    }
    fn emit(&mut self, k: Kind, start: usize) {
        self.push(k, start, None)
    }
    fn error(&mut self, start: usize, message: impl Into<String>) {
        self.errors.push(Diagnostic::new(
            "E0100",
            self.src.span(start, self.i),
            message,
        ))
    }

    fn run(mut self) -> (Vec<Token>, Vec<Diagnostic>) {
        if self.src.text.starts_with('\u{feff}') {
            self.i = 3;
        }
        for (pos, c) in self.bytes.iter().enumerate() {
            if *c == 0 || (*c == b'\r' && self.bytes.get(pos + 1) != Some(&b'\n')) {
                self.errors.push(Diagnostic::new(
                    "E0001",
                    self.src.span(pos, pos + 1),
                    if *c == 0 {
                        "embedded NUL byte in source"
                    } else {
                        "isolated carriage return in source"
                    },
                ));
                if self.errors.len() >= 32 {
                    break;
                }
            }
        }
        while self.i < self.bytes.len() && self.errors.len() < 64 {
            let start = self.i;
            while self.byte() == b' ' {
                self.i += 1;
            }
            if self.i == self.bytes.len() {
                break;
            }
            let t = self.i;
            match self.byte() {
                b'\t' => {
                    self.i += 1;
                    self.error(
                        t,
                        "use spaces instead of tabs outside comments and literals",
                    );
                    continue;
                }
                b'#' => {
                    let doc = self.peek(1) == b'#';
                    while self.i < self.bytes.len() && !matches!(self.byte(), b'\n' | b'\r') {
                        self.i += 1;
                    }
                    self.emit(if doc { Kind::Doc } else { Kind::Comment }, t);
                    continue;
                }
                b'\r' | b'\n' => {
                    if self.byte() == b'\r' && self.peek(1) == b'\n' {
                        self.i += 1;
                    }
                    self.i += 1;
                    if self.logical && self.groups.is_empty() {
                        self.emit(Kind::Nl, t);
                        self.logical = false;
                    }
                    continue;
                }
                _ => {}
            }
            if !self.logical && self.groups.is_empty() {
                self.layout(t - start);
            }
            self.logical = true;
            match self.byte() {
                b'r' | b'f' if self.peek(1) == b'"' => {
                    self.i += 1;
                    self.literal(
                        t,
                        if self.bytes[t] == b'f' {
                            Kind::Format
                        } else {
                            Kind::Text
                        },
                    )
                }
                b'"' => self.literal(t, Kind::Text),
                b'\'' => {
                    if name_start(self.peek(1)) {
                        let mut end = t + 1;
                        while self.bytes.get(end).is_some_and(|c| name_part(*c)) {
                            end += 1;
                        }
                        if self.bytes.get(end) != Some(&b'\'') {
                            self.i = end;
                            if self.src.text[t + 1..end].starts_with("__") {
                                self.error(t, "reserved lifetime name")
                            }
                            self.emit(Kind::Life, t);
                            continue;
                        }
                    }
                    self.literal(t, Kind::Char)
                }
                b'0'..=b'9' => self.number(),
                c if name_start(c) => {
                    while name_part(self.byte()) {
                        self.i += 1;
                    }
                    let word = &self.src.text[t..self.i];
                    if word.starts_with("__") {
                        self.error(t, "names starting with '__' are reserved")
                    }
                    self.emit(
                        if keyword(word) {
                            Kind::Keyword
                        } else {
                            Kind::Name
                        },
                        t,
                    )
                }
                _ => self.symbol(),
            }
        }
        for (_, span) in &self.groups {
            self.errors.push(
                Diagnostic::new(
                    "E0102",
                    self.src.span(self.i, self.i),
                    "missing closing delimiter",
                )
                .label(*span, "opened here"),
            );
        }
        if self.logical {
            self.emit(Kind::Nl, self.i)
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            self.emit(Kind::Dedent, self.i)
        }
        self.emit(Kind::Eof, self.i);
        crate::profile::count("tokens", self.tokens.len() as u64);
        (self.tokens, self.errors)
    }
    fn layout(&mut self, n: usize) {
        let prev = self.indents[self.indents.len() - 1];
        if n > prev {
            if self.indents.len() > 128 {
                self.error(self.i, "too many nested indentation levels");
                return;
            }
            self.indents.push(n);
            self.emit(Kind::Indent, self.i)
        } else if n < prev {
            while self.indents.last().is_some_and(|p| *p > n) {
                self.indents.pop();
                self.emit(Kind::Dedent, self.i)
            }
            if self.indents.last() != Some(&n) {
                self.errors.push(
                    Diagnostic::new(
                        "E0101",
                        self.src.span(self.i, self.i),
                        format!("inconsistent indentation at column {}", n + 1),
                    )
                    .help(format!(
                        "dedent to an established width in {:?}",
                        self.indents
                    )),
                )
            }
        }
    }
    fn symbol(&mut self) {
        let t = self.i;
        let c = self.byte();
        // Longest match, before single-character group bookkeeping.
        let width = match (c, self.peek(1)) {
            (b'<', b'<') | (b'>', b'>') | (b'.', b'.') => 2 + usize::from(self.peek(2) == b'='),
            (b'-', b'>')
            | (
                b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^',
                b'=',
            ) => 2,
            _ => 0,
        };
        if width > 0 {
            self.i += width;
        } else if b"()[]{},:;.@?=+-*/%&|^~!<>".contains(&c) {
            self.i += 1;
            match c {
                b'(' | b'[' | b'{' => {
                    self.groups.push((c, self.src.span(t, self.i)));
                    if self.groups.len() > 128 {
                        self.error(t, "delimiter nesting limit exceeded")
                    }
                }
                b')' | b']' | b'}' => match self.groups.pop() {
                    Some((b'(', _)) if c == b')' => {}
                    Some((b'[', _)) if c == b']' => {}
                    Some((b'{', _)) if c == b'}' => {}
                    opening => {
                        let mut err = Diagnostic::new(
                            "E0102",
                            self.src.span(t, self.i),
                            "mismatched closing delimiter",
                        );
                        if let Some((_, s)) = opening {
                            err = err.label(s, "opened here");
                        }
                        self.errors.push(err)
                    }
                },
                _ => {}
            }
        } else {
            let ch = self.rest().chars().next().expect("character at cursor");
            self.i += ch.len_utf8();
            self.error(t, format!("unexpected character {ch:?}"));
            return;
        }
        self.emit(Kind::Symbol, t)
    }
    fn digits(&mut self, base: u32) -> bool {
        let mut digit = false;
        let mut valid = true;
        while (self.byte() as char).is_digit(base) || self.byte() == b'_' {
            if self.byte() == b'_' {
                valid &= digit;
                digit = false;
            } else {
                digit = true;
            }
            self.i += 1;
        }
        digit && valid
    }
    fn number(&mut self) {
        let t = self.i;
        let base = match (self.byte(), self.peek(1)) {
            (b'0', b'x') => 16,
            (b'0', b'o') => 8,
            (b'0', b'b') => 2,
            _ => 10,
        };
        if base != 10 {
            self.i += 2;
        }
        let mut valid = self.digits(base);
        let mut k = Kind::Integer;
        if base == 10 {
            if self.byte() == b'.' && self.peek(1).is_ascii_digit() {
                self.i += 1;
                k = Kind::Float;
                valid &= self.digits(10);
            }
            if matches!(self.byte(), b'e' | b'E') {
                self.i += 1;
                k = Kind::Float;
                if matches!(self.byte(), b'+' | b'-') {
                    self.i += 1;
                }
                valid &= self.digits(10);
            }
        }
        if name_part(self.byte()) {
            valid = false;
            while name_part(self.byte()) {
                self.i += 1;
            }
        }
        if !valid {
            self.error(
                t,
                "malformed number, check the base, digit separators and suffix",
            );
        }
        self.emit(k, t);
    }
    fn literal(&mut self, t: usize, k: Kind) {
        let quote = self.byte();
        let raw = self.bytes[t] == b'r';
        let multi = quote == b'"' && self.peek(1) == quote && self.peek(2) == quote;
        let width = if multi { 3 } else { 1 };
        self.i += width;
        let mut result = String::new();
        let mut closed = false;
        while self.i < self.bytes.len() && (multi || !matches!(self.byte(), b'\r' | b'\n')) {
            let s = self.i;
            if self.byte() == quote && (!multi || (self.peek(1) == quote && self.peek(2) == quote))
            {
                self.i += width;
                closed = true;
                break;
            }
            if multi && self.byte() == b'\r' && self.peek(1) == b'\n' {
                self.i += 2;
                result.push('\n');
                continue;
            }
            if !raw && self.byte() == b'\\' {
                self.i += 1;
                if self.i == self.bytes.len() || matches!(self.byte(), b'\r' | b'\n') {
                    break;
                }
                let esc = self.rest().chars().next().unwrap();
                self.i += esc.len_utf8();
                let ch = match esc {
                    '\\' | '"' | '\'' => Some(esc),
                    'n' => Some('\n'),
                    'r' => Some('\r'),
                    't' => Some('\t'),
                    '0' => Some('\0'),
                    'u' if self.byte() == b'{' => {
                        self.i += 1;
                        let begin = self.i;
                        while self.byte().is_ascii_hexdigit() {
                            self.i += 1;
                        }
                        let hex = &self.src.text[begin..self.i];
                        if self.byte() == b'}' && hex.len() <= 6 {
                            self.i += 1;
                            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(ch) = ch {
                    if k == Kind::Format && matches!(ch, '{' | '}') {
                        result.push(ch);
                    }
                    result.push(ch)
                } else {
                    self.error(s, "invalid escape or Unicode scalar")
                }
            } else {
                let c = self.rest().chars().next().unwrap();
                self.i += c.len_utf8();
                result.push(c)
            }
        }
        if !closed {
            self.error(t, "unterminated literal")
        }
        if k == Kind::Char && result.chars().count() != 1 {
            self.error(t, "a character must contain exactly one Unicode scalar")
        }
        if k == Kind::Format && format_parts(&result).is_none() {
            self.error(
                t,
                "invalid format field, use {expr} or double literal braces",
            )
        }
        self.push(k, t, Some(result));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatPart {
    Text(String),
    Expr(String, usize),
}

pub fn format_parts(value: &str) -> Option<Vec<FormatPart>> {
    let mut chars = value.char_indices().peekable();
    let mut text = String::new();
    let mut parts = vec![];
    while let Some((idx, c)) = chars.next() {
        match c {
            '{' | '}' if chars.peek().is_some_and(|(_, next)| *next == c) => {
                chars.next();
                text.push(c)
            }
            '}' => return None,
            '{' => {
                if !text.is_empty() {
                    parts.push(FormatPart::Text(std::mem::take(&mut text)))
                }
                let expr_start = idx + 1;
                let mut depth = 1usize;
                let mut quote: Option<char> = None;
                let mut escaped = false;
                let mut expr_end = None;
                for (pos, ch) in chars.by_ref() {
                    if let Some(q) = quote {
                        if escaped {
                            escaped = false;
                        } else if ch == '\\' {
                            escaped = true;
                        } else if ch == q {
                            quote = None;
                        }
                        continue;
                    }
                    match ch {
                        '"' | '\'' => {
                            // Distinguish char literals from lifetimes ('a).
                            if ch == '\'' {
                                let after = &value[pos + 1..];
                                let mut it = after.chars();
                                let first = it.next();
                                if first.is_some_and(|x| x.is_ascii_alphabetic() || x == '_')
                                    && it.find(|x| !x.is_ascii_alphanumeric() && *x != '_')
                                        != Some('\'')
                                {
                                    continue;
                                }
                            }
                            quote = Some(ch);
                        }
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                expr_end = Some(pos);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let end = expr_end?;
                let raw = &value[expr_start..end];
                if raw.trim().is_empty() {
                    return None;
                }
                let lead = raw.len() - raw.trim_start().len();
                parts.push(FormatPart::Expr(raw.trim().to_owned(), expr_start + lead));
            }
            _ => text.push(c),
        }
    }
    if !text.is_empty() {
        parts.push(FormatPart::Text(text))
    }
    Some(parts)
}
