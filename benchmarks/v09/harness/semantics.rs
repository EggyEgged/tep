// Standalone component workloads, built against the two unchanged source trees.
// infer.rs is private. Cargo builds an exact copy as a module in this probe.
mod infer;
use infer::{Class, Inference};
use std::hint::black_box;
use std::time::Instant;
use tep_compiler::{Config, check, constants::Value, mir::Constant, types, types::Ty};
use tep_frontend::{Sources, Span, parser::frontend};

fn infer_batch(n: usize) -> usize {
    let mut table = Inference::default();
    let span = Span::default();
    let mut pairs = Vec::with_capacity(n);
    for _ in 0..n {
        let any = table.fresh(Class::Any, span);
        let int = table.fresh(Class::Integer, span);
        let float = table.fresh(Class::Float, span);
        table.unify(&any, &int, span).unwrap();
        table.unify(&int, &Ty::I32, span).unwrap();
        pairs.push((any, float));
    }
    table.finish().unwrap();
    pairs
        .iter()
        .filter(|(a, b)| table.resolve(a) == Ty::I32 && table.resolve(b) == Ty::Float(64))
        .count()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap();
    let count = args.next().unwrap().parse::<usize>().unwrap();
    let mut db = Sources::default();
    db.add(&path, std::fs::read_to_string(&path).unwrap());
    let (module, errors) = frontend(&db[0]);
    assert!(errors.is_empty(), "{errors:?}");
    let program = check(module.clone(), Config::default()).unwrap();
    let world = &program.world;
    let instances = program
        .functions
        .keys()
        .filter(|name| name.starts_with("__instance") && name.ends_with("_identity"))
        .count();
    assert_eq!(instances, count);
    let names: Vec<_> = (0..count).map(|i| format!("C{i}")).collect();
    let probe = |label: &str, action: &mut dyn FnMut() -> usize, want: usize| {
        let (mut elapsed, mut reps) = (0, 0);
        while elapsed < 2_000_000 || reps < 2 {
            let start = Instant::now();
            let value = black_box(action());
            let ns = start.elapsed().as_nanos();
            assert_eq!(value, want);
            if reps != 0 {
                elapsed += ns;
            }
            reps += 1;
        }
        println!("{label} {elapsed} {}", reps - 1);
    };
    let n = count * 32;
    probe("unification", &mut || infer_batch(black_box(n)), n);
    probe(
        "trait_queries",
        &mut || {
            (0..n)
                .filter(|i| {
                    let ty = if i % 2 == 0 { Ty::I32 } else { Ty::Bool };
                    world.satisfies(black_box(&ty), black_box("Scalar"))
                })
                .count()
        },
        n / 2,
    );
    probe(
        "constant_queries",
        &mut || {
            names
                .iter()
                .map(
                    |name| match world.constant(black_box(name), Span::default()).unwrap().1 {
                        Value::Scalar(Constant::Int(v)) => v as usize,
                        _ => panic!("expected integer constant"),
                    },
                )
                .sum()
        },
        (0..count).map(|i| (i + 1) * 7).sum(),
    );
    let mut elapsed = 0;
    for i in 0..2 {
        let input = module.clone();
        let start = Instant::now();
        let result = black_box(check(input, Config::default()).unwrap());
        let ns = start.elapsed().as_nanos();
        if i != 0 {
            elapsed = ns;
        }
        assert_eq!(result.functions.len(), program.functions.len());
    }
    println!("specialization_check {elapsed} 1");
}
