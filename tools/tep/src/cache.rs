//! Receipted pre-frontend incremental fingerprint cache for project builds.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::IsTerminal;

#[derive(Serialize, Deserialize)]
struct CachedWarning {
    json: serde_json::Value,
    plain: String,
    color: String,
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    fingerprint: String,
    artifact_key: String,
    header_path: Option<PathBuf>,
    header_key: Option<String>,
    libs: Vec<String>,
    sources: BTreeMap<PathBuf, String>,
    warnings: Vec<CachedWarning>,
}

pub(super) struct CacheKey {
    pub path: PathBuf,
    pub fingerprint: String,
}

impl CacheKey {
    pub fn compute(
        common: &Common,
        graph: &Graph,
        file: &Path,
        output_path: &Path,
        emit: Option<Emit>,
        executable: bool,
    ) -> Result<Self> {
        let profile = common.profile();
        let mut id_hash = blake3::Hasher::new();
        id_hash.update(file.as_os_str().as_encoded_bytes());
        id_hash.update(b"\0");
        id_hash.update(output_path.as_os_str().as_encoded_bytes());
        id_hash.update(b"\0");
        id_hash.update(format!("{emit:?}").as_bytes());
        id_hash.update(b"\0");
        id_hash.update(profile.as_bytes());
        let id = id_hash.finalize().to_hex();

        let path = common
            .project
            .build_root(graph)
            .join(HOST)
            .join(profile)
            .join("incremental")
            .join(format!("{id}.json"));

        let mut fp = blake3::Hasher::new();
        fp.update(env!("CARGO_PKG_VERSION").as_bytes());
        fp.update(b"\0");
        fp.update(artifact::host_object_digest().as_bytes());
        fp.update(b"\0");
        fp.update(artifact::clang_version()?);
        fp.update(b"\0");
        fp.update(format!("{:?}", graph.nodes).as_bytes());
        fp.update(b"\0");
        fp.update(profile.as_bytes());
        fp.update(b"\0");
        fp.update(format!("{emit:?}").as_bytes());
        fp.update(b"\0");
        fp.update(&[u8::from(executable)]);
        fp.update(b"\0");
        fp.update(file.as_os_str().as_encoded_bytes());
        fp.update(b"\0");
        fp.update(output_path.as_os_str().as_encoded_bytes());

        Ok(Self {
            path,
            fingerprint: fp.finalize().to_hex().to_string(),
        })
    }

    pub fn try_hit(&self, output_path: &Path, kind: Artifact, common: &Common) -> Result<bool> {
        if !artifact::matches_receipt(&self.path, None)? {
            return Ok(false);
        }
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(_) => return Ok(false),
        };
        let entry: CacheEntry = match serde_json::from_str(&text) {
            Ok(e) => e,
            Err(_) => return Ok(false),
        };
        if entry.fingerprint != self.fingerprint || entry.sources.is_empty() {
            return Ok(false);
        }
        let reuse =
            entry.libs.is_empty() || !matches!(kind, Artifact::Executable | Artifact::Shared);
        if !reuse {
            return Ok(false);
        }
        if !artifact::matches_receipt(output_path, Some(&entry.artifact_key))? {
            return Ok(false);
        }
        if let (Some(hp), Some(hk)) = (&entry.header_path, &entry.header_key)
            && !artifact::matches_receipt(hp, Some(hk))?
        {
            return Ok(false);
        }
        for (src, expected) in &entry.sources {
            match artifact::file_digest(src) {
                Ok(actual) if &actual == expected => {}
                _ => return Ok(false),
            }
        }
        let use_color =
            common.color == "always" || common.color == "auto" && std::io::stderr().is_terminal();
        for w in &entry.warnings {
            if common.message_format == "json" {
                println!("{}", w.json);
            } else if use_color {
                eprint!("{}", w.color);
            } else {
                eprint!("{}", w.plain);
            }
        }
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn store(
        &self,
        artifact_key: &str,
        header: Option<(&Path, &str)>,
        libs: &[String],
        db: &Sources,
        config: &tep_compiler::Config,
        warnings: &[Diagnostic],
    ) -> Result<()> {
        let mut sources = BTreeMap::new();
        for (id, src) in db.0.iter().enumerate() {
            if config.library_files.contains(&id) {
                continue;
            }
            if let Ok(digest) = artifact::file_digest(&src.path) {
                sources.insert(src.path.clone(), digest);
            }
        }
        if sources.is_empty() {
            return Ok(());
        }
        let cached_warnings: Vec<CachedWarning> = warnings
            .iter()
            .map(|d| CachedWarning {
                json: d.json(db),
                plain: d.render(db, false),
                color: d.render(db, true),
            })
            .collect();
        let entry = CacheEntry {
            fingerprint: self.fingerprint.clone(),
            artifact_key: artifact_key.to_owned(),
            header_path: header.map(|(p, _)| p.to_path_buf()),
            header_key: header.map(|(_, k)| k.to_owned()),
            libs: libs.to_vec(),
            sources,
            warnings: cached_warnings,
        };
        let encoded = serde_json::to_vec(&entry)?;
        let key = blake3::hash(&encoded).to_hex().to_string();
        artifact::publish(&self.path, &key, true, |tmp| Ok(fs::write(tmp, &encoded)?))?;
        Ok(())
    }
}
