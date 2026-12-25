// Numeric TSV, one column. Sort a private copy while the main thread reduces.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 || args[..4] != ["--workers", "2", "--delimiter", "tab"] {
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&args[4])?;
    let values = text
        .lines()
        .map(|s| s.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()?;
    let n = values.len();
    if n == 0 || values.iter().any(|x| !x.is_finite()) {
        return Err("invalid data".into());
    }
    let mut sorted = values.clone();
    let worker = std::thread::spawn(move || {
        sorted.sort_unstable_by(f64::total_cmp);
        sorted
    });
    let (mut sum, mut lo, mut hi) = (0.0, values[0], values[0]);
    for &x in &values {
        sum += x;
        lo = lo.min(x);
        hi = hi.max(x);
    }
    let mean = sum / (n as f64);
    let variance = values.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n as f64);
    let sorted = worker.join().unwrap();
    let median = (sorted[n / 2] + sorted[(n - 1) / 2]) * 0.5;
    let p95 = sorted[(n * 95).div_ceil(100) - 1];
    println!(
        "count={n}\nsum={sum}\nmean={mean}\nvariance={variance}\nstddev={}\nmin={lo}\nmax={hi}\nmedian={median}\np95={p95}\nworkers=2",
        variance.sqrt()
    );
    Ok(())
}
