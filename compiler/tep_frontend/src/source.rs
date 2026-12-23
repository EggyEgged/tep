use serde_json::{Value, json};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

pub type FileId = usize;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct Span {
    pub file: FileId,
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn join(self, other: Span) -> Self {
        debug_assert_eq!(self.file, other.file);
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
            ..self
        }
    }

    pub fn at_end(self) -> Self {
        Self {
            start: self.end,
            ..self
        }
    }
}

#[derive(Debug)]
pub struct Source {
    pub id: FileId,
    pub path: PathBuf,
    pub text: String,
    lines: Vec<usize>,
}

impl Source {
    pub fn new(id: FileId, path: impl AsRef<Path>, text: impl Into<String>) -> Self {
        let text = text.into();
        let lines = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(p, _)| p + 1))
            .collect();
        Self {
            id,
            path: path.as_ref().to_owned(),
            text,
            lines,
        }
    }

    pub fn span(&self, start: usize, end: usize) -> Span {
        Span {
            file: self.id,
            start,
            end,
        }
    }

    pub fn line(&self, pos: usize) -> usize {
        self.lines.partition_point(|&p| p <= pos) - 1
    }

    pub fn line_text(&self, line: usize) -> &str {
        let end = self.lines.get(line + 1).copied().unwrap_or(self.text.len());
        self.text[self.lines[line]..end]
            .trim_end_matches(['\r', '\n'])
            .trim_start_matches('\u{feff}')
    }

    fn prefix(&self, pos: usize) -> &str {
        let end = self.text.floor_char_boundary(pos.min(self.text.len()));
        self.text[self.lines[self.line(end)]..end].trim_start_matches('\u{feff}')
    }

    pub fn location(&self, pos: usize) -> (usize, usize) {
        (self.line(pos) + 1, self.prefix(pos).width() + 1)
    }

    pub fn utf16(&self, pos: usize) -> (usize, usize) {
        (self.line(pos), self.prefix(pos).encode_utf16().count())
    }

    pub fn offset(&self, line: usize, col: usize) -> Option<usize> {
        let mut pos = *self.lines.get(line)?;
        if pos == 0 && self.text.starts_with('\u{feff}') {
            pos += 3;
        }
        let mut count = 0;
        for c in self.line_text(line).chars() {
            if count == col {
                return Some(pos);
            }
            count += c.len_utf16();
            pos += c.len_utf8();
        }
        (count == col).then_some(pos)
    }
}

#[derive(Debug, Default)]
pub struct Sources(pub Vec<Source>);

impl Sources {
    pub fn add(&mut self, path: impl AsRef<Path>, text: impl Into<String>) -> FileId {
        let id = self.0.len();
        self.0.push(Source::new(id, path, text));
        id
    }

    /// Keep a lossy snapshot for displaying invalid input, never pass it to the lexer.
    pub fn add_bytes(
        &mut self,
        path: impl AsRef<Path>,
        bytes: Vec<u8>,
    ) -> Result<FileId, Diagnostic> {
        match String::from_utf8(bytes) {
            Ok(text) => Ok(self.add(path, text)),
            Err(err) => {
                let start = err.utf8_error().valid_up_to();
                let end = start
                    + err
                        .utf8_error()
                        .error_len()
                        .unwrap_or(err.as_bytes().len() - start);
                let file = self.add(path, String::from_utf8_lossy(err.as_bytes()));
                Err(Diagnostic::new(
                    "E0001",
                    Span { file, start, end },
                    "invalid UTF-8 in source",
                )
                .help("save this file as UTF-8"))
            }
        }
    }
}

impl std::ops::Index<FileId> for Sources {
    type Output = Source;
    fn index(&self, i: FileId) -> &Source {
        &self.0[i]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub span: Span,
    pub message: String,
    pub labels: Vec<(Span, String)>,
    pub help: Option<String>,
}

pub type DResult<T> = Result<T, Diagnostic>;
impl Diagnostic {
    pub fn new(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Self {
            code,
            span,
            message: message.into(),
            labels: vec![],
            help: None,
        }
    }
    pub fn unsupported(span: Span, feature: impl AsRef<str>) -> Self {
        Self::new(
            "E0900",
            span,
            format!("{} is not supported by this compiler yet", feature.as_ref()),
        )
    }
    pub fn label(mut self, span: Span, text: impl Into<String>) -> Self {
        self.labels.push((span, text.into()));
        self
    }
    pub fn help(mut self, text: impl Into<String>) -> Self {
        self.help = Some(text.into());
        self
    }
    pub fn warning(&self) -> bool {
        self.code.starts_with('W')
    }
    pub fn severity(&self) -> &'static str {
        if self.warning() { "warning" } else { "error" }
    }
    pub fn json(&self, sources: &Sources) -> Value {
        let range = |s: Span| json!({"file":sources[s.file].path,"start":s.start,"end":s.end});
        let labels: Vec<_> = self
            .labels
            .iter()
            .map(|(s, m)| json!({"span":range(*s),"message":m}))
            .collect();
        json!({"schema":1,"event":"diagnostic","severity":self.severity(),"code":self.code,
        "message":self.message,"primary":range(self.span),"labels":labels,"fixes":[],"help":self.help})
    }
    pub fn render(&self, sources: &Sources, color: bool) -> String {
        let head = if color {
            if self.warning() {
                "\x1b[1;33m"
            } else {
                "\x1b[1;31m"
            }
        } else {
            ""
        };
        let reset = if color { "\x1b[0m" } else { "" };
        let mut out = format!(
            "{head}{}[{}]{reset} {}\n",
            self.severity(),
            self.code,
            self.message
        );
        let mut excerpt = |s: Span, msg: &str, mark: &str| {
            let src = &sources[s.file];
            let (line, col) = src.location(s.start);
            let line_text = src.line_text(line - 1);
            let width = if src.line(s.end) == line - 1 {
                src.location(s.end).1.saturating_sub(col)
            } else {
                line_text.width().saturating_sub(col - 1)
            };
            let _ = writeln!(
                out,
                "  --> {}:{line}:{col}\n{line:>3} | {line_text}\n    | {}{head}{}{reset}{}",
                src.path.display(),
                " ".repeat(col - 1),
                mark.repeat(width.max(1)),
                msg
            );
        };
        excerpt(self.span, "", "^");
        for (s, msg) in &self.labels {
            excerpt(*s, &format!(" {msg}"), "-");
        }
        if let Some(help) = &self.help {
            let _ = writeln!(out, " help: {help}");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_bytes_and_editor_columns() {
        let s = Source::new(0, "test", "\u{feff}a😀\r\nλ");
        assert_eq!(s.location(3), (1, 1));
        assert_eq!(s.utf16(8), (0, 3));
        assert_eq!(s.offset(0, 3), Some(8));
        assert_eq!(s.offset(0, 2), None);
        assert_eq!(s.utf16(12), (1, 1));
    }
    #[test]
    fn invalid_encoding() {
        let mut db = Sources::default();
        let err = db.add_bytes("file", vec![b'a', 0xff]).unwrap_err();
        assert_eq!(err.json(&db)["primary"]["end"], 2);
        assert!(err.render(&db, false).contains("file:1:2"));
    }
}
