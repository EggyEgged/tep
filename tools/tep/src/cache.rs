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
    layouts: BTreeMap<PathBuf, String>,
    probes: BTreeMap<PathBuf, Option<PathBuf>>,
    warnings: Vec<CachedWarning>,
}

/// A small, conservative equivalence class for trivia edits. Keep the full
/// prefix through the final logical newline byte-for-byte, except for ordinary
/// comment bodies of identical length. Lexer errors always disqualify a file.
/// This preserves token boundaries, line starts, indentation and debug columns.
/// Only blank and ordinary comment lines may follow the last logical newline.
pub(super) fn layout_key(
    src: &tep_frontend::Source,
    tokens: &[tep_frontend::Token],
    digest: blake3::Hash,
) -> Option<String> {
    use tep_frontend::Kind;
    let bytes = src.text.as_bytes();
    if bytes.len() > 128 * 1024 || src.text.starts_with('\u{feff}') {
        return None;
    }
    let end = tokens.iter().rev().find(|t| t.kind == Kind::Nl)?.span.end;
    if end == 0 || bytes[end - 1] != b'\n' {
        return None;
    }
    let mut hash = blake3::Hasher::new();
    let mut pos = 0;
    for token in tokens {
        if matches!(token.kind, Kind::Doc | Kind::Format)
            || matches!(token.raw.as_str(), "macro" | "!")
        {
            return None;
        }
        if token.kind == Kind::Comment && token.span.start < end {
            if !token.raw.bytes().all(|c| (0x20..0x7f).contains(&c)) {
                return None;
            }
            hash.update(&bytes[pos..token.span.start]);
            // NUL is rejected by the lexer, so this cannot match source text.
            hash.update(&[0]);
            hash.update(&token.raw.len().to_le_bytes());
            pos = token.span.end;
        }
    }
    if pos == 0 && end == bytes.len() {
        return Some(digest.to_hex().to_string());
    }
    hash.update(&bytes[pos..end]);
    Some(hash.finalize().to_hex().to_string())
}

fn same_layout(path: &Path, expected: &str) -> bool {
    if !path.metadata().is_ok_and(|meta| meta.len() <= 128 * 1024) {
        return false;
    }
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    if text.len() > 128 * 1024 {
        return false;
    }
    let src = tep_frontend::Source::new(0, path, text);
    let (tokens, errors) = lex(&src);
    errors.is_empty()
        && layout_key(&src, &tokens, blake3::hash(src.text.as_bytes())).as_deref() == Some(expected)
}

pub(super) struct CacheKey {
    pub path: PathBuf,
    pub fingerprint: String,
    pub identity: target::Identity,
}

fn single_cache_dir_from(xdg: Option<OsString>, home: Option<OsString>, temp: PathBuf) -> PathBuf {
    if let Some(base) = xdg.filter(|s| !s.is_empty()) {
        PathBuf::from(base).join("tep").join("incremental")
    } else if let Some(base) = home.filter(|s| !s.is_empty()) {
        PathBuf::from(base)
            .join(".cache")
            .join("tep")
            .join("incremental")
    } else {
        temp.join("tep").join("incremental")
    }
}

pub fn single_cache_dir() -> PathBuf {
    single_cache_dir_from(
        std::env::var_os("XDG_CACHE_HOME"),
        std::env::var_os("HOME"),
        std::env::temp_dir(),
    )
}

fn canonical_like(path: &Path) -> PathBuf {
    if let Ok(canon) = path.canonicalize() {
        return canon;
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if let Ok(canon_dir) = dir.canonicalize() {
            return canon_dir.join(name);
        }
    }
    path.to_path_buf()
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
        let dir = common
            .project
            .build_root(graph)
            .join(common.spec().triple)
            .join(common.profile())
            .join("incremental");
        Self::compute_in(
            dir,
            common,
            Some(graph),
            file,
            output_path,
            emit,
            executable,
        )
    }

    pub fn compute_single(
        common: &Common,
        file: &Path,
        output_path: &Path,
        emit: Option<Emit>,
        executable: bool,
    ) -> Result<Self> {
        let file = canonical_like(file);
        let output = canonical_like(output_path);
        Self::compute_in(
            single_cache_dir().join(common.spec().triple),
            common,
            None,
            &file,
            &output,
            emit,
            executable,
        )
    }

    fn compute_in(
        dir: PathBuf,
        common: &Common,
        graph: Option<&Graph>,
        file: &Path,
        output_path: &Path,
        emit: Option<Emit>,
        executable: bool,
    ) -> Result<Self> {
        let _phase = tep_frontend::profile::scope("cache_key");
        let profile = common.profile();
        let mut id_hash = blake3::Hasher::new();
        id_hash.update(if graph.is_some() {
            b"project\0"
        } else {
            b"single\0\0"
        });
        id_hash.update(file.as_os_str().as_encoded_bytes());
        id_hash.update(b"\0");
        id_hash.update(output_path.as_os_str().as_encoded_bytes());
        id_hash.update(b"\0");
        id_hash.update(format!("{emit:?}").as_bytes());
        id_hash.update(b"\0");
        id_hash.update(profile.as_bytes());
        let id = id_hash.finalize().to_hex();

        let path = dir.join(format!("{id}.json"));

        let mut fp = blake3::Hasher::new();
        fp.update(if graph.is_some() {
            b"project\0"
        } else {
            b"single\0\0"
        });
        fp.update(env!("CARGO_PKG_VERSION").as_bytes());
        let identity = common.identity();
        fp.update(identity.key.as_bytes());
        fp.update(b"\0");
        fp.update(artifact::host_object_digest().as_bytes());
        fp.update(b"\0");
        if let Some(g) = graph {
            fp.update(format!("{:?}", g.nodes).as_bytes());
        }
        fp.update(b"\0");
        fp.update(profile.as_bytes());
        fp.update(format!("{:?}", common.cfg).as_bytes());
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
            identity,
        })
    }

    pub fn try_hit(&self, output_path: &Path, kind: Artifact, common: &Common) -> Result<bool> {
        let _phase = tep_frontend::profile::scope("cache_lookup");
        tep_frontend::profile::count("cache_lookups", 1);
        if !self.identity.supports(kind) {
            return Ok(false);
        }
        // Parse exactly the bytes whose receipt we verified. Concurrent
        // publishers may replace a file in between two independent reads.
        let Some(bytes) = artifact::read_cache(&self.path) else {
            return Ok(false);
        };
        let entry: CacheEntry = match serde_json::from_slice(&bytes) {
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
        for (path, resolved) in &entry.probes {
            match resolved {
                Some(original)
                    if path.is_file() && path.canonicalize().as_ref().ok() == Some(original) => {}
                None if !path.is_file() => {}
                _ => return Ok(false),
            }
        }
        for (src, expected) in &entry.sources {
            match artifact::file_digest(src) {
                Ok(actual) if &actual == expected => {}
                Ok(_)
                    if entry.warnings.is_empty()
                        && entry
                            .layouts
                            .get(src)
                            .is_some_and(|key| same_layout(src, key)) =>
                {
                    tep_frontend::profile::count("trivia_hits", 1);
                }
                _ => return Ok(false),
            }
        }
        // Validate potentially large outputs only after the inexpensive
        // dependency checks have succeeded.
        if !artifact::matches_receipt(output_path, Some(&entry.artifact_key))? {
            return Ok(false);
        }
        match (&entry.header_path, &entry.header_key) {
            (Some(path), Some(key)) if artifact::matches_receipt(path, Some(key))? => {}
            (None, None) => {}
            _ => return Ok(false),
        }
        tep_frontend::profile::count("cache_hits", 1);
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
        probes: &BTreeMap<PathBuf, Option<PathBuf>>,
        layouts: &BTreeMap<usize, String>,
    ) -> Result<()> {
        let _phase = tep_frontend::profile::scope("cache_store");
        let mut sources = BTreeMap::new();
        for (id, src) in db.0.iter().enumerate() {
            if config.library_files.contains(&id) {
                continue;
            }
            // Hash the exact bytes which produced the artifact. Re-reading a
            // concurrently edited module here could falsely mark it fresh.
            let digest = blake3::hash(src.text.as_bytes()).to_hex().to_string();
            sources.insert(src.path.clone(), digest);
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
            probes: probes.clone(),
            layouts: layouts
                .iter()
                .map(|(id, key)| (db[*id].path.clone(), key.clone()))
                .collect(),
            warnings: cached_warnings,
        };
        let encoded = serde_json::to_vec(&entry)?;
        let key = blake3::hash(&encoded).to_hex().to_string();
        // Metadata is optional. An interrupted write or a user file in its
        // place must neither block a successful build nor be overwritten.
        if artifact::publish(&self.path, &key, true, |tmp| Ok(fs::write(tmp, &encoded)?)).is_err() {
            tep_frontend::profile::count("cache_store_failures", 1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_common() -> Common {
        Common {
            cfg: vec![],
            file: None,
            project: Project {
                package: None,
                workspace_output: None,
                selected: None,
                target: vec![],
                manifest_path: None,
                locked: false,
                offline: false,
                frozen: false,
                ..Project::default()
            },
            lib: false,
            board: None,
            tools: Default::default(),
            target_cpu: None,
            optimizations: Default::default(),
            release: false,
            profile: None,
            message_format: "human".into(),
            color: "never".into(),
            verbose: false,
        }
    }

    #[test]
    fn single_cache_dir_prefers_xdg_then_home_then_temp() {
        let xdg = single_cache_dir_from(
            Some("/xdg".into()),
            Some("/home/u".into()),
            PathBuf::from("/tmp"),
        );
        assert_eq!(xdg, PathBuf::from("/xdg/tep/incremental"));

        let home = single_cache_dir_from(
            Some("".into()),
            Some("/home/u".into()),
            PathBuf::from("/tmp"),
        );
        assert_eq!(home, PathBuf::from("/home/u/.cache/tep/incremental"));

        let temp = single_cache_dir_from(None, None, PathBuf::from("/tmp"));
        assert_eq!(temp, PathBuf::from("/tmp/tep/incremental"));
    }

    #[test]
    fn single_file_cache_hit_and_invalidation() {
        let temp = tempfile::tempdir().unwrap();
        let src_dir = temp.path().join("src");
        let cache_dir = temp.path().join("cache");
        fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("prog.tep");
        let out = src_dir.join("prog");
        fs::write(&src, "fn main():\n    print(1)\n").unwrap();

        let common = test_common();
        let ck =
            CacheKey::compute_in(cache_dir.clone(), &common, None, &src, &out, None, true).unwrap();
        assert!(ck.path.starts_with(&cache_dir));
        assert!(!ck.try_hit(&out, Artifact::Object, &common).unwrap());

        let artifact_key = blake3::hash(b"bin-v1").to_hex().to_string();
        artifact::publish(&out, &artifact_key, true, |p| {
            fs::write(p, b"bin-v1")?;
            Ok(())
        })
        .unwrap();

        let mut db = Sources::default();
        db.add_bytes(&src, fs::read(&src).unwrap()).unwrap();
        ck.store(
            &artifact_key,
            None,
            &[],
            &db,
            &tep_compiler::Config::default(),
            &[],
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(ck.try_hit(&out, Artifact::Object, &common).unwrap());

        // Modifying source invalidates the entry.
        fs::write(&src, "fn main():\n    print(2)\n").unwrap();
        assert!(!ck.try_hit(&out, Artifact::Object, &common).unwrap());

        // Restoring source restores the hit; corrupting the artifact invalidates it.
        fs::write(&src, "fn main():\n    print(1)\n").unwrap();
        assert!(ck.try_hit(&out, Artifact::Object, &common).unwrap());
        fs::write(&out, b"tampered").unwrap();
        assert!(!ck.try_hit(&out, Artifact::Object, &common).unwrap());
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    fn signature(s: &str) -> Option<String> {
        let src = tep_frontend::Source::new(0, "test.tep", s);
        let (tokens, errors) = lex(&src);
        if !errors.is_empty() {
            return None;
        }
        layout_key(&src, &tokens, blake3::hash(s.as_bytes()))
    }

    #[test]
    fn only_layout_equivalent_ordinary_comments_match() {
        let s = "# aaa\nfn main():\n    print(\"# red\")\n";
        let expected = signature(s);
        assert!(expected.is_some());
        assert_eq!(signature(&s.replace("aaa", "bbb")), expected);
        assert_eq!(signature(&format!("{s}# 🍋\n  \n")), expected);
        for alt in [
            s.replace("red", "tan"),
            s.replace("aaa", "more"),
            s.replace("aaa", "x\n "),
            format!("\n{s}"),
            format!("{s}invalid\n"),
        ] {
            assert_ne!(signature(&alt), expected);
        }
        for rejected in [
            format!("{s}#\0\n"),
            format!("\u{feff}{s}"),
            format!("{s}## documentation\n"),
            s.replace("print(", "print!("),
            s.replace("print(", "print(f"),
        ] {
            assert_eq!(signature(&rejected), None);
        }
    }
}
