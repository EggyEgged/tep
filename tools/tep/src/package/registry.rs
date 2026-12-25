//! A filesystem registry for a trusted local user. Writes take an exclusive
//! lock and replace one JSON index atomically. The HTTP view is read-only.
use super::*;
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::Duration,
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Release {
    pub checksum: String,
    pub withdrawn: bool,
    pub description: String,
    pub license: String,
    pub downloads: u64,
}
#[derive(Default, Serialize, Deserialize)]
struct Entry {
    owner: String,
    releases: BTreeMap<String, Release>,
}
#[derive(Default, Serialize, Deserialize)]
struct Index {
    tokens: BTreeMap<String, String>,
    packages: BTreeMap<String, Entry>,
}
impl Index {
    fn authenticate(&self) -> Result<String> {
        let token = env::var("TEP_TOKEN").context("set TEP_TOKEN to a local registry token")?;
        let hash = blake3::hash(token.as_bytes());
        for (user, stored) in &self.tokens {
            if hash == blake3::Hash::from_hex(stored)? {
                return Ok(user.clone());
            }
        }
        bail!("invalid registry token")
    }
    fn issue(&mut self, user: &str) -> Result<String> {
        ensure!(
            valid_name(user) && !self.tokens.contains_key(user),
            "expected an unused lowercase user name"
        );
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("cannot generate token: {e}"))?;
        let token = blake3::Hash::from_bytes(bytes).to_hex().to_string();
        self.tokens.insert(
            user.into(),
            blake3::hash(token.as_bytes()).to_hex().to_string(),
        );
        Ok(token)
    }
}

pub(super) fn home() -> Result<PathBuf> {
    env::var_os("TEP_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".tep")))
        .context("set TEP_HOME for the local cache")
}

pub(super) struct Registry(PathBuf);
impl Registry {
    pub fn open(name: &str) -> Result<Self> {
        ensure!(valid_name(name), "invalid registry name '{name}'");
        let path = if name == "local" {
            match env::var_os("TEP_REGISTRY") {
                Some(p) => PathBuf::from(p),
                None => home()?.join("registry"),
            }
        } else {
            let key = format!("TEP_REGISTRY_{}", name.to_ascii_uppercase());
            PathBuf::from(
                env::var_os(&key)
                    .with_context(|| format!("set {key} to the registry directory"))?,
            )
        };
        ensure!(path.is_absolute(), "use an absolute registry directory");
        Ok(Self(path))
    }
    fn read(&self) -> Result<Index> {
        let path = self.0.join("index.json");
        Ok(serde_json::from_slice(&fs::read(&path).with_context(
            || format!("cannot read {}, run 'tep registry init'", path.display()),
        )?)?)
    }
    fn write<T>(&self, init: bool, change: impl FnOnce(&mut Index) -> Result<T>) -> Result<T> {
        if init {
            fs::create_dir_all(&self.0)?;
        }
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.0.join(".lock"))?;
        lock.lock()?;
        let path = self.0.join("index.json");
        let mut index = if init {
            ensure!(!path.try_exists()?, "registry already initialized");
            Index::default()
        } else {
            self.read()?
        };
        let result = change(&mut index)?;
        let mut next = tempfile::NamedTempFile::new_in(&self.0)?;
        serde_json::to_writer_pretty(&mut next, &index)?;
        next.as_file().sync_all()?;
        next.persist(path)?;
        Ok(result)
    }
    pub fn versions(&self, name: &str) -> Result<Vec<(Version, Release)>> {
        let mut index = self.read()?;
        let entry = index
            .packages
            .remove(name)
            .with_context(|| format!("no package '{name}' in {}", self.0.display()))?;
        Self::sorted(entry)
    }
    fn sorted(entry: Entry) -> Result<Vec<(Version, Release)>> {
        let mut versions = entry
            .releases
            .into_iter()
            .map(|(k, r)| Ok((Version::parse(&k)?, r)))
            .collect::<Result<Vec<_>>>()?;
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(versions)
    }
    fn archive(&self, digest: &str) -> Result<Vec<u8>> {
        let hash = blake3::Hash::from_hex(digest)?;
        let p = self.0.join(format!("{hash}.tepkg"));
        ensure!(
            fs::metadata(&p)?.len() <= 32 * 1024 * 1024,
            "registry archive too large"
        );
        let bytes = fs::read(p)?;
        ensure!(
            blake3::hash(&bytes) == hash,
            "registry archive integrity mismatch"
        );
        Ok(bytes)
    }
    pub fn fetch(&self, name: &str, version: &str, digest: &str) -> Result<Vec<u8>> {
        let bytes = self.archive(digest)?;
        self.write(false, |index| {
            let release = index
                .packages
                .get_mut(name)
                .and_then(|e| e.releases.get_mut(version))
                .context("missing registry version")?;
            ensure!(
                release.checksum == digest,
                "registry checksum changed for {name} {version}"
            );
            release.downloads += 1;
            Ok(())
        })?;
        Ok(bytes)
    }
    pub fn publish(&self, m: Manifest, bytes: &[u8], dry_run: bool) -> Result<()> {
        let pkg = m.package;
        let hash = blake3::hash(bytes);
        let check = |entry: &Entry, user: Option<&str>| -> Result<()> {
            if let Some(user) = user {
                ensure!(
                    entry.owner == user,
                    "only {} may publish {}",
                    entry.owner,
                    pkg.name
                );
            }
            ensure!(
                !entry.releases.contains_key(&pkg.version),
                "version already published"
            );
            Ok(())
        };
        if dry_run {
            if self.0.join("index.json").try_exists()? {
                let index = self.read()?;
                if let Some(entry) = index.packages.get(&pkg.name) {
                    let user = env::var_os("TEP_TOKEN")
                        .map(|_| index.authenticate())
                        .transpose()?;
                    check(entry, user.as_deref())?;
                }
            }
            println!("Dry run passed for {} {}", pkg.name, pkg.version);
            return Ok(());
        }
        self.write(false, |index| {
            let user = index.authenticate()?;
            let entry = index
                .packages
                .entry(pkg.name.clone())
                .or_insert_with(|| Entry {
                    owner: user.clone(),
                    ..Default::default()
                });
            check(entry, Some(&user))?;
            let mut tmp = tempfile::NamedTempFile::new_in(&self.0)?;
            tmp.write_all(bytes)?;
            tmp.as_file().sync_all()?;
            let path = self.0.join(format!("{hash}.tepkg"));
            if path.exists() {
                self.archive(&hash.to_string())?;
            } else {
                tmp.persist_noclobber(path)?;
            }
            entry.releases.insert(
                pkg.version.clone(),
                Release {
                    checksum: hash.to_string(),
                    withdrawn: false,
                    downloads: 0,
                    description: pkg.description.unwrap(),
                    license: pkg.license.unwrap(),
                },
            );
            Ok(())
        })?;
        println!(
            "Published {} {} to {}",
            pkg.name,
            pkg.version,
            self.0.display()
        );
        Ok(())
    }
    pub fn withdraw(&self, name: &str, version: &str) -> Result<()> {
        self.write(false, |index| {
            let user = index.authenticate()?;
            let entry = index.packages.get_mut(name).context("unknown package")?;
            ensure!(entry.owner == user, "not package owner");
            entry
                .releases
                .get_mut(version)
                .context("unknown package version")?
                .withdrawn = true;
            Ok(())
        })?;
        println!("Withdrew {name} {version}");
        Ok(())
    }
    pub fn search(&self, query: &str) -> Result<()> {
        let q = query.to_lowercase();
        for (name, entry) in self.read()?.packages {
            if let Some((v, r)) = Self::sorted(entry)?.into_iter().find(|(_, r)| !r.withdrawn)
                && (name.contains(&q) || r.description.to_lowercase().contains(&q))
            {
                println!("{name} {v}  {}", r.description);
            }
        }
        Ok(())
    }
    pub fn info(&self, name: &str) -> Result<()> {
        let versions = self.versions(name)?;
        println!("{} by {}", name, self.read()?.packages[name].owner);
        for (v, r) in versions {
            println!(
                "{v}{}  {}  {} downloads\n{}\nBLAKE3 {}",
                if r.withdrawn { " (withdrawn)" } else { "" },
                r.license,
                r.downloads,
                r.description,
                r.checksum
            );
        }
        Ok(())
    }
    pub fn manage(&self, op: Operation) -> Result<()> {
        match op {
            Operation::Init => println!("{}", self.write(true, |index| index.issue("admin"))?),
            Operation::Token { user } => println!(
                "{}",
                self.write(false, |index| {
                    ensure!(index.authenticate()? == "admin", "admin token required");
                    index.issue(&user)
                })?
            ),
            Operation::Serve { port } => self.serve(port)?,
        }
        Ok(())
    }
    fn page(&self) -> Result<String> {
        fn esc(s: &str) -> String {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        }
        let mut html = include_str!("registry.html").to_owned();
        for (name, entry) in self.read()?.packages {
            html.push_str(&format!(
                "<article><h2>{}</h2><small>Owned by {}</small>",
                esc(&name),
                esc(&entry.owner)
            ));
            for (version, r) in Self::sorted(entry)? {
                let files: BTreeMap<String, String> =
                    serde_json::from_slice(&self.archive(&r.checksum)?)?;
                let docs = files
                    .get("README.md")
                    .map(String::as_str)
                    .unwrap_or("No README.md included");
                html.push_str(&format!(
                    "<details><summary><b>{version}</b>{} · {} · {} downloads<br>{}</summary><pre>{}</pre></details>",
                    if r.withdrawn{" · withdrawn"}else{""},
                    esc(&r.license),r.downloads,esc(&r.description),esc(docs)
                ));
            }
            html.push_str("</article>");
        }
        Ok(html)
    }
    fn serve(&self, port: u16) -> Result<()> {
        self.read()?;
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        println!("http://{}/", listener.local_addr()?);
        for client in listener.incoming() {
            let Ok(mut stream) = client else {
                continue;
            };
            let timeout = Some(Duration::from_secs(2));
            stream.set_read_timeout(timeout)?;
            stream.set_write_timeout(timeout)?;
            let address = listener.local_addr()?;
            let mut lines = BufReader::new((&stream).take(8192)).lines();
            let local = lines.next().is_some_and(|line| {
                line.is_ok_and(|s| matches!(s.as_str(), "GET / HTTP/1.0" | "GET / HTTP/1.1"))
            });
            let mut valid = false;
            for header in lines {
                let Ok(line) = header else {
                    break;
                };
                if line.is_empty() {
                    valid = true;
                    break;
                }
                if let Some((key, value)) = line.split_once(':')
                    && key.eq_ignore_ascii_case("host")
                    && value.trim() != address.to_string()
                    && value.trim() != format!("localhost:{}", address.port())
                {
                    break;
                }
            }
            if valid && local {
                match self.page() {
                    Ok(body) => {
                        let _ = write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                    }
                    Err(e) => eprintln!("{e:#}"),
                }
            } else {
                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
            }
        }
        Ok(())
    }
}

#[derive(Clone, Subcommand)]
pub enum Operation {
    /// Create an empty registry and print the administrator token once.
    Init,
    /// Issue a token for a new publisher using the admin TEP_TOKEN.
    Token { user: String },
    /// Browse the local registry and package documentation on loopback.
    Serve {
        #[arg(long, default_value_t = 8379)]
        port: u16,
    },
}
