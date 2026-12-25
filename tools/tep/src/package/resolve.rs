//! A bounded depth-first search over registry versions. Replaying the graph
//! after a failed choice also discards its transitive feature requests.
use super::*;
use registry::Registry;

type Names = BTreeSet<String>;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Dependency {
    Requirement(String),
    Table(Spec),
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(super) struct Spec {
    path: Option<PathBuf>,
    git: Option<String>,
    rev: Option<String>,
    registry: Option<String>,
    package: Option<String>,
    version: Option<String>,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    features: Names,
    default_features: Option<bool>,
}

impl Dependency {
    fn spec(self) -> Result<Spec> {
        let spec = match self {
            Self::Requirement(version) => Spec {
                version: Some(version),
                ..Default::default()
            },
            Self::Table(s) => s,
        };
        ensure!(spec.git.is_some() || spec.rev.is_none(), "rev requires git");
        ensure!(
            usize::from(spec.git.is_some())
                + usize::from(spec.path.is_some())
                + usize::from(spec.registry.is_some())
                <= 1,
            "choose one dependency source"
        );
        if let Some(name) = &spec.package {
            ensure!(
                spec.git.is_none() && spec.path.is_none() && valid_name(name),
                "package renaming requires a valid registry package"
            );
        }
        if let Some(req) = &spec.version {
            VersionReq::parse(req)?;
        } else {
            ensure!(
                spec.path.is_some() || spec.git.is_some(),
                "registry dependency needs a version"
            );
        }
        Ok(spec)
    }
}
impl Manifest {
    pub(super) fn portable(&self) -> Result<()> {
        for (name, dep) in self
            .dependencies
            .iter()
            .chain(&self.dev_dependencies)
            .chain(self.target.values().flat_map(|t| t.dependencies.iter()))
        {
            if let Dependency::Table(s) = dep {
                ensure!(
                    s.path.is_none() && s.git.is_none(),
                    "archive dependency {name} must use a registry version"
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(super) struct Input {
    pub dir: PathBuf,
    pub source: String,
    pub checksum: Option<String>,
    pub commit: Option<String>,
}
impl Input {
    fn path(dir: PathBuf, source: String) -> Self {
        Self {
            dir,
            source,
            checksum: None,
            commit: None,
        }
    }
}

#[derive(Default)]
struct Features {
    names: Names,
    enabled: Names,
    requests: BTreeMap<String, Names>,
}
impl Features {
    fn expand(
        mut pending: Vec<String>,
        declared: &BTreeMap<String, Vec<String>>,
        deps: &BTreeMap<String, Spec>,
    ) -> Result<Self> {
        let mut result = Self::default();
        while let Some(name) = pending.pop() {
            if let Some((alias, feature)) = name.split_once('/') {
                ensure!(
                    deps.contains_key(alias),
                    "unknown dependency '{alias}' in feature '{name}'"
                );
                result.enabled.insert(alias.into());
                result
                    .requests
                    .entry(alias.into())
                    .or_default()
                    .insert(feature.into());
            } else if let Some(dep) = name.strip_prefix("dep:") {
                ensure!(
                    deps.get(dep).is_some_and(|s| s.optional),
                    "expected optional dependency '{dep}'"
                );
                result.enabled.insert(dep.into());
            } else if result.names.insert(name.clone()) {
                if let Some(items) = declared.get(&name) {
                    pending.extend(items.iter().cloned());
                } else if deps.get(&name).is_some_and(|s| s.optional) {
                    result.enabled.insert(name);
                } else {
                    bail!("unknown feature '{name}'")
                }
            }
        }
        Ok(result)
    }
}

#[derive(Clone)]
struct Candidate {
    version: Version,
    checksum: String,
}

// Only dependency conflicts may trigger a different version. Corrupt
// packages, I/O failures and invalid manifests are hard failures.
#[derive(Debug)]
struct Conflict(String);
impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Conflict {}

fn compatible(a: &Version, b: &Version) -> bool {
    a.major == b.major
        && (a.major > 0 || (a.minor == b.minor && (a.minor > 0 || a.patch == b.patch)))
}

struct Decision {
    source: String,
    name: String,
    requester: String,
    // Last element is the current choice. Pop on backtracking.
    choices: Vec<Candidate>,
}

struct Solver<'a> {
    project: &'a Project,
    pins: Vec<Locked>,
    decisions: Vec<Decision>,
    fetched: BTreeMap<(String, String), Input>,
    active: BTreeSet<PathBuf>,
    chain: Vec<String>,
    graph: Graph,
    dev: Names,
}
impl Solver<'_> {
    fn offline(&self) -> bool {
        self.project.offline || self.project.frozen
    }
    fn locked(&self) -> bool {
        self.project.locked || self.project.frozen
    }
    fn pin(&self, source: &str, name: &str) -> Option<&Locked> {
        self.pins
            .iter()
            .find(|p| p.source == source && p.name == name)
    }
    fn candidates(
        &self,
        registry: &str,
        source: &str,
        name: &str,
        req: &VersionReq,
    ) -> Result<Vec<Candidate>> {
        let pins: Vec<_> = self
            .pins
            .iter()
            .filter(|p| p.source == source && p.name == name)
            .collect();
        if self.offline() {
            ensure!(
                !pins.is_empty(),
                "offline resolution requires a cached lock entry for {name}, run 'tep fetch'"
            );
            let mut choices = vec![];
            for p in pins {
                let version = Version::parse(&p.version)?;
                if req.matches(&version) {
                    choices.push(Candidate {
                        version,
                        checksum: p.checksum.clone().context("missing checksum")?,
                    });
                }
            }
            choices.sort_by(|a, b| a.version.cmp(&b.version));
            return Ok(choices);
        }
        let mut choices = vec![];
        for (v, release) in Registry::open(registry)?.versions(name)? {
            if !req.matches(&v) {
                continue;
            }
            let pinned = pins.iter().find(|p| p.version == v.to_string());
            if let Some(p) = pinned {
                ensure!(
                    p.checksum.as_ref() == Some(&release.checksum),
                    "registry checksum changed for {name} {v}"
                );
            }
            if release.withdrawn {
                if pinned.is_none() || self.project.update {
                    continue;
                }
                eprintln!("warning: retaining withdrawn {name} {v} from lockfile");
            }
            if self.locked() && pinned.is_none() {
                continue;
            }
            choices.push(Candidate {
                version: v,
                checksum: release.checksum,
            });
        }
        if !self.project.update {
            choices.sort_by_key(|c| !pins.iter().any(|p| p.version == c.version.to_string()));
        }
        choices.reverse();
        Ok(choices)
    }
    fn registry(&mut self, name: &str, registry: &str, req: &VersionReq) -> Result<Input> {
        let source = format!("registry:{registry}");
        let path = self.chain.join(" -> ");
        // A request can share an existing instance, select an incompatible
        // line, or force the earlier decision to try another version.
        let same = |d: &&Decision| d.name == name && d.source == source;
        let c = if let Some(d) = self
            .decisions
            .iter()
            .filter(same)
            .find(|d| req.matches(&d.choices.last().unwrap().version))
        {
            d.choices.last().unwrap()
        } else {
            let mut choices = self.candidates(registry, &source, name, req)?;
            for other in self.decisions.iter().filter(same) {
                let selected = &other.choices.last().unwrap().version;
                choices.retain(|c| !compatible(&c.version, selected));
                if choices.is_empty() {
                    bail!(Conflict(format!(
                        "{} selected {selected} but {path} requires {name} {req}",
                        other.requester
                    )));
                }
            }
            if choices.is_empty() {
                bail!(Conflict(format!(
                    "no eligible {name} version matching {req} in {registry}"
                )));
            }
            self.decisions.push(Decision {
                source: source.clone(),
                name: name.into(),
                requester: format!("{path} requires {name} {req}"),
                choices,
            });
            self.decisions.last().unwrap().choices.last().unwrap()
        };
        let key = (source.clone(), c.checksum.clone());
        if let Some(done) = self.fetched.get(&key) {
            let pkg = manifest(&done.dir)?.package;
            ensure!(
                pkg.name == name && pkg.version == c.version.to_string(),
                "registry identity mismatch"
            );
            return Ok(done.clone());
        }
        let root = &self.graph.root;
        let dir = if let Some(dir) = archive::cached(root, &source, &c.checksum)? {
            dir
        } else {
            ensure!(
                !self.offline(),
                "missing cached package {name} {}, run 'tep fetch'",
                c.version
            );
            let bytes =
                Registry::open(registry)?.fetch(name, &c.version.to_string(), &c.checksum)?;
            archive::install(root, &source, &c.checksum, &bytes, false)?
        };
        let pkg = manifest(&dir)?.package;
        ensure!(
            pkg.name == name && pkg.version == c.version.to_string(),
            "registry identity mismatch for {name} {}",
            c.version
        );
        let input = Input {
            dir,
            source,
            checksum: Some(c.checksum.clone()),
            commit: None,
        };
        self.fetched.insert(key, input.clone());
        Ok(input)
    }
    fn git(&mut self, dir: &Path, name: &str, url: &str, rev: &str) -> Result<Input> {
        let root = &self.graph.root;
        let (url, id) = if let Some(host) = url.strip_prefix("https://") {
            ensure!(
                !host.contains(['@', '#', '?']) && !host.is_empty(),
                "use a credential-free HTTPS Git URL"
            );
            (url.to_owned(), url.to_owned())
        } else {
            let path = dir.join(url);
            let id = relative(root, &path);
            (path.to_string_lossy().to_string(), id)
        };
        let source = format!("git:{id}#{rev}");
        let key = (source.clone(), name.to_owned());
        if let Some(done) = self.fetched.get(&key) {
            return Ok(done.clone());
        }
        let pin = self.pin(&source, name).filter(|_| !self.project.update);
        if let Some(p) = pin
            && let Some(digest) = &p.checksum
            && let Some(dir) = archive::cached(root, &source, digest)?
        {
            ensure!(
                manifest(&dir)?.package.name == name && p.commit.is_some(),
                "Git lock identity mismatch for {name}"
            );
            return Ok(Input {
                dir,
                source,
                checksum: p.checksum.clone(),
                commit: p.commit.clone(),
            });
        }
        ensure!(
            !self.offline(),
            "missing cached Git dependency {name}, run 'tep fetch'"
        );
        let (commit, bytes) =
            archive::git(&url, pin.and_then(|p| p.commit.as_deref()).unwrap_or(rev))?;
        let digest = blake3::hash(&bytes).to_string();
        if let Some(p) = pin {
            ensure!(
                p.checksum.as_ref() == Some(&digest) && p.commit.as_ref() == Some(&commit),
                "Git integrity mismatch for {name}"
            );
        }
        let dir = archive::install(root, &source, &digest, &bytes, false)?;
        ensure!(
            manifest(&dir)?.package.name == name,
            "Git package name must match {name}"
        );
        let input = Input {
            dir,
            source,
            checksum: Some(digest),
            commit: Some(commit),
        };
        self.fetched.insert(key, input.clone());
        Ok(input)
    }

    fn visit(
        &mut self,
        mut input: Input,
        mut requested: Names,
        defaults: bool,
        replacement: Option<&str>,
    ) -> Result<()> {
        let dir = &input.dir;
        let root = dir == &self.graph.root;
        ensure!(
            self.chain.len() < 64 && !self.active.contains(dir),
            "P0101 cyclic or too deep dependency at {}",
            dir.display()
        );
        let mut m: Manifest = if let Some(text) = replacement {
            toml::from_str(text)?
        } else {
            manifest(dir)?
        };
        if input.checksum.is_some() {
            m.portable()?;
        }
        if defaults && m.features.contains_key("default") {
            requested.insert("default".into());
        }
        if let Some(done) = self.graph.nodes.get(dir) {
            if requested.is_subset(&done.requests) {
                return Ok(());
            }
            requested.extend(done.requests.clone());
        }
        if root {
            input.source = format!("workspace:{}", m.package.name);
            for (alias, dep) in m.dev_dependencies {
                self.dev.insert(alias.clone());
                ensure!(
                    m.dependencies.insert(alias.clone(), dep).is_none(),
                    "duplicate dev dependency {alias}"
                );
            }
        }
        for (name, platform) in m.target {
            let target = target::lookup(&name)?;
            ensure!(
                target.triple == name,
                "use canonical target '{}'",
                target.triple
            );
            self.graph.conditional |= !platform.dependencies.is_empty();
            if target == self.graph.target {
                for (alias, dep) in platform.dependencies {
                    ensure!(
                        m.dependencies.insert(alias.clone(), dep).is_none(),
                        "duplicate dependency {alias}"
                    );
                }
            }
        }
        let pkg = m.package;
        ensure!(valid_name(&pkg.name), "invalid package name '{}'", pkg.name);
        ensure!(pkg.edition == "1", "expected edition 1");
        Version::parse(&pkg.version)?;
        let layer = match m.build.runtime.as_deref().unwrap_or("std") {
            "core" => Layer::Core,
            "alloc" => Layer::Alloc,
            "std" => Layer::Std,
            _ => bail!("unknown runtime layer"),
        };
        let kind = m.build.kind.unwrap_or_else(|| "auto".into());
        ensure!(
            matches!(
                kind.as_str(),
                "auto" | "bin" | "lib" | "staticlib" | "cdylib"
            ),
            "unsupported build kind '{kind}'"
        );
        let specs = m
            .dependencies
            .into_iter()
            .map(|(name, d)| {
                ensure!(
                    valid_name(&name) && name != pkg.name,
                    "invalid dependency alias '{name}'"
                );
                Ok((name, d.spec()?))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;
        let mut features =
            Features::expand(requested.iter().cloned().collect(), &m.features, &specs)?;
        let mut deps = BTreeMap::new();
        self.active.insert(dir.clone());
        self.chain.push(format!("{} {}", pkg.name, pkg.version));
        for (alias, mut spec) in specs {
            if spec.optional && !features.enabled.contains(&alias) {
                continue;
            }
            let child = if let Some(path) = spec.path {
                let path = dir
                    .join(path)
                    .canonicalize()
                    .with_context(|| format!("missing dependency '{alias}'"))?;
                let id = format!("path:{}", relative(&self.graph.root, &path));
                Input::path(path, id)
            } else if let Some(url) = spec.git {
                self.git(dir, &alias, &url, spec.rev.as_deref().unwrap_or("HEAD"))?
            } else {
                self.registry(
                    spec.package.as_deref().unwrap_or(&alias),
                    spec.registry.as_deref().unwrap_or("local"),
                    &VersionReq::parse(spec.version.as_ref().unwrap())?,
                )?
            };
            if let Some(extra) = features.requests.remove(&alias) {
                spec.features.extend(extra);
            }
            let path = child.dir.clone();
            self.visit(
                child,
                spec.features,
                spec.default_features.unwrap_or(true),
                None,
            )
            .with_context(|| format!("{} {} depends on {alias}", pkg.name, pkg.version))?;
            let node = &self.graph.nodes[&path];
            ensure!(
                path.join("src/lib.tep").is_file(),
                "dependency '{alias}' has no library"
            );
            ensure!(
                node.layer <= layer,
                "E0701 dependency '{alias}' requires {:?}",
                node.layer
            );
            if let Some(version) = spec.version {
                ensure!(
                    VersionReq::parse(&version)?.matches(&Version::parse(&node.version)?),
                    "P0101 '{alias}' requires {version}, found {}",
                    node.version
                );
            }
            deps.insert(alias, path);
        }
        self.chain.pop();
        self.active.remove(dir);
        self.graph.nodes.insert(
            dir.into(),
            Node {
                name: pkg.name,
                version: pkg.version,
                layer,
                kind,
                deps,
                features: features.names,
                requests: requested,
                source: input.source,
                checksum: input.checksum,
                commit: input.commit,
            },
        );
        Ok(())
    }

    fn solve(mut self, replacement: Option<&str>) -> Result<(Graph, Names)> {
        let mut conflicts = BTreeSet::new();
        for _ in 0..4096 {
            let root = Input::path(self.graph.root.clone(), String::new());
            match self.visit(
                root,
                self.project.features.iter().cloned().collect(),
                !self.project.no_default_features,
                replacement,
            ) {
                Ok(()) => return Ok((self.graph, self.dev)),
                Err(e) => {
                    if !e.is::<Conflict>() {
                        return Err(e);
                    }
                    if conflicts.len() < 12 {
                        conflicts.insert(format!("{e:#}"));
                    }
                    while let Some(d) = self.decisions.last_mut() {
                        d.choices.pop();
                        if !d.choices.is_empty() {
                            break;
                        }
                        self.decisions.pop();
                    }
                    if self.decisions.is_empty() {
                        bail!(
                            "P0101 version conflict:\n  {}",
                            conflicts.into_iter().collect::<Vec<_>>().join("\n  ")
                        );
                    }
                    self.graph.nodes.clear();
                    self.graph.conditional = false;
                    self.chain.clear();
                    self.active.clear();
                    self.dev.clear();
                }
            }
        }
        bail!("P0101 registry search exhausted 4096 alternatives, narrow your version requirements")
    }
}

pub(super) fn solve(
    root: PathBuf,
    project: &Project,
    target: Option<Target>,
    replacement: Option<&str>,
) -> Result<(Graph, Names)> {
    let target = match target {
        Some(t) => t,
        None => default_target(Some(&root))?,
    };
    let mut pins = vec![];
    for file in [
        root.join(format!("tep.{}.lock", target.triple)),
        root.join("tep.lock"),
    ] {
        if file.try_exists()? {
            let lock: Lock = toml::from_str(&fs::read_to_string(file)?)?;
            ensure!(lock.format == 1, "unrecognized tep.lock format");
            pins.extend(lock.package);
        }
    }
    Solver {
        project,
        pins,
        decisions: vec![],
        fetched: BTreeMap::new(),
        dev: Names::new(),
        active: BTreeSet::new(),
        chain: vec![],
        graph: Graph {
            target,
            root,
            nodes: BTreeMap::new(),
            conditional: false,
        },
    }
    .solve(replacement)
}
