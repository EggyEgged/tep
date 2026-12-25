//! Validate the proposed graph in memory, then install same-directory staged
//! files. Ordinary publication failures restore the previous manifest.
use super::*;
use std::io::Write;
use tempfile::NamedTempFile;
use toml_edit::{DocumentMut, InlineTable, Table, value};

pub fn edit(
    manifest: Option<&Path>,
    name: &str,
    add: Option<InlineTable>,
    dev: bool,
) -> Result<()> {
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
    let section = if dev {
        "dev-dependencies"
    } else {
        "dependencies"
    };
    if !doc.contains_key(section) {
        doc[section] = toml_edit::Item::Table(Table::new());
    }
    let dependencies = doc[section]
        .as_table_like_mut()
        .context("expected a dependencies table")?;
    if let Some(spec) = add {
        ensure!(
            !dependencies.contains_key(name),
            "dependency '{name}' already exists"
        );
        dependencies.insert(name, value(spec));
    } else {
        ensure!(
            dependencies.remove(name).is_some(),
            "no direct dependency '{name}'"
        );
    }
    let proposal = doc.to_string();
    let (graph, lock) = Graph::prepare(root.clone(), &Project::default(), Some(&proposal), None)?;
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
