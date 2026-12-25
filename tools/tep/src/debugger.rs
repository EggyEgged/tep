//! Build a native entry point and delegate debugging to GDB. In DAP mode
//! GDB owns stdin and stdout from startup, including the launch request.
use super::*;

pub fn run(
    mut common: Common,
    args: Vec<OsString>,
    dap: bool,
    build_only: Option<PathBuf>,
) -> Result<i32> {
    let mut gdb = Command::new(std::env::var_os("TEP_GDB").unwrap_or_else(|| "gdb".into()));
    gdb.args([
        "-q",
        "-nx",
        "-iex",
        "set auto-load off",
        "-iex",
        "set debuginfod enabled off",
        "-iex",
    ])
    .arg(format!(
        "python exec({})",
        serde_json::to_string(include_str!("printers.py"))?
    ));
    let dir;
    if dap {
        if common.file.is_some() || !args.is_empty() {
            bail!("pass program and args in the DAP launch request");
        }
        gdb.arg("--interpreter=dap");
    } else {
        if common.lib || common.project.target.len() > 1 {
            bail!("debug requires one native executable");
        }
        common.configure()?;
        if common.spec().triple != HOST || common.board.is_some() {
            bail!("debug requires a host executable ({HOST})");
        }
        let graph = if common.file.is_none() {
            Some(common.project.graph()?)
        } else {
            if common.project.manifest_path.is_some()
                || common.project.package.is_some()
                || common.project.locked
                || common.project.frozen
            {
                bail!("manifest and lockfile options require project mode");
            }
            None
        };
        let file = match &graph {
            Some(g) => g
                .targets()?
                .into_iter()
                .find(|p| p.ends_with("main.tep"))
                .context("this package has no main executable")?,
            None => common.file.clone().unwrap(),
        };
        dir = tempfile::tempdir()?;
        let launch = build_only.is_none();
        let binary = build_only.unwrap_or_else(|| {
            dir.path()
                .join(format!("program{}", std::env::consts::EXE_SUFFIX))
        });
        let result = BuildPlan {
            common: &common,
            graph: graph.as_ref(),
            emit: None,
            out_dir: None,
            output: Some(binary.clone()),
            run: None,
            check_only: false,
            interpret: false,
            deny: false,
            missing_docs: false,
            is_lint: false,
        }
        .process(&file)?;
        if result != 0 || !launch {
            return Ok(result);
        }
        gdb.args([
            "-ex",
            "python gdb.events.stop.connect(tep_on_stop)",
            "--args",
        ])
        .arg(binary)
        .args(args);
    }
    let status = gdb
        .status()
        .context("unable to launch GDB. Install GDB with Python support or set TEP_GDB")?;
    Ok(status.code().unwrap_or(1))
}
