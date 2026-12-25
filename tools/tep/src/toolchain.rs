//! Prefix-local launcher. Only user-supplied binaries are installed. Selection
//! files contain a version or channel, never a path to execute.
use super::*;
use anyhow::ensure;
use std::env;

#[derive(Clone, Subcommand)]
pub enum Operation {
    List,
    /// Install this compiler, a trusted local binary or a local channel build.
    Install {
        version: String,
        #[arg(long)]
        from: Option<PathBuf>,
    },
    /// Switch default, or pin the current directory and descendants.
    Use {
        version: String,
        #[arg(long)]
        project: bool,
    },
    Rollback,
    Remove {
        version: String,
    },
    /// Compare installed binaries with a trusted local TEP_DIST directory.
    Check,
    Verify,
    /// Remove managed tools and components. Keep user data and caches.
    Uninstall,
}
#[derive(Clone, Subcommand)]
pub enum Component {
    List,
    Add {
        name: String,
        #[arg(long)]
        from: PathBuf,
    },
    Remove {
        name: String,
    },
}
fn binary() -> String {
    format!("tep{}", env::consts::EXE_SUFFIX)
}
fn home() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("TEP_HOME").filter(|s| !s.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    if let Some(dir) = prefix()? {
        return Ok(dir);
    }
    Ok(PathBuf::from(
        env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .context("set TEP_HOME")?,
    )
    .join(".tep"))
}
fn prefix() -> Result<Option<PathBuf>> {
    let exe = env::current_exe()?;
    Ok(exe
        .parent()
        .filter(|p| p.ends_with("bin"))
        .and_then(Path::parent)
        .filter(|p| p.join("toolchains/default").is_file())
        .map(Path::to_owned))
}
fn valid(s: &str) -> Result<()> {
    ensure!(
        matches!(s, "nightly" | "stable" | "experimental")
            || (semver::Version::parse(s).is_ok() && s.len() <= 100),
        "expected a version or stable, nightly, experimental"
    );
    Ok(())
}
fn selected(base: &Path, project: bool) -> Result<String> {
    if project {
        for dir in env::current_dir()?.ancestors() {
            let pin = dir.join("tep-toolchain");
            if pin.try_exists()? {
                let name = fs::read_to_string(pin)?.trim().to_owned();
                valid(&name)?;
                return Ok(name);
            }
        }
    }
    let name = fs::read_to_string(base.join("toolchains/default"))?
        .trim()
        .to_owned();
    valid(&name)?;
    Ok(name)
}
fn installed(base: &Path, s: &str) -> Result<PathBuf> {
    valid(s)?;
    let path = base.join("toolchains").join(s).join(binary());
    ensure!(
        artifact::matches_receipt(&path, None)?,
        "toolchain {s} missing or modified. Run tep toolchain install {s}"
    );
    Ok(path)
}
/// The installed launcher forwards even --version and preserves interactive I/O.
pub fn forward() -> Result<Option<i32>> {
    let Some(base) = prefix()? else {
        return Ok(None);
    };
    if matches!(
        env::args_os().nth(1).as_deref().and_then(|s| s.to_str()),
        Some("toolchain" | "component")
    ) {
        return Ok(None);
    }
    let name = selected(&base, true)?;
    let mut cmd = Command::new(installed(&base, &name)?);
    cmd.args(env::args_os().skip(1)).env("TEP_HOME", base);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec().into())
    }
    #[cfg(not(unix))]
    Ok(Some(cmd.status()?.code().unwrap_or(1)))
}
fn write(path: &Path, data: &str) -> Result<()> {
    artifact::build(path, &blake3::hash(data.as_bytes()).to_hex(), |p| {
        Ok(fs::write(p, data)?)
    })?;
    Ok(())
}
fn copy(from: &Path, to: &Path) -> Result<()> {
    ensure!(
        !from.is_symlink() && from.is_file(),
        "expected a regular file at {}",
        from.display()
    );
    let digest = artifact::file_digest(from)?;
    artifact::build(to, &digest, |p| {
        fs::copy(from, p)?;
        ensure!(
            artifact::file_digest(p)? == digest,
            "input changed during installation"
        );
        Ok(())
    })?;
    Ok(())
}
fn remove(path: &Path) -> Result<()> {
    ensure!(
        artifact::matches_receipt(path, None)?,
        "refusing to remove missing or changed file {}",
        path.display()
    );
    fs::remove_file(path)?;
    fs::remove_file(artifact::receipt(path))?;
    Ok(())
}
fn versions(dir: &Path) -> Result<Vec<String>> {
    let mut list = vec![];
    if dir.is_dir() {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let name = item.file_name().to_string_lossy().into_owned();
            if item.file_type()?.is_dir() && valid(&name).is_ok() {
                list.push(name)
            }
        }
    }
    list.sort();
    Ok(list)
}
fn identify(path: &Path) -> Result<String> {
    let out = Command::new(path.canonicalize()?).arg("version").output()?;
    ensure!(out.status.success(), "compiler verification failed");
    let text = String::from_utf8(out.stdout)?;
    let ver = text
        .trim()
        .strip_prefix("tep ")
        .context("expected a tep compiler")?;
    semver::Version::parse(ver)?;
    Ok(ver.to_owned())
}
fn distribution() -> Result<PathBuf> {
    Ok(env::var_os("TEP_DIST")
        .context("set TEP_DIST to a trusted local directory containing VERSION/tep")?
        .into())
}
pub fn manage(op: Operation) -> Result<i32> {
    let base = home()?;
    let dir = base.join("toolchains");
    let default = dir.join("default");
    let prev = dir.join("previous");
    let launcher = base.join("bin").join(binary());
    let current = selected(&base, false).ok();
    match op {
        Operation::List | Operation::Verify | Operation::Check => {
            let check = matches!(op, Operation::Check);
            if matches!(op, Operation::Verify) {
                ensure!(
                    artifact::matches_receipt(&launcher, None)?,
                    "missing or damaged launcher"
                );
                installed(&base, &selected(&base, true)?)?;
                for file in [&default, &prev] {
                    if file.exists() {
                        ensure!(
                            artifact::matches_receipt(file, None)?,
                            "damaged toolchain selection"
                        )
                    }
                }
                for name in ["docs", "playground", "vscode"] {
                    let dir = base.join("components").join(name);
                    if dir.is_dir() {
                        artifact_check(&dir)?
                    }
                }
            }
            for name in versions(&dir)? {
                let path = installed(&base, &name)?;
                let flag = if current.as_ref() == Some(&name) {
                    " (default)"
                } else {
                    ""
                };
                println!("{name}{flag} · {}", identify(&path)?);
                if matches!(op, Operation::Verify) {
                    artifact_check(&dir.join(&name))?
                }
            }
            if check {
                let dist = distribution()?;
                ensure!(dist.is_dir(), "invalid TEP_DIST");
                for name in versions(&dist)? {
                    let available = dist.join(&name).join(binary());
                    if artifact::file_digest(&dir.join(&name).join(binary())).ok()
                        != Some(artifact::file_digest(&available)?)
                    {
                        println!("available {name} · {}", identify(&available)?)
                    }
                }
            }
        }
        Operation::Install { version, from } => {
            valid(&version)?;
            let src = match from {
                Some(path) => path,
                None if version == env!("CARGO_PKG_VERSION") || version == "experimental" => {
                    env::current_exe()?
                }
                None => distribution()?.join(&version).join(binary()),
            };
            let actual = identify(&src)?;
            if semver::Version::parse(&version).is_ok() {
                ensure!(version == actual, "requested {version}, found {actual}")
            }
            if version == "stable" {
                ensure!(
                    semver::Version::parse(&actual)?.pre.is_empty(),
                    "stable requires a release version"
                )
            }
            let dest = dir.join(&version).join(binary());
            if dest.exists() && artifact::file_digest(&src)? != artifact::file_digest(&dest)? {
                bail!("remove {version} before replacing it")
            }
            if !launcher.exists() {
                copy(&env::current_exe()?, &launcher)?
            }
            ensure!(
                artifact::matches_receipt(&launcher, None)?,
                "unexpected file in bin"
            );
            copy(&src, &dest)?;
            if !default.exists() {
                write(&default, &version)?
            }
            println!("Installed {version} ({actual}) in {}", base.display());
        }
        Operation::Use { version, project } => {
            installed(&base, &version)?;
            if project {
                let file = Path::new("tep-toolchain");
                if file.exists() {
                    valid(fs::read_to_string(file)?.trim())?
                }
                ensure!(!file.is_symlink(), "refusing to replace symlink");
                let tmp = tempfile::NamedTempFile::new_in(".")?;
                fs::write(tmp.path(), format!("{version}\n"))?;
                tmp.persist(file)?;
            } else {
                switch(&default, &prev, current, &version)?
            }
        }
        Operation::Rollback => {
            let old = fs::read_to_string(&prev).context("no previous selection")?;
            installed(&base, &old)?;
            switch(&default, &prev, current, &old)?;
        }
        Operation::Remove { version } => {
            ensure!(
                current.as_ref() != Some(&version),
                "switch away from {version} first"
            );
            let exe = installed(&base, &version)?;
            remove(&exe)?;
            fs::remove_dir(dir.join(&version))?;
            if fs::read_to_string(&prev).is_ok_and(|s| s == version) {
                remove(&prev)?;
            }
        }
        Operation::Uninstall => {
            for name in versions(&dir)? {
                remove(&installed(&base, &name)?)?;
                fs::remove_dir(dir.join(name))?;
            }
            for path in [&prev, &default, &launcher] {
                if path.exists() {
                    remove(path)?
                }
            }
            for name in ["docs", "playground", "vscode"] {
                remove_component(&base.join("components").join(name))?
            }
            let _ = fs::remove_dir(base.join("components"));
            let _ = fs::remove_dir(&dir);
            let _ = fs::remove_dir(base.join("bin"));
        }
    }
    Ok(0)
}
fn remove_component(dir: &Path) -> Result<()> {
    fn prune(path: &Path) -> Result<()> {
        if path.is_symlink() || !path.is_dir() {
            return Ok(());
        }
        for item in fs::read_dir(path)? {
            let item = item?;
            if item.file_type()?.is_dir() {
                prune(&item.path())?;
            }
        }
        if fs::read_dir(path)?.next().is_none() {
            fs::remove_dir(path)?;
        }
        Ok(())
    }
    artifact::clean(dir)?;
    prune(dir)
}
fn artifact_check(dir: &Path) -> Result<()> {
    ensure!(!dir.is_symlink(), "unexpected symlink {}", dir.display());
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        ensure!(!path.is_symlink(), "unexpected symlink {}", path.display());
        if path.is_dir() {
            artifact_check(&path)?
        } else if path.extension().is_some_and(|ext| ext == "tep-artifact") {
            ensure!(
                path.with_extension("").is_file(),
                "missing file for {}",
                path.display()
            );
        } else {
            ensure!(
                artifact::matches_receipt(&path, None)?,
                "damaged component {}",
                path.display()
            );
        }
    }
    Ok(())
}
fn switch(default: &Path, prev: &Path, current: Option<String>, version: &str) -> Result<()> {
    if let Some(old) = current
        && old != version
    {
        write(prev, &old)?
    }
    write(default, version)
}
fn tree(source: &Path, dest: &Path) -> Result<()> {
    ensure!(
        !source.is_symlink() && !dest.is_symlink(),
        "unexpected symlink"
    );
    if source.is_file() {
        return copy(source, dest);
    }
    for item in fs::read_dir(source)? {
        let entry = item?;
        tree(&entry.path(), &dest.join(entry.file_name()))?;
    }
    Ok(())
}
pub fn components(op: Component) -> Result<i32> {
    let dir = home()?.join("components");
    let names = ["vscode", "docs", "playground"];
    if let Component::Add { name, .. } | Component::Remove { name } = &op {
        ensure!(
            names.contains(&name.as_str()),
            "use docs, playground or vscode"
        )
    }
    match op {
        Component::List => {
            for name in names {
                let path = dir.join(name);
                let found = path.is_dir() && fs::read_dir(&path)?.next().transpose()?.is_some();
                println!(
                    "{name} {}",
                    if found {
                        "installed"
                    } else {
                        "available locally with --from"
                    }
                )
            }
        }
        Component::Add { name, from } => {
            let path = dir.join(name);
            fs::create_dir_all(&path)?;
            ensure!(
                !path.canonicalize()?.starts_with(from.canonicalize()?),
                "component directory overlaps source"
            );
            if from.is_file() {
                copy(&from, &path.join(from.file_name().unwrap()))?
            } else {
                tree(&from, &path)?
            }
            artifact_check(&path)?;
        }
        Component::Remove { name } => remove_component(&dir.join(name))?,
    }
    Ok(0)
}
pub fn playground() -> Result<PathBuf> {
    Ok(home()?.join("components/playground"))
}
pub fn doctor() -> Result<i32> {
    println!("tep {} · {HOST}", env!("CARGO_PKG_VERSION"));
    let opt = Command::new("opt")
        .arg("--version")
        .output()
        .context("LLVM opt is required for native debug builds")?;
    ensure!(opt.status.success(), "could not query opt");
    let version = artifact::clang_version()?;
    println!(
        "{}",
        String::from_utf8_lossy(version)
            .lines()
            .next()
            .context("cannot query clang")?
    );
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("probe.tep");
    fs::write(&file, "fn main():\n    assert(2 + 2 == 4)\n")?;
    let status = Command::new(env::current_exe()?)
        .arg("run")
        .arg(file)
        .status()?;
    ensure!(status.success(), "native compile and run probe failed");
    println!(
        "Native compilation and execution passed · {} targets",
        tep_compiler::target::TARGETS.len()
    );
    Ok(0)
}
