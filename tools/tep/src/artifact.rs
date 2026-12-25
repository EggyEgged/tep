//! Only replace an existing artifact if its previous content still matches our receipt.
use super::Emit;
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub fn file_digest(path: &Path) -> Result<String> {
    digest(path)
}
pub fn host_object_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| blake3::hash(tep_llvm::HOST_OBJECT).to_hex().to_string())
}
pub fn clang_version() -> Result<&'static [u8]> {
    static VERSION: OnceLock<Vec<u8>> = OnceLock::new();
    if let Some(bytes) = VERSION.get() {
        return Ok(bytes.as_slice());
    }
    let version = tep_llvm::clang().arg("--version").output()?;
    Ok(VERSION.get_or_init(|| version.stdout).as_slice())
}
fn digest(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = blake3::Hasher::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().to_hex().to_string())
}
pub fn key(ir: &str, profile: &str, emit: Option<Emit>) -> Result<String> {
    let mut hash = blake3::Hasher::new();
    hash.update(ir.as_bytes());
    hash.update(profile.as_bytes());
    hash.update(format!("{emit:?}").as_bytes());
    hash.update(host_object_digest().as_bytes());
    hash.update(env!("CARGO_PKG_VERSION").as_bytes());
    hash.update(clang_version()?);
    Ok(hash.finalize().to_hex().to_string())
}
pub fn matches_receipt(path: &Path, expected_key: Option<&str>) -> Result<bool> {
    let record = receipt(path);
    if path.is_symlink() || record.is_symlink() || !path.is_file() || !record.is_file() {
        return Ok(false);
    }
    let content = fs::read_to_string(&record)?;
    if !content.starts_with("tep-v1 ") {
        return Ok(false);
    }
    let hash = digest(path)?;
    Ok(match expected_key {
        Some(key) => content == format!("tep-v1 {key} {hash}\n"),
        None => content.ends_with(&format!(" {hash}\n")),
    })
}
pub fn receipt(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tep-artifact");
    name.into()
}
pub fn build(path: &Path, key: &str, write: impl FnOnce(&Path) -> Result<()>) -> Result<bool> {
    publish(path, key, true, write)
}
pub fn publish(
    path: &Path,
    key: &str,
    reuse: bool,
    write: impl FnOnce(&Path) -> Result<()>,
) -> Result<bool> {
    let parent = path
        .parent()
        .filter(|s| !s.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let record = receipt(path);
    if path.is_symlink() || record.is_symlink() {
        bail!("refusing to overwrite symbolic link at {}", path.display())
    }
    let previous = if record.try_exists()? {
        let text = fs::read_to_string(&record)?;
        if !text.starts_with("tep-v1 ") {
            bail!("unrecognized receipt at {}", record.display())
        }
        Some(text)
    } else {
        None
    };
    if path.try_exists()? {
        let Some(prev) = previous.as_ref() else {
            bail!("refusing to overwrite unrelated file {}", path.display())
        };
        let hash = digest(path)?;
        if !prev.ends_with(&format!(" {hash}\n")) {
            bail!(
                "artifact was edited outside tep, refusing to overwrite {}",
                path.display()
            )
        }
        if reuse && prev == &format!("tep-v1 {key} {hash}\n") {
            return Ok(true);
        }
    }
    let staging = tempfile::tempdir_in(parent)?;
    // Linkers encode the DLL basename in the export table. Stage with the
    // destination filename, isolated from the receipt and any linker sidecars.
    let product = staging.path().join("product");
    fs::create_dir(&product)?;
    let temp = product.join(path.file_name().context("missing output filename")?);
    write(&temp)?;
    let hash = digest(&temp)?;
    let meta = staging.path().join("receipt");
    fs::write(&meta, format!("tep-v1 {key} {hash}\n"))?;
    fs::rename(&temp, path).with_context(|| format!("cannot install {}", path.display()))?;
    fs::rename(meta, record)?;
    Ok(false)
}

pub fn clean(dir: &Path) -> Result<()> {
    if dir.is_symlink() || !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            clean(&path)?;
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let record = receipt(&path);
        if record.is_symlink() || !record.is_file() {
            continue;
        }
        let content = fs::read_to_string(&record)?;
        if content.starts_with("tep-v1 ") && content.ends_with(&format!(" {}\n", digest(&path)?)) {
            fs::remove_file(path)?;
            fs::remove_file(record)?;
        }
    }
    Ok(())
}
