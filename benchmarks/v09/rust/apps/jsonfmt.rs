use std::io::{BufWriter, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--compact") || args.len() != 1 {
        std::process::exit(2);
    }
    let bytes = std::fs::read(args.next().unwrap())?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    let mut out = BufWriter::new(std::io::stdout().lock());
    serde_json::to_writer(&mut out, &value)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}
