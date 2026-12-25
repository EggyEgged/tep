use std::collections::HashMap;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.len() != 1 {
        std::process::exit(2);
    }
    let mut data = std::fs::read_to_string(args.next().unwrap())?;
    data.make_ascii_lowercase();
    let mut counts = HashMap::new();
    let mut words = 0;
    let mut lines = 0;
    for line in data.lines() {
        lines += 1;
        for word in line.split_ascii_whitespace() {
            words += 1;
            *counts.entry(word).or_insert(0usize) += 1;
        }
    }
    println!(
        "{lines} lines, {words} words, {} bytes, {} unique",
        data.len(),
        counts.len()
    );
    let mut entries: Vec<_> = counts.into_iter().collect();
    for _ in 0..entries.len().min(5) {
        let (idx, _) = entries
            .iter()
            .enumerate()
            .max_by_key(|(_, pair)| pair.1)
            .unwrap();
        let (word, count) = entries.swap_remove(idx);
        println!("{count} {word}");
    }
    Ok(())
}
