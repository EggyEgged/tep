// Standalone probe of the public compiler APIs. Setup, cloning used to restore
// consumed ASTs and result destruction are outside the phase under test.
use std::hint::black_box;
use std::time::Instant;
use tep_compiler::{Config, World, borrowck, check};
use tep_frontend::{Sources, lex, parse, parser::expanded_source};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap();
    let mut db = Sources::default();
    db.add(&path, std::fs::read_to_string(&path).unwrap());
    let source = &db[0];
    let (tokens, errors) = lex(source);
    assert!(errors.is_empty());
    let (module, errors) = parse(source, &tokens);
    assert!(errors.is_empty());
    let config = Config::default();
    let program = check(module.clone(), config.clone()).unwrap();
    let body = &program.functions["main"];
    for phase in args {
        macro_rules! probe {
            ($setup:stmt, $work:expr) => {{
                let mut ns = 0;
                let mut count = 0u64;
                while ns < 2_000_000 || count < 2 {
                    $setup
                    let start = Instant::now();
                    let result = black_box($work);
                    let elapsed = start.elapsed().as_nanos();
                    let _ = result;
                    if count > 0 {
                        ns += elapsed;
                    }
                    count += 1;
                }
                println!("{phase} {ns} {}", count - 1);
            }};
        }
        match phase.as_str() {
            "lex" => probe!({}, lex(black_box(source))),
            "parse" => probe!({}, parse(source, black_box(&tokens))),
            "expand" => probe!({}, expanded_source(source, black_box(&tokens)).unwrap()),
            "resolve" => probe!(let m = module.clone(), World::collect(m, config.clone()).unwrap()),
            "check" => probe!(let m = module.clone(), check(m, config.clone()).unwrap()),
            "ownership" => probe!(
                {},
                borrowck::verify(&program.world, black_box(body)).unwrap()
            ),
            "llvm" => probe!({}, tep_llvm::llvm_ir(black_box(&program), &db).unwrap()),
            _ => panic!("unknown phase"),
        }
    }
}
