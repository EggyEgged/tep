//! Out-of-tree probe of the released frontend API. Compile without an allocator
//! override. The separate preload census is never used in throughput samples.
#![forbid(unsafe_code)]

use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::time::Instant;
use tep_frontend::{Source, Token, lex};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap();
    let mode = args.next().unwrap();
    let source = Source::new(0, &path, std::fs::read_to_string(&path).unwrap());
    let (tokens, errors) = lex(&source);
    assert!(errors.is_empty(), "{errors:?}");
    match mode.as_str() {
        "dump" => {
            let mut out = BufWriter::new(std::io::stdout().lock());
            for token in tokens {
                writeln!(out, "{token:?}").unwrap();
            }
            out.flush().unwrap();
        }
        "time" => {
            let mut elapsed = 0;
            let mut count = 0;
            while elapsed < 8_000_000 || count < 2 {
                let start = Instant::now();
                let (result, errors) = black_box(lex(black_box(&source)));
                elapsed += start.elapsed().as_nanos();
                count += 1;
                assert_eq!(result.len(), tokens.len());
                assert!(errors.is_empty());
            }
            println!("{elapsed} {count}");
        }
        _ => {
            // Identical startup, output, text loading and teardown for 0, 1 and
            // 2 extra lexes. Both consecutive counter differences must agree.
            for _ in 0..mode.parse::<usize>().unwrap() {
                let (result, errors) = black_box(lex(black_box(&source)));
                assert_eq!(result, tokens);
                assert!(errors.is_empty());
            }
            let strings: usize = tokens
                .iter()
                .map(|t| t.raw.capacity() + t.decoded.as_ref().map_or(0, String::capacity))
                .sum();
            println!(
                "{} {} {} {}",
                tokens.len(),
                size_of::<Token>(),
                tokens.capacity(),
                strings
            );
        }
    }
}
