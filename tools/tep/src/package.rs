//! Deterministic local path resolution. No package scripts or network operations.
use super::*;
mod edit;
use anyhow::ensure;
pub use edit::edit;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tep_compiler::Layer;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    package: Package,
    #[serde(default)]
    build: Build,
    #[serde(default)]
    dependencies: BTreeMap<String, Dependency>,
    #[serde(rename = "metadata")]
    _metadata: Option<toml::Table>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    name: String,
    version: String,
    edition: String,
    #[serde(rename = "description")]
    _description: Option<String>,
    #[serde(rename = "license")]
    _license: Option<String>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Build {
    runtime: Option<String>,
    kind: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency {
    path: PathBuf,
    version: Option<String>,
}
#[derive(Serialize, Debug)]
struct Lock {
    format: u8,
    package: Vec<Locked>,
}
#[derive(Serialize, Debug, Ord, PartialOrd, Eq, PartialEq)]
struct Locked {
    name: String,
    version: String,
    source: String,
    dependencies: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub version: String,
    pub layer: Layer,
    pub kind: String,
    pub deps: BTreeMap<String, PathBuf>,
}
#[derive(Clone, Debug)]
pub struct Graph {
    pub root: PathBuf,
    pub nodes: BTreeMap<PathBuf, Node>,
}
pub fn valid_name(name: &str) -> bool {
    tep_frontend::lexer::valid_name(name)
        && name.as_bytes()[0].is_ascii_lowercase()
        && !name.bytes().any(|c| c.is_ascii_uppercase())
        && !matches!(name, "package" | "core" | "alloc" | "std")
}
fn discover(manifest: Option<&Path>) -> Result<PathBuf> {
    if let Some(file) = manifest {
        ensure!(
            file.file_name().is_some_and(|f| f == "tep.toml"),
            "expected a tep.toml manifest"
        );
        return Ok(file
            .canonicalize()?
            .parent()
            .context("manifest has no directory")?
            .to_path_buf());
    }
    std::env::current_dir()?
        .ancestors()
        .find(|p| p.join("tep.toml").is_file())
        .map(Path::to_path_buf)
        .context("no tep.toml found, specify a source file or run 'tep init'")
}
fn relative(base: &Path, path: &Path) -> String {
    let common = base
        .components()
        .zip(path.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut result = PathBuf::new();
    for _ in base.components().skip(common) {
        result.push("..")
    }
    result.extend(path.components().skip(common));
    result.to_string_lossy().into_owned()
}

impl Graph {
    pub fn resolve(manifest: Option<&Path>, locked: bool) -> Result<Self> {
        let root = discover(manifest)?;
        let (graph, pending) = Self::prepare(root, locked, None)?;
        if let Some(file) = pending {
            file.persist(graph.root.join("tep.lock"))?;
        }
        Ok(graph)
    }

    fn prepare(
        root: PathBuf,
        locked: bool,
        replacement: Option<&str>,
    ) -> Result<(Self, Option<tempfile::NamedTempFile>)> {
        let mut graph = Self {
            root: root.clone(),
            nodes: BTreeMap::new(),
        };
        graph
            .visit(&root, &mut BTreeSet::new(), replacement)
            .map_err(|e| {
                if locked {
                    anyhow::anyhow!("P0102 cannot verify the locked graph: {e:#}")
                } else {
                    e
                }
            })?;
        let source = |p: &Path| {
            if p == root {
                format!("workspace:{}", graph.nodes[p].name)
            } else {
                format!("path:{}", relative(&root, p))
            }
        };
        let mut packages = vec![];
        for (dir, node) in &graph.nodes {
            let mut deps = vec![];
            for (alias, p) in &node.deps {
                let other = &graph.nodes[p];
                deps.push(format!(
                    "{alias} {} {} {}",
                    other.name,
                    other.version,
                    source(p)
                ));
            }
            packages.push(Locked {
                name: node.name.clone(),
                version: node.version.clone(),
                source: source(dir),
                dependencies: deps,
            })
        }
        packages.sort();
        let lock = toml::to_string(&Lock {
            format: 1,
            package: packages,
        })?;
        let path = root.join("tep.lock");
        if fs::read_to_string(&path).ok().as_ref() != Some(&lock) {
            ensure!(
                !locked,
                "P0102 lockfile missing or out of date, run 'tep update'"
            );
            ensure!(!path.is_symlink(), "refusing to replace a lockfile symlink");
            if path.exists() {
                let prev: toml::Table = toml::from_str(&fs::read_to_string(&path)?)?;
                ensure!(
                    prev.get("format").and_then(|x| x.as_integer()) == Some(1)
                        && prev.contains_key("package"),
                    "unrecognized tep.lock format"
                )
            }
            let file = tempfile::NamedTempFile::new_in(&root)?;
            fs::write(file.path(), lock)?;
            return Ok((graph, Some(file)));
        }
        Ok((graph, None))
    }
    fn visit(
        &mut self,
        dir: &Path,
        active: &mut BTreeSet<PathBuf>,
        replacement: Option<&str>,
    ) -> Result<()> {
        if self.nodes.contains_key(dir) {
            return Ok(());
        }
        ensure!(
            active.len() < 64 && active.insert(dir.into()),
            "P0101 cyclic or too deep dependency at {}",
            dir.display()
        );
        let file = dir.join("tep.toml");
        let contents;
        let text = if let Some(text) = replacement {
            text
        } else {
            contents = fs::read_to_string(&file)?;
            &contents
        };
        let manifest: Manifest =
            toml::from_str(text).with_context(|| format!("invalid {}", file.display()))?;
        let pkg = manifest.package;
        ensure!(valid_name(&pkg.name), "invalid package name '{}'", pkg.name);
        ensure!(pkg.edition == "1", "expected edition 1");
        Version::parse(&pkg.version)?;
        let layer = match manifest.build.runtime.as_deref().unwrap_or("std") {
            "core" => Layer::Core,
            "alloc" => Layer::Alloc,
            "std" => Layer::Std,
            _ => bail!("unknown runtime layer"),
        };
        let kind = manifest.build.kind.unwrap_or_else(|| "auto".into());
        ensure!(
            matches!(
                kind.as_str(),
                "auto" | "bin" | "lib" | "staticlib" | "cdylib"
            ),
            "unsupported build kind '{kind}'"
        );
        let mut deps = BTreeMap::new();
        for (alias, dep) in manifest.dependencies {
            ensure!(
                valid_name(&alias) && alias != pkg.name,
                "invalid dependency alias '{alias}'"
            );
            let path = dir
                .join(&dep.path)
                .canonicalize()
                .with_context(|| format!("missing dependency '{alias}'"))?;
            self.visit(&path, active, None)?;
            let node = &self.nodes[&path];
            ensure!(
                path.join("src/lib.tep").is_file(),
                "dependency '{alias}' has no library"
            );
            ensure!(
                node.layer <= layer,
                "E0701 dependency '{alias}' requires {:?}",
                node.layer
            );
            if let Some(version) = dep.version {
                ensure!(
                    VersionReq::parse(&version)?.matches(&Version::parse(&node.version)?),
                    "P0101 '{alias}' requires {version}, found {}",
                    node.version
                );
            }
            deps.insert(alias, path);
        }
        self.nodes.insert(
            dir.into(),
            Node {
                name: pkg.name,
                version: pkg.version,
                layer,
                kind,
                deps,
            },
        );
        active.remove(dir);
        Ok(())
    }
    pub fn node(&self) -> &Node {
        &self.nodes[&self.root]
    }
    pub fn targets(&self) -> Result<Vec<PathBuf>> {
        let kind = self.node().kind.as_str();
        let mut paths = vec![];
        for (name, selected) in [
            ("lib", kind != "bin"),
            ("main", matches!(kind, "auto" | "bin")),
        ] {
            let file = self.root.join(format!("src/{name}.tep"));
            if selected && file.is_file() {
                paths.push(file)
            }
        }
        ensure!(
            !paths.is_empty(),
            "no matching src/main.tep or src/lib.tep target"
        );
        Ok(paths)
    }
    pub fn tree(&self, dir: &Path, depth: usize) {
        let node = &self.nodes[dir];
        println!("{}{} {}", "  ".repeat(depth), node.name, node.version);
        for p in node.deps.values() {
            self.tree(p, depth + 1)
        }
    }
}
pub fn init(path: &Path, lib: bool, new: bool) -> Result<i32> {
    let root = std::env::current_dir()?.join(path);
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .context("invalid package directory")?;
    ensure!(
        valid_name(name),
        "use a lowercase package name such as hello_world"
    );
    if new {
        fs::create_dir(&root)?;
    }
    let manifest = root.join("tep.toml");
    let src = root.join(if lib { "src/lib.tep" } else { "src/main.tep" });
    ensure!(
        !manifest.exists() && !src.exists() && !root.join("src").is_symlink(),
        "refusing to replace existing project files"
    );
    fs::create_dir_all(root.join("src"))?;
    use std::io::Write;
    fs::File::create_new(&src)?.write_all(if lib{b"pub fn square(n: i32) -> i32:\n    return n * n\n\ntest \"squares\":\n    assert(square(-3) == 9)\n"}else{b"fn main():\n    print(\"Hello, world!\")\n"})?;
    writeln!(
        fs::File::create_new(&manifest)?,
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"1\""
    )?;
    let ignore = root.join(".gitignore");
    if !ignore.exists() {
        writeln!(fs::File::create_new(ignore)?, "/build/")?;
    }
    Ok(0)
}
