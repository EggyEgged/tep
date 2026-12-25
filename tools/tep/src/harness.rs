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
pub fn test(opts: &Common, filter: Option<&str>, no_run: bool, doc_mode: bool) -> Result<i32> {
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
        return doc_tests(opts, filter, no_run);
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
        let libs = p.world.libraries();
        let hosted = p.world.config.layer != tep_compiler::Layer::Core;
        unit.tests.sort();
        for (label, entry) in unit.tests {
            if filter.is_some_and(|s| !label.contains(s)) {
                continue;
            }
            let ir = tep_llvm::emit_entry(&p, &unit.db, Some(&entry))?;
            let output = dir.path().join(format!("case{built}"));
            tep_llvm::compile_linked(
                &ir,
                &output,
                Artifact::Executable,
                opts.profile(),
                &libs,
                hosted,
            )?;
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

fn doc_tests(opts: &Common, filter: Option<&str>, no_run: bool) -> Result<i32> {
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
    let mut passed = 0;
    let mut failed = 0;
    let mut built = 0;
    let dir = tempfile::tempdir()?;
    let mut seen_files = std::collections::BTreeSet::new();
    for file in paths {
        let Some(unit) = modules::load(&file, graph.as_ref(), false, opts)? else {
            failed += 1;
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
                let case_file = dir.path().join(format!("doc_case{built}.tep"));
                fs::write(&case_file, &snippet)?;
                let Some(mut case_unit) = modules::load(&case_file, graph.as_ref(), false, opts)?
                else {
                    failed += 1;
                    continue;
                };
                case_unit.config.executable = true;
                let program = match check(case_unit.module, case_unit.config) {
                    Ok(p) => p,
                    Err(errors) => {
                        for e in errors {
                            opts.diagnostic(&case_unit.db, &e);
                        }
                        failed += 1;
                        continue;
                    }
                };
                let libs = program.world.libraries();
                let hosted = program.world.config.layer != tep_compiler::Layer::Core;
                let ir = tep_llvm::llvm_ir(&program, &case_unit.db)?;
                let output = dir.path().join(format!("doc_case{built}"));
                tep_llvm::compile_linked(
                    &ir,
                    &output,
                    Artifact::Executable,
                    opts.profile(),
                    &libs,
                    hosted,
                )?;
                built += 1;
                if no_run || example.no_run {
                    if example.no_run && !no_run {
                        passed += 1;
                    }
                    continue;
                }
                let result = Command::new(&output).output()?;
                if result.status.success() {
                    passed += 1;
                    if opts.verbose {
                        println!("ok {label}");
                    }
                } else {
                    failed += 1;
                    eprintln!(
                        "FAILED {label}\n{}{}",
                        String::from_utf8_lossy(&result.stdout),
                        String::from_utf8_lossy(&result.stderr)
                    );
                }
            }
        }
    }
    if no_run {
        println!("{built} built, {failed} failed");
    } else {
        println!("{passed} passed, {failed} failed");
    }
    Ok(i32::from(failed != 0))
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
