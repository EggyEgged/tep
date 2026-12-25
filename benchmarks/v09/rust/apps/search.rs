use std::io::{BufWriter, Write};

fn main() -> std::io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&args[2])?;
    let mut out = BufWriter::new(std::io::stdout().lock());
    for (i, line) in text.lines().enumerate() {
        if line.contains(&args[1]) {
            writeln!(out, "{}:{}:{}", args[2], i + 1, line)?;
        }
    }
    out.flush()
}
