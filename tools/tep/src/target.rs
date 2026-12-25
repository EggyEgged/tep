//! Explicit board descriptions. Input paths are relative to the specification.
use super::*;

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    triple: String,
    pub entry: String,
    pub startup: PathBuf,
    pub linker_script: PathBuf,
    pub panic_handler: Option<String>,
}

impl Board {
    pub fn load(path: &Path) -> Result<Self> {
        let mut target: Self = toml::from_str(
            &fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?,
        )
        .context("invalid target specification")?;
        if target.triple != tep_llvm::BARE {
            bail!("expected freestanding triple '{}'", tep_llvm::BARE);
        }
        for name in std::iter::once(&target.entry).chain(target.panic_handler.iter()) {
            if !tep_frontend::lexer::valid_name(name) || name.starts_with("tep_rt_") {
                bail!("invalid platform symbol '{name}'");
            }
        }
        let parent = path.parent().context("invalid target path")?;
        target.startup = parent
            .join(target.startup)
            .canonicalize()
            .context("missing startup file")?;
        target.linker_script = parent
            .join(target.linker_script)
            .canonicalize()
            .context("missing linker script")?;
        Ok(target)
    }
}
