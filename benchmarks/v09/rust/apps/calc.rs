use std::io::{self, BufRead, Write};

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}
type Result = std::result::Result<f64, &'static str>;

impl Parser<'_> {
    fn peek(&mut self) -> u8 {
        while matches!(self.bytes.get(self.at), Some(b' ' | b'\t')) {
            self.at += 1;
        }
        self.bytes.get(self.at).copied().unwrap_or(0)
    }
    fn factor(&mut self, level: usize) -> Result {
        if level > 64 {
            return Err("nesting limit exceeded");
        }
        match self.peek() {
            op @ (b'-' | b'+') => {
                self.at += 1;
                let x = self.factor(level + 1)?;
                Ok(if op == b'-' { -x } else { x })
            }
            b'(' => {
                self.at += 1;
                let x = self.expr(level + 1)?;
                if self.peek() != b')' {
                    return Err("expected ')'");
                }
                self.at += 1;
                Ok(x)
            }
            _ => {
                let (mut value, mut scale) = (0.0, 1.0);
                let (mut point, mut digits) = (false, 0);
                while let Some(&b) = self.bytes.get(self.at) {
                    match b {
                        b'.' if !point => point = true,
                        b'0'..=b'9' => {
                            digits += 1;
                            value = value * 10.0 + f64::from(b - b'0');
                            if point {
                                scale *= 10.0;
                            }
                        }
                        _ => break,
                    }
                    self.at += 1;
                }
                match digits {
                    0 => Err("expected number or '('"),
                    1..=300 => Ok(value / scale),
                    _ => Err("number too long"),
                }
            }
        }
    }
    fn term(&mut self, level: usize) -> Result {
        let mut x = self.factor(level)?;
        while let op @ (b'*' | b'/') = self.peek() {
            self.at += 1;
            let y = self.factor(level)?;
            if op == b'*' {
                x *= y;
            } else if y == 0.0 {
                return Err("division by zero");
            } else {
                x /= y;
            }
        }
        Ok(x)
    }
    fn expr(&mut self, level: usize) -> Result {
        let mut x = self.term(level)?;
        while let op @ (b'+' | b'-') = self.peek() {
            self.at += 1;
            let y = self.term(level)?;
            if op == b'+' {
                x += y;
            } else {
                x -= y;
            }
        }
        Ok(x)
    }
}
fn main() -> io::Result<()> {
    let mut lines = io::stdin().lock().lines();
    let mut out = io::stdout().lock();
    loop {
        write!(out, "> ")?;
        out.flush()?;
        let Some(line) = lines.next() else {
            break;
        };
        let line = line?;
        if line.trim() == "quit" {
            break;
        }
        let mut p = Parser {
            bytes: line.as_bytes(),
            at: 0,
        };
        match p.expr(0) {
            Err(e) => eprintln!("{e}"),
            Ok(_) if p.peek() != 0 => eprintln!("unexpected input at byte {}", p.at),
            Ok(x) => writeln!(out, "{x}")?,
        }
    }
    Ok(())
}
