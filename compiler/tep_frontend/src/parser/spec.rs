use super::*;

/// Only an unquoted colon outside of groups starts a format specification.
/// Parse before lexing the field so e.g. 08x is never a numeric literal.
pub(super) fn split(raw: &str, span: Span) -> DResult<(&str, FormatSpec)> {
    let mut depth = 0i32;
    let mut quote = None;
    let mut escape = false;
    for (i, ch) in raw.char_indices() {
        if let Some(q) = quote {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ':' if depth == 0 => {
                let spec = parse(&raw[i + 1..]).ok_or_else(|| {
                    Diagnostic::new("E0103", span, "invalid format specifier").help(
                        "use <, > or ^, width up to 4096, then b, o, x, X or .0 to .18 for floats",
                    )
                })?;
                return Ok((raw[..i].trim_end(), spec));
            }
            _ => {}
        }
    }
    Ok((raw, FormatSpec::default()))
}

fn parse(mut s: &str) -> Option<FormatSpec> {
    if s.is_empty() {
        return None;
    }
    let mut spec = FormatSpec::default();
    if let Some(&align @ (b'<' | b'>' | b'^')) = s.as_bytes().first() {
        spec.align = align;
        s = &s[1..];
    }
    let len = s.bytes().take_while(u8::is_ascii_digit).count();
    if len > 0 {
        spec.width = s[..len].parse().ok()?;
        if spec.width > 4096 {
            return None;
        }
        if s.starts_with('0') && spec.align == 0 {
            spec.align = b'0';
        }
        s = &s[len..];
    }
    match s {
        "" if len > 0 => {}
        "x" | "X" | "b" | "o" => spec.base = s.as_bytes()[0],
        _ => {
            let digits = s.strip_prefix('.')?;
            let digits = digits.strip_suffix('f').unwrap_or(digits);
            if !digits.bytes().all(|d| d.is_ascii_digit()) {
                return None;
            }
            let n = digits.parse::<u8>().ok()?;
            if n > 18 {
                return None;
            }
            spec.precision = Some(n);
        }
    }
    Some(spec)
}
