//! Identity of the package-managed host toolchain. Shared with build.rs.
//! User-writable tools never qualify. On Linux, restoring mtime cannot
//! restore a file's change time or the identity of a replaced inode.
#[cfg(target_os = "linux")]
pub fn system_snapshot(files: &str) -> Option<blake3::Hash> {
    use std::{fs, os::unix::fs::MetadataExt, path::Path};
    if files.is_empty() {
        return None;
    }
    let mut hash = blake3::Hasher::new();
    for name in files.lines() {
        let path = Path::new(name);
        let meta = fs::metadata(path).ok()?;
        if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
            return None;
        }
        hash.update(name.as_bytes());
        hash.update(&[0]);
        for n in [
            meta.dev(),
            meta.ino(),
            meta.len(),
            meta.ctime() as u64,
            meta.ctime_nsec() as u64,
        ] {
            hash.update(&n.to_le_bytes());
        }
        // Direct tools are small. System libraries, startup objects and
        // archives are bound to the trusted package file generation.
        if path.parent() == Some(Path::new("/usr/bin")) && meta.is_file() {
            hash.update_reader(fs::File::open(path).ok()?).ok()?;
        }
    }
    Some(hash.finalize())
}

#[cfg(not(target_os = "linux"))]
pub fn system_snapshot(_: &str) -> Option<blake3::Hash> {
    None
}
