//! Long-lived source watching and process-level benchmark measurements.
use super::*;
use serde_json::json;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

fn inputs(common: &Common) -> Result<BTreeSet<PathBuf>> {
    if let Some(file) = &common.file {
        return Ok(BTreeSet::from([file.clone()]));
    }
    let project = &common.project;
    let root = package::discover(project.manifest_path.as_deref())?;
    let mut files = BTreeSet::from([root.join("tep.toml")]);
    let mut dirs = BTreeSet::new();
    if let Ok(members) =
        package::workspace_roots(project.manifest_path.as_deref(), project.package.as_deref())
    {
        for (_, member) in members {
            if let Ok(graph) = Graph::inspect(&member) {
                dirs.extend(graph.nodes.into_keys())
            }
            dirs.insert(member);
        }
    }
    for dir in dirs {
        files.insert(dir.join("tep.toml"));
        for sub in ["src", "tests"] {
            files.extend(harness::files(&dir.join(sub))?)
        }
    }
    Ok(files)
}
pub fn watch(mut task: Action) -> Result<i32> {
    let common = match &mut task {
        Action::Test { common, watch, .. } => {
            *watch = false;
            common.clone()
        }
        Action::Watch(common) => {
            let opts = common.clone();
            task = Action::Build {
                common: opts.clone(),
                optimizations: Default::default(),
                output: None,
                out_dir: None,
                emit: None,
            };
            opts
        }
        _ => unreachable!(),
    };
    let mut previous = None;
    loop {
        let mut hash = blake3::Hasher::new();
        for path in inputs(&common)? {
            hash.update(path.as_os_str().as_encoded_bytes());
            if let Ok(digest) = artifact::file_digest(&path) {
                hash.update(digest.as_bytes());
            }
        }
        let state = hash.finalize();
        if previous != Some(state) {
            previous = Some(state);
            match execute(task.clone()) {
                Err(e) => eprintln!("error: {e:#}"),
                Ok(code) => eprintln!("Exited {code}"),
            }
            eprintln!("Watching sources (Ctrl+C to stop)");
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}
pub fn bench(mut common: Common, warmup: u16, samples: u16, args: &[OsString]) -> Result<i32> {
    if common.profile.is_none() {
        common.release = true
    }
    common.configure()?;
    anyhow::ensure!(
        common.spec().triple == HOST && !common.lib,
        "bench needs a native executable"
    );
    let graph = common
        .file
        .is_none()
        .then(|| common.project.graph())
        .transpose()?;
    let (file, dir) = if let Some(g) = &graph {
        (g.root.join("src/main.tep"), common.project.build_root(g))
    } else {
        let file = common.file.clone().unwrap();
        let base = file.parent().unwrap().join("build");
        (file, base)
    };
    let stem = file
        .file_stem()
        .context("expected a source name")?
        .to_string_lossy();
    let root = dir.join("bench").join(common.profile());
    let binary = root.join(format!("{stem}{}", std::env::consts::EXE_SUFFIX));
    let code = BuildPlan {
        common: &common,
        graph: graph.as_ref(),
        emit: None,
        out_dir: None,
        output: Some(binary.clone()),
        run: None,
        check_only: false,
        interpret: false,
        deny: false,
        missing_docs: false,
        is_lint: false,
    }
    .process(&file)?;
    if code != 0 {
        return Ok(code);
    }
    let mut times = vec![];
    for i in 0..(u32::from(warmup) + u32::from(samples)) {
        let mut command = common.command(&binary)?;
        command
            .args(args)
            .stdout(std::process::Stdio::null())
            .stdin(std::process::Stdio::null());
        let start = Instant::now();
        let status = command.status()?;
        let ms = start.elapsed().as_secs_f64() * 1000.;
        anyhow::ensure!(status.success(), "benchmark failed ({status})");
        if i >= u32::from(warmup) {
            times.push(ms)
        }
    }
    let cpu = if common.optimizations.native {
        Some("native")
    } else {
        common.target_cpu.as_deref()
    };
    let key = blake3::hash(format!("{args:?} {:?} {cpu:?}", common.cfg).as_bytes()).to_hex();
    let history = root.join(format!("{stem}-{}.json", &key[..12]));
    let previous = if artifact::matches_receipt(&history, None)? {
        serde_json::from_slice::<serde_json::Value>(&fs::read(&history)?)?["median_ms"].as_f64()
    } else {
        None
    };
    let n = times.len();
    let mean = times.iter().sum::<f64>() / n as f64;
    let sd = (times.iter().map(|t| (t - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
    times.sort_by(f64::total_cmp);
    let median = (times[n / 2] + times[(n - 1) / 2]) / 2.;
    let delta = previous
        .filter(|v| *v > 0.)
        .map(|v| (median / v - 1.) * 100.);
    let info = json!({"source":file,"profile":common.profile(),"warmup":warmup,"samples_ms":times,"median_ms":median,
        "mean_ms":mean,"stddev_ms":sd,"previous_median_ms":previous,"change_percent":delta});
    let text = serde_json::to_vec_pretty(&info)?;
    artifact::build(&history, &blake3::hash(&text).to_hex(), |p| {
        Ok(fs::write(p, &text)?)
    })?;
    if common.message_format == "json" {
        println!("{info}")
    } else {
        println!(
            "{} · {n} samples · median {median:.3} ms · mean {mean:.3} ms · σ {sd:.3} ms",
            file.display()
        );
        if let Some(value) = delta {
            println!("{value:+.2}% since previous run")
        }
    }
    Ok(0)
}
