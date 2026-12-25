//! Deterministic source resolution, local registry and transactional manifest edits.
use super::*;
mod archive;
mod commands;
mod edit;
mod registry;
mod resolve;
use anyhow::ensure;
pub use archive::vendor;
pub use commands::Commands;
use resolve::Dependency;

impl Node {
    /// Evaluate package-specific flags before the compiler sees global cfgs.
    pub fn select(&self, item: &mut tep_frontend::ast::Item) -> bool {
        let mut enabled = true;
        item.attrs.retain(|attr| {
            if matches!(attr.name.kind.as_str(), "cfg" | "cfg_not")
                && let Some(name) = attr
                    .value
                    .as_deref()
                    .and_then(|v| v.strip_prefix("feature="))
            {
                enabled &= self.features.contains(name) == (attr.name.kind == "cfg");
                return false;
            }
            true
        });
        enabled
    }
}

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tep_compiler::Layer;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    package: Package,
    #[serde(default)]
    target: BTreeMap<String, Platform>,
    #[serde(default)]
    build: Build,
    #[serde(default)]
    dependencies: BTreeMap<String, Dependency>,
    #[serde(default, rename = "dev-dependencies")]
    dev_dependencies: BTreeMap<String, Dependency>,
    #[serde(default)]
    features: BTreeMap<String, Vec<String>>,
    #[serde(rename = "metadata")]
    _metadata: Option<toml::Table>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    name: String,
    version: String,
    edition: String,
    description: Option<String>,
    license: Option<String>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Build {
    board: Option<PathBuf>,
    target: Option<String>,
    runtime: Option<String>,
    kind: Option<String>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Platform {
    pub cpu: Option<String>,
    pub profile: Option<String>,
    pub sysroot: Option<PathBuf>,
    pub linker: Option<PathBuf>,
    pub runner: Option<String>,
    #[serde(default)]
    pub cfg: Vec<String>,
    #[serde(default)]
    dependencies: BTreeMap<String, Dependency>,
}

fn manifest(root: &Path) -> Result<Manifest> {
    let _phase = tep_frontend::profile::scope("manifest");
    let file = root.join("tep.toml");
    toml::from_str(&fs::read_to_string(&file)?)
        .with_context(|| format!("invalid {}", file.display()))
}
pub fn default_target(root: Option<&Path>) -> Result<Target> {
    if let Some(root) = root
        && let Some(name) = manifest(root)?.build.target
    {
        return target::lookup(&name);
    }
    target::lookup(HOST)
}
pub fn settings(root: Option<&Path>, t: Target) -> Result<Platform> {
    let Some(root) = root else {
        return Ok(Platform::default());
    };
    let mut settings = manifest(root)?.target.remove(t.triple).unwrap_or_default();
    if let Some(p) = settings.sysroot.as_mut() {
        *p = root.join(&*p);
    }
    if let Some(p) = settings.linker.as_mut()
        && p.components().count() > 1
    {
        *p = root.join(&*p);
    }
    for key in &settings.cfg {
        parse_flag(key).map_err(anyhow::Error::msg)?;
    }
    Ok(settings)
}

#[derive(Serialize, Deserialize, Debug)]
struct Lock {
    format: u8,
    package: Vec<Locked>,
}
#[derive(Serialize, Deserialize, Debug, Ord, PartialOrd, Eq, PartialEq)]
struct Locked {
    name: String,
    version: String,
    source: String,
    dependencies: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    features: BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checksum: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub version: String,
    pub layer: Layer,
    pub kind: String,
    pub deps: BTreeMap<String, PathBuf>,
    pub features: BTreeSet<String>,
    requests: BTreeSet<String>,
    source: String,
    checksum: Option<String>,
    commit: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Graph {
    pub target: Target,
    conditional: bool,
    pub root: PathBuf,
    pub nodes: BTreeMap<PathBuf, Node>,
}
pub fn valid_name(name: &str) -> bool {
    tep_frontend::lexer::valid_name(name)
        && name.as_bytes()[0].is_ascii_lowercase()
        && !name.bytes().any(|c| c.is_ascii_uppercase())
        && !matches!(name, "package" | "core" | "alloc" | "std")
}
pub(super) fn discover(manifest: Option<&Path>) -> Result<PathBuf> {
    let _phase = tep_frontend::profile::scope("discovery");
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
    pub fn for_project(p: &Project, target: Option<Target>) -> Result<Self> {
        let _phase = tep_frontend::profile::scope("dependency_graph");
        let root = discover(p.manifest_path.as_deref())?;
        let (graph, pending) = Self::prepare(root, p, None, target)?;
        if let Some(file) = pending {
            file.persist(graph.lock_path())?;
        }
        Ok(graph)
    }
    pub fn inspect(root: &Path) -> Result<Self> {
        let project = Project {
            offline: true,
            ..Default::default()
        };
        Ok(resolve::solve(root.into(), &project, None, None)?.0)
    }

    fn lock_path(&self) -> PathBuf {
        self.root.join(if self.conditional {
            format!("tep.{}.lock", self.target.triple)
        } else {
            "tep.lock".to_owned()
        })
    }
    fn prepare(
        root: PathBuf,
        p: &Project,
        replacement: Option<&str>,
        target: Option<Target>,
    ) -> Result<(Self, Option<tempfile::NamedTempFile>)> {
        let locked = p.locked || p.frozen;
        let (mut graph, dev) =
            resolve::solve(root.clone(), p, target, replacement).map_err(|e| {
                if locked {
                    anyhow::anyhow!("P0102 cannot verify the locked graph: {e:#}")
                } else {
                    e
                }
            })?;
        let mut packages = vec![];
        for node in graph.nodes.values() {
            let mut deps = vec![];
            for (alias, p) in &node.deps {
                let other = &graph.nodes[p];
                deps.push(format!(
                    "{alias} {} {} {}",
                    other.name, other.version, other.source
                ));
            }
            packages.push(Locked {
                name: node.name.clone(),
                version: node.version.clone(),
                source: node.source.clone(),
                checksum: node.checksum.clone(),
                commit: node.commit.clone(),
                features: node.features.clone(),
                dependencies: deps,
            })
        }
        if !p.dev {
            graph
                .nodes
                .get_mut(&root)
                .unwrap()
                .deps
                .retain(|name, _| !dev.contains(name));
        }
        packages.sort();
        let lock = toml::to_string(&Lock {
            format: 1,
            package: packages,
        })?;
        let path = graph.lock_path();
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
        let features = if node.features.is_empty() {
            String::new()
        } else {
            format!(
                " [{}]",
                node.features.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        };
        println!(
            "{}{} {}{features}",
            "  ".repeat(depth),
            node.name,
            node.version
        );
        for p in node.deps.values() {
            self.tree(p, depth + 1)
        }
    }
}
pub fn board(root: &Path) -> Result<Option<PathBuf>> {
    Ok(manifest(root)?.build.board.map(|p| root.join(p)))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceRoot {
    workspace: Workspace,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Workspace {
    members: Vec<PathBuf>,
    profile: Option<String>,
}

/// Read-only discovery of workspace members or a single package root.
/// Never writes `tep.lock`.
pub(super) fn workspace_roots(
    manifest: Option<&Path>,
    package: Option<&str>,
) -> Result<Vec<(String, PathBuf)>> {
    let root = discover(manifest)?;
    let text = fs::read_to_string(root.join("tep.toml"))?;
    let value: toml::Table = toml::from_str(&text)?;
    if !value.contains_key("workspace") {
        ensure!(package.is_none(), "--package requires a workspace manifest");
        let m: Manifest = toml::from_str(&text)?;
        return Ok(vec![(m.package.name, root)]);
    }
    let members = read_workspace_members(&root, &text)?;
    if let Some(name) = package {
        let file = members
            .get(name)
            .with_context(|| format!("unknown workspace package '{name}'"))?;
        return Ok(vec![(
            name.to_owned(),
            file.parent().context("manifest has no directory")?.into(),
        )]);
    }
    Ok(members
        .into_iter()
        .map(|(name, file)| (name, file.parent().unwrap().to_path_buf()))
        .collect())
}

/// Resolve an enclosing `[workspace]` (if any) or nearest `[package]` root for LSP indexing.
/// Strictly read-only: never writes `tep.lock`.
pub(super) fn discover_lsp_roots(path: &Path) -> Vec<PathBuf> {
    let mut pkg_root = None;
    let mut ws_root = None;
    for dir in path.ancestors() {
        let manifest = dir.join("tep.toml");
        if !manifest.is_file() {
            continue;
        }
        let Ok(text) = fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(table) = toml::from_str::<toml::Table>(&text) else {
            continue;
        };
        if table.contains_key("workspace") {
            ws_root = Some((dir.to_path_buf(), text));
            break;
        }
        if pkg_root.is_none() && table.contains_key("package") {
            pkg_root = Some(dir.to_path_buf());
        }
    }
    if let Some((root, text)) = ws_root
        && let Ok(members) = read_workspace_members(&root, &text)
    {
        return members
            .into_values()
            .filter_map(|f| f.parent().map(Path::to_path_buf))
            .collect();
    }
    pkg_root.into_iter().collect()
}

/// Resolve a manifest path for `tep add` / `tep remove` with optional `-p`.
pub(super) fn resolve_edit_manifest(
    manifest: Option<&Path>,
    package: Option<&str>,
) -> Result<Option<PathBuf>> {
    let root = discover(manifest)?;
    let text = fs::read_to_string(root.join("tep.toml"))?;
    let value: toml::Table = toml::from_str(&text)?;
    if !value.contains_key("workspace") {
        ensure!(package.is_none(), "--package requires a workspace manifest");
        return Ok(manifest.map(Path::to_path_buf));
    }
    let members = read_workspace_members(&root, &text)?;
    let Some(name) = package else {
        bail!("select one workspace member with --package NAME");
    };
    let file = members
        .get(name)
        .with_context(|| format!("unknown workspace package '{name}'"))?;
    Ok(Some(file.clone()))
}

fn read_workspace_members(root: &Path, manifest: &str) -> Result<BTreeMap<String, PathBuf>> {
    let layout: WorkspaceRoot = toml::from_str(manifest)?;
    ensure!(!layout.workspace.members.is_empty(), "empty workspace");
    let mut members = BTreeMap::new();
    for path in layout.workspace.members {
        ensure!(path.is_relative(), "expected relative workspace member");
        let dir = root.join(path).canonicalize()?;
        ensure!(
            dir != root && dir.starts_with(root),
            "workspace member must be inside the workspace"
        );
        let file = dir.join("tep.toml");
        ensure!(
            !file.is_symlink(),
            "workspace member manifest must not be a symlink"
        );
        let member: Manifest = toml::from_str(&fs::read_to_string(&file)?)?;
        let name = member.package.name;
        ensure!(valid_name(&name), "invalid package name '{name}'");
        ensure!(
            members.insert(name.clone(), file).is_none(),
            "duplicate workspace package '{name}'"
        );
    }
    Ok(members)
}

/// Virtual roots coordinate existing independent path graphs and lockfiles.
/// Resolve every member path before allowing an action to touch build outputs.
pub(super) fn workspace(project: &Project) -> Result<Option<Vec<Project>>> {
    let root = discover(project.manifest_path.as_deref())?;
    let manifest = fs::read_to_string(root.join("tep.toml"))?;
    let value: toml::Table = toml::from_str(&manifest)?;
    if !value.contains_key("workspace") {
        ensure!(
            project.package.is_none(),
            "--package requires a workspace manifest"
        );
        return Ok(None);
    }
    let layout: WorkspaceRoot = toml::from_str(&manifest)?;
    if let Some(profile) = &layout.workspace.profile {
        ensure!(
            matches!(profile.as_str(), "dev" | "release" | "test" | "size"),
            "invalid workspace profile '{profile}'"
        );
    }
    let mut members = read_workspace_members(&root, &manifest)?;
    if let Some(name) = &project.package {
        ensure!(
            members.contains_key(name),
            "unknown workspace package '{name}'"
        );
        members.retain(|n, _| n == name);
    }
    let build = root.join("build");
    ensure!(
        !build.is_symlink(),
        "workspace build directory cannot be a symlink"
    );
    Ok(Some(
        members
            .into_iter()
            .map(|(name, manifest)| Project {
                manifest_path: Some(manifest),
                package: None,
                workspace_output: Some(build.join(name)),
                workspace_profile: layout.workspace.profile.clone(),
                ..project.clone()
            })
            .collect(),
    ))
}
