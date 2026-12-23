use super::*;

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
pub fn test(opts: &Common, filter: Option<&str>, no_run: bool) -> Result<i32> {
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
    let mut failed = 0;
    let mut passed = 0;
    let mut built = 0;
    let dir = tempfile::tempdir()?;
    for file in paths {
        let Some(mut unit) = modules::load(&file, graph.as_ref(), true, opts)? else {
            failed += 1;
            continue;
        };
        unit.config.executable = false;
        let p = match check(unit.module, unit.config) {
            Ok(p) => p,
            Err(errors) => {
                for e in errors {
                    opts.diagnostic(&unit.db, &e)
                }
                failed += 1;
                continue;
            }
        };
        unit.tests.sort();
        for (label, entry) in unit.tests {
            if filter.is_some_and(|s| !label.contains(s)) {
                continue;
            }
            let ir = tep_llvm::emit_entry(&p, &unit.db, Some(&entry))?;
            let output = dir.path().join(format!("case{built}"));
            tep_llvm::compile(&ir, &output, Artifact::Executable, opts.profile())?;
            built += 1;
            if no_run {
                continue;
            }
            let result = Command::new(&output).output()?;
            if result.status.success() {
                passed += 1;
                if opts.verbose {
                    println!("ok {} {label}", file.display())
                }
            } else {
                failed += 1;
                eprintln!(
                    "FAILED {} {label}\n{}{}",
                    file.display(),
                    String::from_utf8_lossy(&result.stdout),
                    String::from_utf8_lossy(&result.stderr)
                )
            }
        }
    }
    if no_run {
        println!("{built} built, {failed} failed")
    } else {
        println!("{passed} passed, {failed} failed")
    }
    Ok(i32::from(failed != 0))
}
