use super::*;
mod cases;
mod coverage;
pub use cases::{Policy, expand};
use serde_json::json;
use std::{
    io::{Read, Seek},
    process::Stdio,
    time::{Duration, Instant},
};

#[derive(Clone, Args)]
pub struct Options {
    /// Native function coverage (64-bit host).
    #[arg(long, conflicts_with = "no_run")]
    coverage: bool,
    /// Accept current stdout as the new baseline for @snapshot tests.
    #[arg(long, conflicts_with = "no_run")]
    update_snapshots: bool,
    /// Time limit per child process, in seconds.
    #[arg(long,default_value_t=60,value_parser=clap::value_parser!(u64).range(1..=86400))]
    timeout: u64,
}
struct Case {
    output: PathBuf,
    file: PathBuf,
    label: String,
    policy: Policy,
}
#[derive(Default)]
struct Suite {
    cases: Vec<Case>,
    coverage: coverage::Coverage,
    failed: usize,
    compiled: usize,
    skipped: usize,
}

pub fn files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut result = vec![];
    if !dir.is_dir() || dir.is_symlink() {
        return Ok(result);
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            result.extend(files(&path)?)
        } else if path.extension().is_some_and(|s| s == "tep") {
            result.push(path)
        }
    }
    result.sort();
    Ok(result)
}
pub fn test(
    opts: &Common,
    filter: Option<&str>,
    no_run: bool,
    doc_mode: bool,
    settings: &Options,
) -> Result<i32> {
    anyhow::ensure!(
        !settings.coverage || (opts.spec().triple == HOST && opts.spec().pointer_width == 64),
        "coverage requires a native 64-bit target"
    );
    if opts.file.is_some()
        && (opts.project.manifest_path.is_some()
            || opts.project.package.is_some()
            || opts.project.locked
            || opts.project.frozen)
    {
        eprintln!("error: manifest and lockfile options require project mode");
        return Ok(2);
    }
    if doc_mode {
        return doc_tests(opts, filter, no_run, settings);
    }
    let graph = if opts.file.is_none() {
        Some(opts.project.graph()?)
    } else {
        None
    };
    let mut paths = if let Some(g) = &graph {
        let mut roots = g.targets()?;
        roots.extend(files(&g.root.join("tests"))?);
        roots
    } else {
        vec![opts.file.clone().unwrap()]
    };
    if opts.lib {
        paths.retain(|f| f.ends_with("lib.tep"))
    }
    paths.sort();
    let mut suite = Suite::default();

    let dir = tempfile::tempdir()?;
    for file in paths {
        let Some(mut unit) = modules::load(&file, graph.as_ref(), true, opts)? else {
            suite.failed += 1;
            continue;
        };
        unit.config.executable = false;
        let p = match check(unit.module, unit.config) {
            Ok(p) => p,
            Err(errors) => {
                for e in errors {
                    opts.diagnostic(&unit.db, &e)
                }
                suite.failed += 1;
                continue;
            }
        };
        unit.tests.sort();
        for (label, entry, policy) in unit.tests {
            if filter.is_some_and(|s| !label.contains(s)) {
                continue;
            }
            let mut ir = tep_llvm::emit_entry(&p, &unit.db, Some(&entry))?;
            if settings.coverage {
                ir = suite.coverage.instrument(&ir, &p, &unit.db)
            }
            let output = dir.path().join(format!("case{}", suite.compiled));
            opts.compile(&ir, &output, Artifact::Executable, &p)?;
            suite.compiled += 1;
            suite.cases.push(Case {
                file: file.clone(),
                label,
                policy,
                output,
            });
        }
    }
    suite.run(opts, settings, no_run)
}

fn doc_tests(opts: &Common, filter: Option<&str>, no_run: bool, settings: &Options) -> Result<i32> {
    let graph = if opts.file.is_none() {
        Some(opts.project.graph()?)
    } else {
        None
    };
    let mut paths = if let Some(g) = &graph {
        g.targets()?
    } else {
        vec![opts.file.clone().unwrap()]
    };
    if opts.lib {
        paths.retain(|f| f.ends_with("lib.tep"));
    }
    paths.sort();
    let has_lib = graph
        .as_ref()
        .is_some_and(|g| g.root.join("src/lib.tep").is_file());
    let pkg_name = graph.as_ref().map(|g| g.node().name.clone());

    let mut suite = Suite::default();

    let dir = tempfile::tempdir()?;
    let mut seen_files = std::collections::BTreeSet::new();
    for file in paths {
        let Some(unit) = modules::load(&file, graph.as_ref(), false, opts)? else {
            suite.failed += 1;
            continue;
        };
        for (file_id, src) in unit.db.0.iter().enumerate() {
            if unit.config.library_files.contains(&file_id)
                || unit.config.packages.get(&file_id).copied().unwrap_or(0) != 0
                || !seen_files.insert(src.path.clone())
            {
                continue;
            }
            for example in doc::examples(src) {
                if example.ignore {
                    continue;
                }
                let label = format!(
                    "{}::{} (line {})",
                    src.path.display(),
                    example.name,
                    example.line
                );
                if filter.is_some_and(|s| !label.contains(s)) {
                    continue;
                }
                let snippet = wrap_doc_example(
                    &example.code,
                    if has_lib { pkg_name.as_deref() } else { None },
                );
                let case_file = dir.path().join(format!("doc_case{}.tep", suite.compiled));
                fs::write(&case_file, &snippet)?;
                let Some(mut case_unit) = modules::load(&case_file, graph.as_ref(), false, opts)?
                else {
                    suite.failed += 1;
                    continue;
                };
                case_unit.config.executable = true;
                let program = match check(case_unit.module, case_unit.config) {
                    Ok(p) => p,
                    Err(errors) => {
                        for e in errors {
                            opts.diagnostic(&case_unit.db, &e);
                        }
                        suite.failed += 1;
                        continue;
                    }
                };
                let mut ir = tep_llvm::llvm_ir(&program, &case_unit.db)?;
                if settings.coverage {
                    ir = suite.coverage.instrument(&ir, &program, &case_unit.db)
                }
                let output = dir.path().join(format!("doc_case{}", suite.compiled));
                opts.compile(&ir, &output, Artifact::Executable, &program)?;
                suite.compiled += 1;
                if example.no_run {
                    suite.skipped += 1
                } else {
                    suite.cases.push(Case {
                        file: src.path.clone(),
                        label,
                        policy: Policy::Pass,
                        output,
                    })
                }
            }
        }
    }
    suite.run(opts, settings, no_run)
}

fn wrap_doc_example(code: &str, pkg: Option<&str>) -> String {
    let mut imports = Vec::new();
    let mut body = Vec::new();
    let mut has_main = false;
    let mut imports_pkg = false;
    for line in code.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("import ") {
            if let Some(p) = pkg
                && trimmed.strip_prefix("import ").is_some_and(|rest| {
                    rest.trim() == p || rest.trim().starts_with(&format!("{p}."))
                })
            {
                imports_pkg = true;
            }
            imports.push(line);
        } else {
            if trimmed.starts_with("fn main(") {
                has_main = true;
            }
            body.push(line);
        }
    }
    let mut out = String::new();
    if let Some(p) = pkg
        && !imports_pkg
    {
        out.push_str(&format!("import {p}\n"));
    }
    for line in imports {
        out.push_str(line);
        out.push('\n');
    }
    if has_main {
        for line in body {
            out.push_str(line);
            out.push('\n');
        }
    } else {
        out.push_str("fn main():\n");
        let mut wrote = false;
        for line in body {
            if line.trim().is_empty() {
                out.push('\n');
            } else {
                out.push_str("    ");
                out.push_str(line);
                out.push('\n');
                wrote = true;
            }
        }
        if !wrote {
            out.push_str("    pass\n");
        }
    }
    out
}

struct Outcome {
    ok: bool,
    stdout: Vec<u8>,
    stderr: String,
    elapsed: Duration,
    timed_out: bool,
}
fn read_output(mut file: fs::File) -> Result<Vec<u8>> {
    file.rewind()?;
    let mut bytes = Vec::new();
    file.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() <= 8 * 1024 * 1024, "test output exceeds 8 MiB");
    Ok(bytes)
}
impl Case {
    fn run(&self, opts: &Common, settings: &Options) -> Result<Outcome> {
        let stdout = tempfile::tempfile()?;
        let stderr = tempfile::tempfile()?;
        let mut child = opts
            .command(&self.output)?
            .stdin(Stdio::null())
            .stdout(stdout.try_clone()?)
            .stderr(stderr.try_clone()?)
            .spawn()?;
        let start = Instant::now();
        let limit = Duration::from_secs(settings.timeout);
        let (status, timed_out) = loop {
            if let Some(status) = child.try_wait()? {
                break (status, false);
            }
            if start.elapsed() >= limit {
                child.kill()?;
                break (child.wait()?, true);
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        let elapsed = start.elapsed();
        let stdout = read_output(stdout)?;
        let mut stderr = String::from_utf8_lossy(&read_output(stderr)?).into_owned();
        let mut ok = !timed_out
            && match self.policy {
                Policy::Panic => {
                    !status.success() && stderr.lines().any(|line| line.starts_with("panic at "))
                }
                Policy::Fail => !status.success(),
                _ => status.success(),
            };
        if timed_out {
            stderr.push_str("\ntime limit exceeded")
        }
        if self.policy == Policy::Snapshot && ok {
            let file = self
                .file
                .file_name()
                .context("missing filename")?
                .to_string_lossy();
            let path = self.file.with_file_name(format!(
                "{file}.{}.snap",
                &blake3::hash(self.label.as_bytes()).to_hex()[..16]
            ));
            if settings.update_snapshots {
                anyhow::ensure!(!path.is_symlink(), "refusing to update snapshot symlink");
                let tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                fs::write(tmp.path(), &stdout)?;
                tmp.persist(&path)?;
            } else if fs::read(&path).as_ref().ok() != Some(&stdout) {
                ok = false;
                stderr.push_str(&format!(
                    "\nsnapshot mismatch or missing {}. Review and use --update-snapshots",
                    path.display()
                ));
            }
        }
        Ok(Outcome {
            ok,
            stdout,
            stderr,
            elapsed,
            timed_out,
        })
    }
}

impl Suite {
    fn run(mut self, opts: &Common, settings: &Options, no_run: bool) -> Result<i32> {
        let json = opts.message_format == "json";
        let mut passed = self.skipped;
        if !no_run {
            for group in self.cases.chunks(usize::from(opts.project.jobs.max(1))) {
                let outcomes = std::thread::scope(|scope| {
                    let tasks: Vec<_> = group
                        .iter()
                        .map(|case| scope.spawn(move || case.run(opts, settings)))
                        .collect();
                    tasks
                        .into_iter()
                        .map(|job| {
                            job.join()
                                .map_err(|_| anyhow::anyhow!("test worker panicked"))?
                        })
                        .collect::<Result<Vec<_>>>()
                })?;
                for (case, out) in group.iter().zip(outcomes) {
                    if settings.coverage {
                        self.coverage.collect(&out.stderr)
                    }
                    if out.ok {
                        passed += 1
                    } else {
                        self.failed += 1
                    }
                    if json {
                        println!(
                            "{}",
                            json!({"event":"test","file":case.file,"name":case.label,"passed":out.ok,"timeout":out.timed_out,"duration_ms":out.elapsed.as_secs_f64()*1000.0,"stdout":String::from_utf8_lossy(&out.stdout),"stderr":out.stderr})
                        )
                    } else if !out.ok {
                        eprintln!(
                            "FAILED {} {}\n{}{}",
                            case.file.display(),
                            case.label,
                            String::from_utf8_lossy(&out.stdout),
                            out.stderr
                        )
                    } else if opts.verbose {
                        println!("ok {} {}", case.file.display(), case.label)
                    }
                }
            }
        }
        if settings.coverage {
            let report = self.coverage.report();
            if json {
                println!("{}", json!({"event":"coverage","functions":report}))
            } else {
                println!(
                    "Coverage {}/{} functions",
                    report["covered"], report["total"]
                );
                for name in report["missed"].as_array().unwrap() {
                    println!("  missed {name}")
                }
            }
        }
        if json {
            println!(
                "{}",
                json!({"event":"summary","built":self.compiled,"passed":if no_run{0}else{passed},"failed":self.failed})
            )
        } else if no_run {
            println!("{} built, {} failed", self.compiled, self.failed)
        } else {
            println!("{passed} passed, {} failed", self.failed)
        }
        Ok(i32::from(self.failed != 0))
    }
}
