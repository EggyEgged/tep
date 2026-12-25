//! Isolated ownership and cleanup probe. A count of zero emits the oracle.
use std::{hint::black_box, time::Instant};
use tep_compiler::{
    Config, borrowck, check, cleanup,
    mir::{Instruction, Op},
};
use tep_frontend::{Sources, parser::frontend};

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let drops = args.next_if(|a| a == "--cleanup").is_some();
    let reject = args.next_if(|a| a == "--reject").is_some();
    let trials = args.next().unwrap().parse::<usize>().unwrap();
    for path in args {
        let mut db = Sources::default();
        db.add(&path, std::fs::read_to_string(&path).unwrap());
        let (module, errors) = frontend(&db[0]);
        assert!(errors.is_empty(), "{errors:?}");
        if reject {
            println!("{path} 0 0 0 0");
            for i in 0..=trials {
                let input = module.clone();
                let start = Instant::now();
                let errors = check(input, Config::default()).unwrap_err();
                let elapsed = start.elapsed().as_nanos();
                assert_eq!(errors[0].code, "E0410");
                if i != 0 {
                    println!("{elapsed}");
                }
            }
            continue;
        }
        let checked = check(module, Config::default());
        if trials == 0 {
            match checked {
                Ok(program) => println!("{:?} {:?}", program.functions, program.warnings),
                Err(diagnostics) => println!("{diagnostics:?}"),
            }
            continue;
        }
        let program = checked.unwrap();
        let mut body = program.functions["main"].clone();
        if body.drop_flags > 0 {
            // Elaboration inserts only these operations and the flag count.
            // Verify the reconstruction before using it for measurement.
            body.drop_flags = 0;
            for block in &mut body.blocks {
                block
                    .stmts
                    .retain(|inst| !matches!(inst.kind, Op::Flag(..) | Op::Destroy(..)));
            }
            let mut copy = body.clone();
            cleanup::elaborate(&program.world, &mut copy);
            assert_eq!(
                format!("{copy:?}"),
                format!("{:?}", program.functions["main"])
            );
        }
        let count = body.blocks.iter().map(|b| b.stmts.len()).sum::<usize>();
        println!(
            "{path} {} {} {count} {}",
            body.locals.len(),
            body.blocks.len(),
            std::mem::size_of::<Instruction>()
        );
        for i in 0..=trials {
            let elapsed = if drops {
                let mut copy = body.clone();
                let start = Instant::now();
                cleanup::elaborate(&program.world, black_box(&mut copy));
                let elapsed = start.elapsed();
                black_box(&copy);
                elapsed
            } else {
                let start = Instant::now();
                borrowck::verify(&program.world, black_box(&body)).unwrap();
                start.elapsed()
            }
            .as_nanos();
            if i != 0 {
                println!("{elapsed}");
            }
        }
    }
}
