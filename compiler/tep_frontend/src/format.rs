//! Conservative token formatter. Re-lex and compare layout before offering an edit.
use crate::{Diagnostic, Kind, Source, Span, Token, lex, parse};
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthStr;

pub fn format_source(src: &Source) -> Result<String, Vec<Diagnostic>> {
    format_with_width(src, 96)
}

pub fn format_with_width(src: &Source, width: usize) -> Result<String, Vec<Diagnostic>> {
    let (tokens, errors) = lex(src);
    if !errors.is_empty() {
        return Err(errors);
    }
    let (module, errors) = parse(src, &tokens);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut definitions = BTreeMap::new();
    let mut prev_import = false;
    for (i, item) in module.items.iter().enumerate() {
        let import = matches!(item.kind, crate::ast::ItemKind::Import(_));
        let mut line = src.line(item.span.start);
        while line > 0 && src.line_text(line - 1).trim_start().starts_with("##") {
            line -= 1
        }
        if i > 0 && !(prev_import && import) {
            definitions.insert(line, true);
        }
        prev_import = import;
    }
    let mut lines: BTreeMap<usize, Vec<&Token>> = BTreeMap::new();
    let mut levels = BTreeMap::new();
    let mut level = 0usize;
    for t in &tokens {
        match t.kind {
            Kind::Indent => level += 1,
            Kind::Dedent => level = level.saturating_sub(1),
            Kind::Eof | Kind::Nl => {}
            _ => {
                let line = src.line(t.span.start);
                // A multiline literal and its trailing punctuation are one logical row.
                let line = if let Some((&row, last)) = lines.last_key_value()
                    && src.line(last.last().unwrap().span.end) == line
                {
                    row
                } else {
                    line
                };
                lines.entry(line).or_default().push(t);
                if !matches!(t.kind, Kind::Comment | Kind::Doc) {
                    levels.insert(line, level);
                }
            }
        }
    }
    let mut output = String::new();
    let mut last = None;
    let mut depth = 0usize;
    for (line, ts) in lines {
        if let Some(prev) = last
            && (line > prev + 1 || definitions.contains_key(&line))
        {
            output.push('\n')
        }
        last = Some(src.line(ts.last().unwrap().span.end));
        let base = levels.get(&line).copied().unwrap_or_else(|| {
            let raw = src.line_text(line);
            if raw.starts_with('#') {
                return 0;
            }
            let next = levels.range(line..).next().map(|(_, n)| *n).unwrap_or(0);
            // A method's docs belong to the following declaration even when
            // the lexer has not yet emitted the previous body's dedent.
            if ts[0].kind == Kind::Doc {
                return next;
            }
            let prev = levels
                .range(..line)
                .next_back()
                .map(|(_, n)| *n)
                .unwrap_or(0);
            next.max(prev)
        });
        let closing = matches!(ts[0].raw.as_str(), ")" | "]" | "}");
        let indent = base + depth.saturating_sub(usize::from(closing));
        let mut result = "    ".repeat(indent);
        let mut prefix = false;
        let mut closure = false;
        let mut breaks = vec![];
        for (i, t) in ts.iter().enumerate() {
            let s = t.raw.as_str();
            if matches!(t.kind, Kind::Comment | Kind::Doc) {
                if i > 0 {
                    result.push_str("  ")
                }
                result.push_str(s);
                break;
            }
            let prev = if i > 0 { ts[i - 1].raw.as_str() } else { "" };
            let unary = matches!(s, "-" | "*" | "&" | "~" | "!")
                && (i == 0 || prefix || is_prefix_context(prev));
            let bar = s == "|" && (closure || i == 0 || is_prefix_context(prev) || prev == "move");
            let start_bar = bar && !closure;
            if bar {
                closure = !closure
            }
            let spaced = if i > 0
                && ((s == ".." && prev == ",")
                    || (s == "." && matches!(prev, "return" | "=" | ","))
                    || (s == "?"
                        && ts.get(i + 1).is_some_and(|t| t.raw == "?")
                        && ts.get(i + 2).is_some_and(|t| {
                            matches!(
                                t.kind,
                                Kind::Name | Kind::Integer | Kind::Text | Kind::Float
                            )
                        }))) {
                true
            } else if i == 0
                || matches!(
                    s,
                    "," | ";" | ":" | "." | "?" | ")" | "]" | "}" | ".." | "..="
                )
                || matches!(prev, "(" | "[" | "{" | "." | ".." | "..=")
                || prev == "@" && i == 1
                || prev == "?" && i >= 2 && ts[i - 2].raw == "."
                || s == "!" && ts[i - 1].kind == Kind::Name
                || prefix
                || bar && !start_bar
                || depth > 0 && (s == "=" || prev == "=")
            {
                false
            } else if matches!(s, "(" | "[") {
                is_prefix_context(prev)
                    || matches!(
                        prev,
                        "if" | "elif"
                            | "while"
                            | "match"
                            | "case"
                            | "not"
                            | "await"
                            | "mut"
                            | "let"
                            | "var"
                            | "dyn"
                            | "unsafe"
                    )
                    || ts[i - 1].kind == Kind::Life
            } else {
                true
            };
            if spaced {
                result.push(' ')
            }
            result.push_str(s);
            match s {
                "(" | "[" | "{" => {
                    depth += 1;
                    if depth == 1 {
                        breaks.push((result.len(), base + 1));
                    }
                }
                ")" | "]" | "}" => {
                    if depth == 1 {
                        breaks.push((result.len() - 1, base));
                    }
                    depth -= 1
                }
                "," if depth == 1 && !closure => breaks.push((result.len(), base + 1)),
                _ => {}
            }
            prefix = unary || start_bar;
        }
        if result.width() > width
            && !result.contains('\n')
            && depth == 0
            && breaks.len() > 2
            && ts
                .iter()
                .all(|t| !matches!(t.kind, Kind::Comment | Kind::Doc))
        {
            let mut start = 0;
            for (pos, indent) in breaks {
                if pos == start {
                    continue;
                }
                output.push_str(result[start..pos].trim_end());
                output.push('\n');
                output.push_str(&"    ".repeat(indent));
                start = pos;
                if result.as_bytes().get(start) == Some(&b' ') {
                    start += 1;
                }
            }
            output.push_str(&result[start..]);
        } else {
            output.push_str(&result);
        }
        output.push('\n');
    }
    let mut check = Source::new(src.id, &src.path, &output);
    check.macros = src.macros.clone();
    let (again, errors) = lex(&check);
    fn spelling(t: &Token) -> (Kind, &str) {
        (t.kind, if t.kind == Kind::Nl { "" } else { &t.raw })
    }
    if !errors.is_empty()
        || !tokens.iter().map(spelling).eq(again.iter().map(spelling))
        || !parse(&check, &again).1.is_empty()
    {
        return Err(vec![Diagnostic::new(
            "E0901",
            Span {
                file: src.id,
                start: 0,
                end: 0,
            },
            "formatter could not preserve the token stream, no changes written",
        )]);
    }
    Ok(output)
}
fn is_prefix_context(prev: &str) -> bool {
    matches!(
        prev,
        "(" | "["
            | "{"
            | "for"
            | ","
            | ";"
            | "="
            | "->"
            | ":"
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "!="
            | "=="
            | "<"
            | ">"
            | "<="
            | ">="
            | "<<"
            | ">>"
            | "&"
            | "|"
            | "^"
            | "and"
            | "or"
            | "not"
            | "await"
            | "return"
            | "in"
            | ".."
            | "..="
            | "if"
            | "elif"
            | "case"
            | "match"
            | "while"
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "<<="
            | ">>="
            | "|="
            | "&="
            | "^="
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_trivia() {
        let s = "## hi\nfn add(a:i32,b:i32)->i32:\n  # body\n  return a+b #sum\nfn main():\n  let a=Point(x=1,y=2)\n  print(\"  literal  \")\n";
        let out = format_source(&Source::new(0, "test", s)).unwrap();
        assert_eq!(
            out,
            "## hi\nfn add(a: i32, b: i32) -> i32:\n    # body\n    return a + b  #sum\n\nfn main():\n    let a = Point(x=1, y=2)\n    print(\"  literal  \")\n"
        );
        assert_eq!(format_source(&Source::new(0, "test", &out)).unwrap(), out)
    }
    #[test]
    fn negative_inclusive_endpoint() {
        let src = Source::new(0, "test", "fn main():\n  for i in -3..=-1:\n    print(i)\n");
        let out = format_source(&src).unwrap();
        assert!(out.contains("in -3..=-1:"), "{out}");
        assert_eq!(out, format_source(&Source::new(0, "test", &out)).unwrap());
    }
    #[test]
    fn long_lists() {
        let s = format!("fn main():\n  show({})\n", ["long_variable"; 10].join(","));
        let out = format_source(&Source::new(0, "test", s)).unwrap();
        assert!(out.lines().all(|l| l.len() < 96));
        assert_eq!(out, format_source(&Source::new(0, "test", &out)).unwrap());
    }
}
