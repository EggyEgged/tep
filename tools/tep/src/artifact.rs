//! Only replace an existing artifact if its previous content still matches our receipt.
use super::Emit;
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// An opaque driver or a custom search path may select untracked inputs.
pub fn can_reuse(common: &super::Common, kind: tep_llvm::Artifact) -> bool {
    use tep_llvm::Artifact;
    // CPU features, external profile bytes, LLVM linker and local runtime
    // headers are outside the trusted installation snapshot.
    if common.optimizations.external_inputs() {
        return false;
    }
    let linked = matches!(
        kind,
        Artifact::Executable | Artifact::Shared | Artifact::Static
    );
    if linked && (common.spec().triple != tep_llvm::HOST || common.tools.linker.is_some()) {
        return false;
    }
    // Do not assume that a PATH wrapper follows Clang's version or that
    // user-provided driver configuration is independent of external files.
    #[cfg(target_os = "linux")]
    if ["clang", "ld", "opt", "llvm-ar"].iter().any(|name| {
        tep_llvm::find(name).is_some_and(|p| {
            use std::os::unix::fs::MetadataExt;
            !p.metadata()
                .is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0)
        })
    }) {
        return false;
    }
    // Cargo normally supplies LD_LIBRARY_PATH. Empty build directories
    // are harmless, but an alternate copy of a toolchain DSO is not.
    #[cfg(target_os = "linux")]
    if let Some(paths) = std::env::var_os("LD_LIBRARY_PATH") {
        let files = include_str!(concat!(env!("OUT_DIR"), "/native.txt"));
        if std::env::split_paths(&paths).any(|dir| {
            files
                .lines()
                .filter(|path| path.contains(".so"))
                .filter_map(|path| Path::new(path).file_name())
                .any(|name| dir.join(name).is_file())
        }) {
            return false;
        }
    }
    if std::env::var_os("HOME").is_some_and(|dir| Path::new(&dir).join(".config/clang").is_dir()) {
        return false;
    }
    let env = [
        "TEP_CLANG",
        "LIBRARY_PATH",
        "COMPILER_PATH",
        "GCC_EXEC_PREFIX",
        "LD_PRELOAD",
        "LD_AUDIT",
        "CLANG_CONFIG_FILE",
        "CPATH",
        "C_INCLUDE_PATH",
        "CCC_OVERRIDE_OPTIONS",
        "CLANG_CONFIG_FILE_USER_DIR",
        "CLANG_CONFIG_FILE_SYSTEM_DIR",
    ];
    !env.iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
}

/// Cache entries use the same digest for both the artifact key and content.
/// Do not authenticate one version and then open another for deserialization.
pub fn read_cache(path: &Path) -> Option<Vec<u8>> {
    let record = receipt(path);
    if path.is_symlink() || record.is_symlink() || !path.is_file() || !record.is_file() {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let key = blake3::hash(&bytes).to_hex();
    (fs::read_to_string(record).ok()? == format!("tep-v1 {key} {key}\n")).then_some(bytes)
}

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
    let _phase = tep_frontend::profile::scope("file_digest");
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
    hash.update(env!("TEP_BUILD_ID").as_bytes());
    Ok(hash.finalize().to_hex().to_string())
}
pub fn matches_receipt(path: &Path, expected_key: Option<&str>) -> Result<bool> {
    let _phase = tep_frontend::profile::scope("artifact_validation");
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
    // Coordinate competing writers to a product/receipt pair. Keep Clang and
    // the linker outside this short critical section, and validate the current
    // destination again after staging.
    let current = || -> Result<bool> {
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
        Ok(false)
    };
    #[cfg(unix)]
    let lock = fs::File::open(parent)?;
    #[cfg(unix)]
    lock.lock_shared()?;
    if current()? {
        return Ok(true);
    }
    #[cfg(unix)]
    lock.unlock()?;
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
    #[cfg(unix)]
    lock.lock()?;
    if current()? {
        return Ok(true);
    }
    let record = receipt(path);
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
