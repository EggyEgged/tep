use super::*;
use registry::Registry;
use toml_edit::{Array, InlineTable, Value};

#[derive(Clone, Args)]
pub struct Selection {
    #[arg(short = 'p', long)]
    package: Option<String>,
    #[arg(long)]
    manifest_path: Option<PathBuf>,
}
impl Selection {
    fn file(self) -> Result<Option<PathBuf>> {
        resolve_edit_manifest(self.manifest_path.as_deref(), self.package.as_deref())
    }
}
#[derive(Clone, Subcommand)]
pub enum Commands {
    /// Add a registry library, local directory, or Git dependency.
    Add {
        name: String,
        /// Choose a local alias for a registry library.
        #[arg(long,conflicts_with_all=["path","git"])]
        rename: Option<String>,
        #[command(flatten)]
        selection: Selection,
        #[arg(long,conflicts_with_all=["git","registry"])]
        path: Option<PathBuf>,
        #[arg(long, conflicts_with = "registry")]
        git: Option<String>,
        #[arg(long, requires = "git")]
        rev: Option<String>,
        #[arg(long)]
        registry: Option<String>,
        #[arg(long, alias = "version")]
        requirement: Option<String>,
        #[arg(long)]
        optional: bool,
        #[arg(long)]
        dev: bool,
        #[arg(long, value_delimiter = ',')]
        features: Vec<String>,
        #[arg(long)]
        no_default_features: bool,
    },
    /// Remove a direct dependency and refresh the lockfile.
    Remove {
        name: String,
        #[arg(long)]
        dev: bool,
        #[command(flatten)]
        selection: Selection,
    },
    /// Find packages by name or description.
    Search {
        query: String,
        #[arg(long, default_value = "local")]
        registry: String,
    },
    /// Inspect versions, ownership, licenses, downloads and digests.
    Info {
        name: String,
        #[arg(long, default_value = "local")]
        registry: String,
    },
    /// Validate and archive portable source under build/package.
    Package {
        #[command(flatten)]
        selection: Selection,
        #[arg(long)]
        list: bool,
    },
    /// Extract an archive into a new directory, optionally verifying its BLAKE3 digest.
    Unpack {
        archive: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        checksum: Option<String>,
    },
    /// Check and publish an immutable package to a filesystem registry.
    Publish {
        #[command(flatten)]
        selection: Selection,
        #[arg(long, default_value = "local")]
        registry: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Prevent an owned version from being selected by fresh resolutions.
    Withdraw {
        name: String,
        version: String,
        #[arg(long, default_value = "local")]
        registry: String,
    },
    /// Initialize and browse a local package registry.
    Registry {
        #[arg(long, default_value = "local", global = true)]
        registry: String,
        #[command(subcommand)]
        operation: registry::Operation,
    },
}
impl Commands {
    pub fn run(self) -> Result<i32> {
        match self {
            Self::Add {
                name,
                rename,
                path,
                git,
                rev,
                registry,
                mut requirement,
                selection,
                optional,
                dev,
                features,
                no_default_features,
            } => {
                let file = selection.file()?;
                let root = discover(file.as_deref())?;
                let mut spec = InlineTable::new();
                let local = |path: PathBuf| -> Result<String> {
                    let path = path
                        .canonicalize()
                        .with_context(|| format!("cannot find {}", path.display()))?;
                    ensure!(
                        path.to_str().is_some() && root.to_str().is_some(),
                        "dependency paths must be UTF-8"
                    );
                    Ok(relative(&root, &path))
                };
                if let Some(path) = path {
                    spec.insert("path", Value::from(local(path)?));
                } else if let Some(url) = git {
                    let url = if url.starts_with("https://") {
                        url
                    } else {
                        local(PathBuf::from(url))?
                    };
                    spec.insert("git", Value::from(url));
                    if let Some(rev) = rev {
                        spec.insert("rev", Value::from(rev));
                    }
                } else {
                    let index = Registry::open(registry.as_deref().unwrap_or("local"))?;
                    let req = VersionReq::parse(requirement.as_deref().unwrap_or("*"))?;
                    let (version, _) = index
                        .versions(&name)?
                        .into_iter()
                        .find(|(v, r)| !r.withdrawn && req.matches(v))
                        .context("no eligible version")?;
                    requirement.get_or_insert_with(|| version.to_string());
                    if let Some(registry) = registry {
                        spec.insert("registry", Value::from(registry));
                    }
                }
                if let Some(version) = requirement {
                    spec.insert("version", Value::from(version));
                }
                if optional {
                    spec.insert("optional", Value::from(true));
                }
                if no_default_features {
                    spec.insert("default-features", Value::from(false));
                }
                if !features.is_empty() {
                    spec.insert(
                        "features",
                        Value::Array(features.into_iter().collect::<Array>()),
                    );
                }
                if rename.is_some() {
                    spec.insert("package", Value::from(name.clone()));
                }
                edit::edit(
                    file.as_deref(),
                    rename.as_deref().unwrap_or(&name),
                    Some(spec),
                    dev,
                )?;
            }
            Self::Remove {
                name,
                selection,
                dev,
            } => edit::edit(selection.file()?.as_deref(), &name, None, dev)?,
            Self::Search { query, registry } => Registry::open(&registry)?.search(&query)?,
            Self::Info { name, registry } => Registry::open(&registry)?.info(&name)?,
            Self::Registry {
                registry,
                operation,
            } => Registry::open(&registry)?.manage(operation)?,
            Self::Package { selection, list } => {
                archive::validate(&discover(selection.file()?.as_deref())?, false, list)?;
            }
            Self::Unpack {
                archive,
                destination,
                checksum,
            } => archive::unpack(&archive, &destination, checksum.as_deref())?,
            Self::Publish {
                selection,
                registry,
                dry_run,
            } => {
                let (m, bytes) =
                    archive::validate(&discover(selection.file()?.as_deref())?, true, false)?;
                Registry::open(&registry)?.publish(m, &bytes, dry_run)?;
            }
            Self::Withdraw {
                name,
                version,
                registry,
            } => Registry::open(&registry)?.withdraw(&name, &version)?,
        }
        Ok(0)
    }
}
