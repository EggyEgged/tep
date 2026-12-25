//! Validate the proposed graph in memory, then install same-directory staged
//! files. Ordinary publication failures restore the previous manifest.
use super::*;
use std::io::Write;
use tempfile::NamedTempFile;
use toml_edit::{DocumentMut, InlineTable, Table, Value, value};

pub fn edit(manifest: Option<&Path>, name: &str, add: Option<(&Path, Option<&str>)>) -> Result<()> {
    ensure!(valid_name(name), "invalid dependency name '{name}'");
    ensure!(
        !manifest.is_some_and(Path::is_symlink),
        "refusing to edit a manifest symlink"
    );
    let root = discover(manifest)?;
    let file = root.join("tep.toml");
    ensure!(!file.is_symlink(), "refusing to edit a manifest symlink");
    let handle = fs::File::open(&file)?;
    handle.try_lock().context("manifest is being edited")?;
    let original = fs::read_to_string(&file)?;
    let mut doc = original.parse::<DocumentMut>()?;
    if !doc.contains_key("dependencies") {
        doc["dependencies"] = toml_edit::Item::Table(Table::new());
    }
    let dependencies = doc["dependencies"]
        .as_table_like_mut()
        .context("expected a dependencies table")?;
    if let Some((path, requirement)) = add {
        ensure!(
            !dependencies.contains_key(name),
            "dependency '{name}' already exists"
        );
        let target = path
            .canonicalize()
            .with_context(|| format!("cannot find {}", path.display()))?;
        ensure!(
            target.to_str().is_some() && root.to_str().is_some(),
            "dependency paths must be UTF-8"
        );
        let mut spec = InlineTable::new();
        spec.insert("path", Value::from(relative(&root, &target)));
        if let Some(req) = requirement {
            VersionReq::parse(req)?;
            spec.insert("version", Value::from(req));
        }
        dependencies.insert(name, value(spec));
    } else {
        ensure!(
            dependencies.remove(name).is_some(),
            "no direct dependency '{name}'"
        );
    }
    let proposal = doc.to_string();
    let (graph, lock) = Graph::prepare(root.clone(), false, Some(&proposal), None)?;
    let stage = |text: &str| -> Result<NamedTempFile> {
        let mut temp = NamedTempFile::new_in(&root)?;
        temp.write_all(text.as_bytes())?;
        temp.as_file()
            .set_permissions(handle.metadata()?.permissions())?;
        temp.as_file().sync_all()?;
        Ok(temp)
    };
    let backup = stage(&original)?;
    let new_file = stage(&proposal)?;
    ensure!(
        fs::read_to_string(&file)? == original,
        "manifest changed while resolving dependencies"
    );
    new_file.persist(&file)?;
    if let Some(lock) = lock
        && let Err(error) = lock.persist(graph.lock_path())
    {
        backup
            .persist(&file)
            .context("failed restoring tep.toml after lockfile failure")?;
        return Err(error.into());
    }
    Ok(())
}
