//! Source-only archives. A sorted UTF-8 map gives reproducible bytes and a
//! small extraction surface. The same encoding is hashed on every cache read.
use super::*;
use std::io::Write;

const LIMIT: u64 = 32 * 1024 * 1024;
type Files = BTreeMap<String, String>;

fn allowed(path: &str) -> bool {
    if matches!(
        path,
        "tep.toml" | "README.md" | "LICENSE" | "LICENSE.md" | "LICENSE.txt"
    ) {
        return true;
    }
    let mut parts = path.split('/');
    matches!(parts.next(), Some("src" | "tests"))
        && (path.ends_with(".tep") || path.ends_with(".snap"))
        && path.len() <= 512
        && path.matches('/').count() <= 32
        && parts.all(|s| {
            let stem = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
            !s.is_empty()
                && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
                && !matches!(s, "." | "..")
                && !s.ends_with('.')
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        })
}
fn collect(root: &Path, path: &Path, files: &mut Files, left: &mut u64) -> Result<()> {
    for entry in fs::read_dir(path)? {
        let item = entry?;
        let p = item.path();
        let name = p
            .strip_prefix(root)?
            .to_str()
            .context("expected UTF-8 file name")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        let kind = item.file_type()?;
        ensure!(!kind.is_symlink(), "symlink in package: {name}");
        if kind.is_dir() {
            ensure!(name.matches('/').count() < 32, "too many directory levels");
            collect(root, &p, files, left)?;
        } else if name.ends_with(".tep") || name.ends_with(".snap") {
            ensure!(
                allowed(&name) && kind.is_file(),
                "unsupported source path: {name}"
            );
            *left = left
                .checked_sub(item.metadata()?.len())
                .context("package too large")?;
            files.insert(name, fs::read_to_string(p)?);
        }
    }
    Ok(())
}
pub(super) fn pack(root: &Path) -> Result<Vec<u8>> {
    let mut files = Files::new();
    let mut left = LIMIT;
    for name in [
        "tep.toml",
        "README.md",
        "LICENSE",
        "LICENSE.md",
        "LICENSE.txt",
        "src",
        "tests",
    ] {
        let p = root.join(name);
        ensure!(!p.is_symlink(), "refusing package symlink {name}");
        if p.try_exists()? {
            if matches!(name, "src" | "tests") {
                collect(root, &p, &mut files, &mut left)?;
            } else {
                ensure!(p.is_file(), "expected file at {name}");
                left = left
                    .checked_sub(p.metadata()?.len())
                    .context("package too large")?;
                files.insert(name.into(), fs::read_to_string(p)?);
            }
        }
    }
    encode(files)
}

fn encode(files: Files) -> Result<Vec<u8>> {
    ensure!(files.len() <= 8192, "too many files in package");
    ensure!(files.contains_key("tep.toml"), "missing manifest");
    ensure!(
        files.contains_key("src/main.tep") || files.contains_key("src/lib.tep"),
        "missing package source"
    );
    let bytes = serde_json::to_vec(&files)?;
    ensure!(bytes.len() as u64 <= LIMIT, "package exceeds 32 MiB");
    Ok(bytes)
}

fn extract(bytes: &[u8], dir: &Path) -> Result<()> {
    ensure!(bytes.len() as u64 <= LIMIT, "archive too large");
    let files: Files = serde_json::from_slice(bytes)?;
    ensure!(files.len() <= 8192, "too many files in package");
    for (key, source) in files {
        ensure!(allowed(&key), "unsafe archive entry {key}");
        let p = dir.join(key);
        fs::create_dir_all(p.parent().unwrap())?;
        fs::File::create_new(&p)?.write_all(source.as_bytes())?;
    }
    ensure!(pack(dir)? == bytes, "invalid or noncanonical package");
    Ok(())
}

pub(super) fn unpack(file: &Path, destination: &Path, checksum: Option<&str>) -> Result<()> {
    let metadata = fs::metadata(file)?;
    ensure!(
        metadata.is_file() && metadata.len() <= LIMIT,
        "expected a source archive of at most 32 MiB"
    );
    let bytes = fs::read(file)?;
    if let Some(expected) = checksum {
        ensure!(
            blake3::hash(&bytes) == blake3::Hash::from_hex(expected)?,
            "archive integrity mismatch"
        );
    }
    // Check every entry before exposing any files at the requested path.
    let tmp = tempfile::tempdir()?;
    extract(&bytes, tmp.path())?;
    manifest(tmp.path())?.portable()?;
    fs::create_dir(destination).context("destination must be a new directory")?;
    extract(&bytes, destination)?;
    println!("{}  {}", blake3::hash(&bytes), destination.display());
    Ok(())
}

pub(super) fn validate(root: &Path, publishing: bool, list: bool) -> Result<(Manifest, Vec<u8>)> {
    let bytes = pack(root)?;
    let files: Files = serde_json::from_slice(&bytes)?;
    let m: Manifest = toml::from_str(&files["tep.toml"])?;
    ensure!(valid_name(&m.package.name), "invalid package name");
    Version::parse(&m.package.version)?;
    if publishing {
        ensure!(
            [&m.package.description, &m.package.license]
                .iter()
                .all(|s| s.as_ref().is_some_and(|v| !v.trim().is_empty()
                    && v.len() <= 1024
                    && !v.chars().any(char::is_control))),
            "publish requires package.description and package.license"
        );
    }
    m.portable()?;
    if list {
        for name in files.keys() {
            println!("{name}");
        }
    } else {
        let tmp = tempfile::tempdir()?;
        extract(&bytes, tmp.path())?;
        let status = Command::new(std::env::current_exe()?)
            .current_dir(tmp.path())
            .env_remove("TEP_TOKEN")
            .arg("check")
            .status()?;
        ensure!(status.success(), "archive did not pass tep check");
        let build = root.join("build");
        let out = build.join("package");
        ensure!(
            !build.is_symlink() && !out.is_symlink(),
            "unsafe package output directory"
        );
        fs::create_dir_all(&out)?;
        let file = out.join(format!("{}-{}.tepkg", m.package.name, m.package.version));
        let mut temp = tempfile::NamedTempFile::new_in(&out)?;
        temp.write_all(&bytes)?;
        temp.persist(&file)?;
        println!("{}  {}", blake3::hash(&bytes), file.display());
    }
    Ok((m, bytes))
}

fn cache(root: &Path, source: &str, digest: &str, vendor: bool) -> Result<PathBuf> {
    blake3::Hash::from_hex(digest)?;
    let dir = if vendor {
        root.join("vendor")
    } else {
        registry::home()?.join("cache")
    };
    Ok(dir
        .join(blake3::hash(source.as_bytes()).to_hex().as_str())
        .join(digest))
}
fn verify(path: &Path, digest: &str) -> Result<PathBuf> {
    ensure!(
        !path.is_symlink() && blake3::hash(&pack(path)?) == blake3::Hash::from_hex(digest)?,
        "package integrity mismatch in {}",
        path.display()
    );
    Ok(path.canonicalize()?)
}
pub(super) fn cached(root: &Path, source: &str, digest: &str) -> Result<Option<PathBuf>> {
    for vendor in [true, false] {
        let dir = cache(root, source, digest, vendor)?;
        if dir.try_exists()? {
            return verify(&dir, digest).map(Some);
        }
    }
    Ok(None)
}
pub(super) fn install(
    root: &Path,
    source: &str,
    digest: &str,
    bytes: &[u8],
    vendor: bool,
) -> Result<PathBuf> {
    ensure!(
        blake3::hash(bytes) == blake3::Hash::from_hex(digest)?,
        "package integrity mismatch"
    );
    let dir = cache(root, source, digest, vendor)?;
    let parent = dir.parent().unwrap();
    ensure!(
        !parent.is_symlink() && !parent.parent().unwrap().is_symlink(),
        "unsafe cache directory"
    );
    fs::create_dir_all(parent)?;
    if !dir.try_exists()? {
        let tmp = tempfile::tempdir_in(parent)?;
        extract(bytes, tmp.path())?;
        if let Err(e) = fs::rename(tmp.path(), &dir)
            && !dir.is_dir()
        {
            return Err(e.into());
        }
    }
    verify(&dir, digest)
}

pub fn vendor(g: &Graph) -> Result<()> {
    for (dir, n) in &g.nodes {
        if let Some(digest) = &n.checksum {
            install(&g.root, &n.source, digest, &pack(dir)?, true)?;
            println!("Vendored {} {}", n.name, n.version);
        }
    }
    Ok(())
}

/// Read blobs directly, without checkout filters, hooks, LFS or submodules.
pub(super) fn git(url: &str, rev: &str) -> Result<(String, Vec<u8>)> {
    ensure!(
        !rev.is_empty()
            && !rev.starts_with('-')
            && rev
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b)),
        "invalid Git revision"
    );
    let tmp = tempfile::tempdir()?;
    let git = |args: &[&str]| -> Result<Vec<u8>> {
        let out = Command::new("git")
            .current_dir(tmp.path())
            .env(
                "GIT_ALLOW_PROTOCOL",
                if url.starts_with("https://") {
                    "https"
                } else {
                    "file"
                },
            )
            .env("GIT_TERMINAL_PROMPT", "0")
            .env_remove("TEP_TOKEN")
            .args(args)
            .output()
            .context("Git is required for Git dependencies")?;
        ensure!(
            out.status.success(),
            "git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(out.stdout)
    };
    git(&["clone", "--bare", "--no-local", "--quiet", "--", url, "."])?;
    let commit = String::from_utf8(git(&[
        "rev-parse",
        "--verify",
        "--end-of-options",
        &format!("{rev}^{{commit}}"),
    ])?)?
    .trim()
    .to_owned();
    let mut files = Files::new();
    let entries = git(&["ls-tree", "-rlz", &commit])?;
    let mut left = LIMIT;
    for row in entries.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let (header, name) = std::str::from_utf8(row)?
            .split_once('\t')
            .context("bad Git tree")?;
        if !allowed(name) {
            continue;
        }
        let fields: Vec<_> = header.split_whitespace().collect();
        ensure!(
            fields.len() == 4 && matches!(fields[0], "100644" | "100755"),
            "unsupported Git tree entry {name}"
        );
        left = left
            .checked_sub(fields[3].parse()?)
            .context("Git package too large")?;
        files.insert(
            name.into(),
            String::from_utf8(git(&["cat-file", "blob", fields[2]])?)?,
        );
    }
    Ok((commit, encode(files)?))
}
