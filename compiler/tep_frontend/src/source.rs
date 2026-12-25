use serde_json::{Value, json};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

pub type FileId = usize;

#[derive(
    serde::Serialize,
    serde::Deserialize,
    Debug,
    Clone,
    Copy,
    Default,
    Eq,
    PartialEq,
    Hash,
    Ord,
    PartialOrd,
)]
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
    pub macros: crate::parser::MacroScope,
    pub origins: Vec<crate::parser::MacroOrigin>,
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
            macros: Default::default(),
            origins: Vec::new(),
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
    /// Keep provenance outside AST spans, which remain valid byte offsets in
    /// the caller. Argument errors retain their narrower source locations.
    pub fn with_origins(&self, sources: &Sources) -> Self {
        let mut diagnostic = self.clone();
        if let Some(source) = sources.0.get(self.span.file) {
            for origin in source
                .origins
                .iter()
                .filter(|o| o.call.start <= self.span.start && self.span.end <= o.call.end)
                .take(32)
            {
                if !diagnostic
                    .labels
                    .iter()
                    .any(|(s, _)| *s == origin.definition)
                {
                    diagnostic.labels.push((
                        origin.definition,
                        format!("in expansion of '{}!' defined here", origin.name),
                    ));
                }
            }
        }
        diagnostic
    }
    pub fn json(&self, sources: &Sources) -> Value {
        self.with_origins(sources).json_with_labels(sources)
    }
    fn json_with_labels(&self, sources: &Sources) -> Value {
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
        self.with_origins(sources)
            .render_with_labels(sources, color)
    }
    fn render_with_labels(&self, sources: &Sources, color: bool) -> String {
        let head = if color {
            if self.warning() {
                "\x1b[1;33m"
            } else {
                "\x1b[1;31m"
            }
        } else {
            ""
        };
        let dim = if color { "\x1b[36m" } else { "" };
        let reset = if color { "\x1b[0m" } else { "" };
        let mut out = format!(
            "{head}{}[{}]{reset} {}\n",
            self.severity(),
            self.code,
            self.message
        );
        let max_line = std::iter::once(self.span)
            .chain(self.labels.iter().map(|(s, _)| *s))
            .map(|s| {
                let src = &sources[s.file];
                let end = s.end.max(s.start).min(src.text.len());
                src.line(end) + 1
            })
            .max()
            .unwrap_or(1);
        let gutter = max_line.to_string().len().max(3);
        let pad = " ".repeat(gutter);

        let render_span = |out: &mut String, s: Span, msg: &str, mark: &str, show_header: bool| {
            let src = &sources[s.file];
            let start = s.start.min(src.text.len());
            let raw_end = s.end.max(start).min(src.text.len());
            let (start_line, col) = src.location(start);
            let line_idx = start_line - 1;
            let line_text = src.line_text(line_idx);
            if show_header {
                let _ = writeln!(
                    out,
                    "{pad} {dim}-->{reset} {}:{start_line}:{col}",
                    src.path.display()
                );
            }
            let end_idx = src.line(raw_end);
            // Avoid printing a trailing empty line if raw_end lands at col 1 of the next line.
            let effective_end_idx =
                if end_idx > line_idx && src.lines.get(end_idx).copied() == Some(raw_end) {
                    end_idx - 1
                } else {
                    end_idx
                };
            if effective_end_idx == line_idx {
                let end_col = src.location(raw_end).1;
                let width = end_col.saturating_sub(col).max(1);
                let _ = writeln!(
                    out,
                    "{start_line:>gutter$} | {line_text}\n{pad} | {}{head}{}{reset}{}",
                    " ".repeat(col - 1),
                    mark.repeat(width),
                    msg
                );
            } else {
                let first_width = line_text.width().saturating_sub(col - 1).max(1);
                let _ = writeln!(
                    out,
                    "{start_line:>gutter$} | {line_text}\n{pad} | {}{head}{}{reset}",
                    " ".repeat(col - 1),
                    mark.repeat(first_width),
                );
                if effective_end_idx > line_idx + 1 {
                    let _ = writeln!(out, "{pad} | ...");
                }
                let end_line = effective_end_idx + 1;
                let end_text = src.line_text(effective_end_idx);
                let end_width = if end_idx == effective_end_idx {
                    src.location(raw_end).1.saturating_sub(1)
                } else {
                    end_text.width()
                }
                .max(1);
                let _ = writeln!(
                    out,
                    "{end_line:>gutter$} | {end_text}\n{pad} | {head}{}{reset}{}",
                    mark.repeat(end_width),
                    msg
                );
            }
        };

        render_span(&mut out, self.span, "", "^", true);

        // Group secondary labels by file, keeping the primary file first and
        // preserving first-seen order for other files.
        let mut file_order: Vec<FileId> = Vec::new();
        for &(s, _) in &self.labels {
            if !file_order.contains(&s.file) {
                file_order.push(s.file);
            }
        }
        if let Some(pos) = file_order.iter().position(|&f| f == self.span.file) {
            file_order.remove(pos);
            file_order.insert(0, self.span.file);
        }
        for file in file_order {
            let mut group: Vec<(Span, &str)> = self
                .labels
                .iter()
                .filter(|(s, _)| s.file == file)
                .map(|(s, m)| (*s, m.as_str()))
                .collect();
            group.sort_by_key(|(s, _)| (s.start, s.end));
            let same_as_primary = file == self.span.file;
            for (idx, (s, msg)) in group.into_iter().enumerate() {
                let show_header = !same_as_primary && idx == 0;
                if show_header {
                    let _ = writeln!(out, "{pad} |");
                }
                render_span(&mut out, s, &format!(" {msg}"), "-", show_header);
            }
        }
        if let Some(help) = &self.help {
            let _ = writeln!(out, " help: {help}");
        }
        out
    }
}

/// Return the closest candidate identifier for a typo, or `None` if no match is close enough.
pub fn suggest_name<'a>(
    target: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    if target.is_empty() {
        return None;
    }
    let max_dist = match target.chars().count() {
        0..=2 => 1,
        3..=5 => 2,
        n => (n / 3).max(2),
    };
    let mut best: Option<(&'a str, usize)> = None;
    for candidate in candidates {
        if candidate == target {
            return None;
        }
        if candidate.is_empty() {
            continue;
        }
        let dist = damerau_levenshtein(target, candidate);
        if dist == 0 || dist > max_dist {
            continue;
        }
        match best {
            Some((prev, prev_dist))
                if dist > prev_dist || (dist == prev_dist && candidate >= prev) => {}
            _ => best = Some((candidate, dist)),
        }
    }
    best.map(|(name, _)| name)
}

fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let m = a.len();
    let n = b.len();
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate().take(m + 1) {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut val = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                val = val.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = val;
        }
    }
    dp[m][n]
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
    #[test]
    fn dynamic_gutter_and_grouped_labels_and_multiline() {
        let mut text = String::new();
        for i in 1..=1005 {
            let _ = writeln!(text, "let v{i} = {i}");
        }
        let mut db = Sources::default();
        let a = db.add("a.tep", text);
        let b = db.add("b.tep", "fn helper():\n    pass\n");
        let start = db[a].offset(1002, 4).unwrap();
        let end = db[a].offset(1004, 8).unwrap();
        let l1 = db[a].offset(0, 4).unwrap();
        let d = Diagnostic::new("E0301", db[a].span(start, end), "mismatch")
            .label(db[a].span(l1, l1 + 2), "first")
            .label(db[b].span(3, 9), "in other file")
            .label(db[a].span(start, start + 2), "same file");
        let rendered = d.render(&db, false);
        assert!(rendered.contains("1003 | "), "{rendered}");
        assert!(rendered.contains("1005 | "), "{rendered}");
        assert!(rendered.contains("     | ..."), "{rendered}");
        assert_eq!(rendered.matches("--> a.tep").count(), 1, "{rendered}");
        assert_eq!(rendered.matches("--> b.tep").count(), 1, "{rendered}");
    }
    #[test]
    fn suggest_closest_name() {
        let names = ["println", "print", "format", "length", "counter"];
        assert_eq!(suggest_name("prnt", names), Some("print"));
        assert_eq!(suggest_name("cuonter", names), Some("counter"));
        assert_eq!(suggest_name("print", names), None);
        assert_eq!(suggest_name("completely_unrelated", names), None);
        assert_eq!(suggest_name("", names), None);
    }
}
