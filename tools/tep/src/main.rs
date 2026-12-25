mod artifact;
mod cache;
mod debugger;
mod doc;
mod harness;
mod interactive;
mod lsp;
mod modules;
mod package;
mod preview;
mod repl;
mod target;
mod templates;
mod toolchain;
mod workflow;
use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use package::Graph;
use std::{
    ffi::OsString,
    fs,
    io::IsTerminal,
    path::{Path, PathBuf},
    process::Command,
};
use tep_compiler::{Config, check, target::Target};
use tep_frontend::{Diagnostic, Sources, lex, parse};
use tep_llvm::{Artifact, HOST};

#[derive(Parser)]
#[command(version, about = "The tep native compiler and development tools")]
struct Cli {
    #[command(subcommand)]
    command: Action,
}
#[derive(Clone, Subcommand)]
enum Action {
    /// Serve the local WebAssembly playground (all execution in the browser).
    Playground {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long)]
        open: bool,
        #[arg(long, default_value_t = 0)]
        port: u16,
    },
    /// Rebuild on changes to source files or manifests.
    Watch(Common),
    /// Benchmark a native executable, including process startup.
    Bench {
        #[command(flatten)]
        common: Common,
        #[arg(long, default_value_t = 2)]
        warmup: u16,
        #[arg(long,default_value_t=10,value_parser=clap::value_parser!(u16).range(1..))]
        samples: u16,
        #[arg(last = true)]
        args: Vec<OsString>,
    },
    /// Evaluate checked inputs in a persistent interpreter session.
    Repl,
    /// Manage trusted local compiler installations.
    Toolchain {
        #[command(subcommand)]
        operation: toolchain::Operation,
    },
    /// Add or remove documentation, playground or editor components.
    Component {
        #[command(subcommand)]
        operation: toolchain::Component,
    },
    /// Probe the native compiler and runtime.
    Doctor,
    /// Debug a host executable using GDB.
    Debug {
        #[command(flatten)]
        common: Common,
        #[arg(last = true)]
        args: Vec<OsString>,
        #[arg(long)]
        dap: bool,
        #[arg(long, conflicts_with = "dap")]
        build_only: Option<PathBuf>,
    },
    /// Inspect built-in targets and register locally installed toolchains.
    Target {
        #[command(subcommand)]
        operation: target::Operation,
    },
    /// Create a package in a new directory.
    New {
        name: PathBuf,
        #[arg(long)]
        lib: bool,
        #[arg(long, value_enum, conflicts_with = "lib")]
        template: Option<templates::Template>,
    },
    /// Initialize the current directory without replacing user files.
    Init {
        #[arg(long)]
        lib: bool,
        #[arg(long, value_enum, conflicts_with = "lib")]
        template: Option<templates::Template>,
    },
    /// Serve the workspace language server over standard input and output.
    Lsp,
    /// Generate local HTML for the checked public API.
    Doc {
        #[command(flatten)]
        preview: preview::Preview,
        #[command(flatten)]
        common: Common,
        #[arg(long)]
        out_dir: Option<PathBuf>,
    },
    #[command(flatten)]
    Packages(package::Commands),
    /// Copy resolved sources into the project for offline builds.
    Vendor(Project),
    /// Validate and display locally resolved dependencies.
    Tree(Project),
    /// Resolve local inputs and write the lockfile.
    Fetch(Project),
    /// Refresh version checks and path dependency identities.
    Update(Project),
    /// Remove only unchanged, receipted build products.
    Clean(Project),
    /// Run inline, integration, or documentation tests in isolated processes.
    Test {
        #[command(flatten)]
        common: Common,
        #[arg(long)]
        filter: Option<String>,
        #[arg(long)]
        no_run: bool,
        /// Compile and run ```tep examples from documentation comments.
        #[arg(long)]
        doc: bool,
        #[command(flatten)]
        settings: harness::Options,
        /// Repeat on source or manifest changes.
        #[arg(long)]
        watch: bool,
    },
    /// Check code and report non-fatal diagnostics.
    Lint {
        #[command(flatten)]
        common: Common,
        #[arg(long)]
        deny_warnings: bool,
        /// Warn on undocumented public declarations in the target file.
        #[arg(long)]
        missing_docs: bool,
    },
    /// Canonicalize spacing and indentation after parsing.
    Fmt {
        file: Option<PathBuf>,
        #[arg(long)]
        check: bool,
        /// Select a single member of a virtual workspace.
        #[arg(short = 'p', long)]
        package: Option<String>,
        #[arg(long)]
        manifest_path: Option<PathBuf>,
        /// Preferred width for breaking argument lists.
        #[arg(long, default_value_t = 96, value_parser = clap::value_parser!(u16).range(32..=512))]
        width: u16,
    },
    /// Evaluate checked MIR with the bounded debugging interpreter.
    Interpret(Common),
    /// Report the toolchain version and optional backend details.
    Version {
        #[arg(long)]
        verbose: bool,
    },
    /// Check source without native compilation.
    Check(Common),
    /// Compile a native binary beside the source or inspect compiler output.
    Build {
        #[command(flatten)]
        common: Common,
        #[command(flatten)]
        optimizations: target::Optimizations,
        #[arg(long)]
        emit: Option<Emit>,
        #[arg(long)]
        out_dir: Option<PathBuf>,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Build in temporary storage and run with arguments after --.
    Run {
        #[command(flatten)]
        common: Common,
        #[arg(last = true)]
        args: Vec<OsString>,
    },
    /// Print all lexical tokens and their original spans.
    Tokens(Common),
    /// Print the parsed syntax tree.
    Ast(Common),
    /// Print source after file-local macro expansion.
    Expand(Common),
}
#[derive(Clone, Default, Args)]
struct Project {
    #[arg(long, value_delimiter = ',')]
    features: Vec<String>,
    /// Use a stable virtual source root in DWARF and panic locations.
    #[arg(long)]
    reproducible: bool,
    #[arg(long)]
    no_default_features: bool,
    #[arg(skip)]
    dev: bool,
    #[arg(skip)]
    update: bool,
    #[arg(skip)]
    workspace_profile: Option<String>,
    /// Visit every member of a workspace (the default at a virtual root).
    #[arg(long, conflicts_with = "package")]
    workspace: bool,
    /// Maximum parallel workspace builds or tests.
    #[arg(long, short='j',default_value_t=1,value_parser=clap::value_parser!(u16).range(1..=64))]
    jobs: u16,
    /// Report elapsed time per build target.
    #[arg(long)]
    timings: bool,
    /// Target triple or board TOML. Repeat for a multi-target build.
    #[arg(long)]
    target: Vec<PathBuf>,

    #[arg(skip)]
    selected: Option<Target>,
    /// Select a single member of a virtual workspace.
    #[arg(short = 'p', long)]
    package: Option<String>,
    #[arg(skip)]
    workspace_output: Option<PathBuf>,
    #[arg(long)]
    manifest_path: Option<PathBuf>,
    #[arg(long)]
    locked: bool,
    #[arg(long)]
    offline: bool,
    #[arg(long)]
    frozen: bool,
}
impl Project {
    fn build_root(&self, g: &Graph) -> PathBuf {
        self.workspace_output
            .clone()
            .unwrap_or_else(|| g.root.join("build"))
    }
    fn graph(&self) -> Result<Graph> {
        let mut t = self.selected;
        if t.is_none()
            && let Some(name) = self.target.first()
        {
            if self.target.len() > 1 {
                bail!("multiple targets require build");
            }
            t = Some(target::lookup(
                name.to_str().context("expected a target triple")?,
            )?);
        }
        Graph::for_project(self, t)
    }
}
#[derive(Clone, Args)]
struct Common {
    /// Enable a compile-time flag (repeatable). Target flags are set by the compiler.
    #[arg(long, value_parser = parse_flag)]
    cfg: Vec<String>,
    /// A single UTF-8 .tep source.
    file: Option<PathBuf>,
    #[command(flatten)]
    project: Project,
    #[arg(long)]
    lib: bool,
    #[arg(skip)]
    board: Option<target::Board>,
    #[command(flatten)]
    tools: target::Settings,
    #[arg(skip)]
    optimizations: target::Optimizations,
    /// Minimum CPU or SIMD feature. Use native for a release build on this host.
    #[arg(long)]
    target_cpu: Option<String>,
    #[arg(long, conflicts_with = "profile")]
    release: bool,
    #[arg(long,value_parser=["dev","release","test","size"])]
    profile: Option<String>,
    #[arg(long,value_parser=["human","json"],default_value="human")]
    message_format: String,
    #[arg(long,value_parser=["auto","always","never"],default_value="auto")]
    color: String,
    #[arg(short, long)]
    verbose: bool,
}
#[derive(Clone, Copy, ValueEnum, PartialEq, Debug)]
enum Emit {
    Tokens,
    Ast,
    Expand,
    Typed,
    Mir,
    Ir,
    Asm,
    Obj,
    Header,
    Staticlib,
    Cdylib,
}
fn parse_flag(key: &str) -> std::result::Result<String, String> {
    if key.is_empty()
        || key.starts_with("target_")
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_=-.".contains(&b))
    {
        return Err("expected a nonempty flag using letters, digits, _, -, = or . without the reserved target_ prefix".into());
    }
    Ok(key.to_owned())
}
impl Common {
    fn profile(&self) -> &str {
        if self.release {
            "release"
        } else {
            self.profile.as_deref().unwrap_or("dev")
        }
    }
    fn diagnostic(&self, db: &Sources, d: &Diagnostic) {
        if self.message_format == "json" {
            println!("{}", d.json(db))
        } else {
            eprint!(
                "{}",
                d.render(
                    db,
                    self.color == "always"
                        || self.color == "auto" && std::io::stderr().is_terminal()
                )
            )
        }
    }
}
fn main() {
    let main = tep_frontend::profile::scope("main");
    let code = match {
        let _phase = tep_frontend::profile::scope("startup");
        toolchain::forward()
    }
    .and_then(|status| {
        status.map_or_else(
            || {
                execute({
                    let _phase = tep_frontend::profile::scope("arguments");
                    Cli::parse().command
                })
            },
            Ok,
        )
    }) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            3
        }
    };
    drop(main);
    tep_frontend::profile::finish();
    std::process::exit(code)
}
impl Action {
    fn project_mut(&mut self) -> Option<&mut Project> {
        match self {
            Self::Bench { common, .. }
            | Self::Debug {
                common, dap: false, ..
            }
            | Self::Test { common, .. }
            | Self::Build { common, .. }
            | Self::Run { common, .. }
            | Self::Lint { common, .. }
            | Self::Doc { common, .. }
            | Self::Interpret(common)
            | Self::Check(common)
                if common.file.is_none() =>
            {
                Some(&mut common.project)
            }
            Self::Vendor(p) | Self::Clean(p) | Self::Tree(p) | Self::Fetch(p) | Self::Update(p) => {
                Some(p)
            }
            _ => None,
        }
    }
}

fn execute(mut action: Action) -> Result<i32> {
    if matches!(action, Action::Watch(_) | Action::Test { watch: true, .. }) {
        interactive::enable();
        return workflow::watch(action);
    }
    if let Action::Test { common, .. } = &mut action {
        common.project.dev = true
    }
    if let Action::Update(project) = &mut action {
        project.update = true
    }
    if let Some(project) = action.project_mut()
        && let Some(members) = package::workspace(project)?
    {
        if members.len() > 1
            && matches!(
                action,
                Action::Debug { .. }
                    | Action::Run { .. }
                    | Action::Interpret(_)
                    | Action::Build {
                        output: Some(_),
                        ..
                    }
                    | Action::Doc {
                        out_dir: Some(_),
                        ..
                    }
            )
        {
            bail!("select one workspace member with --package NAME");
        }
        let ws_doc_index =
            if matches!(action, Action::Doc { out_dir: None, .. }) && members.len() > 1 {
                Some(package::discover(
                    action.project_mut().unwrap().manifest_path.as_deref(),
                )?)
            } else {
                None
            };
        let ws_preview = if ws_doc_index.is_some()
            && let Action::Doc { preview, .. } = &mut action
        {
            anyhow::ensure!(!preview.versioned, "select a package for versioned docs");
            Some(std::mem::take(preview))
        } else {
            None
        };
        let mut status = 0;
        let jobs = usize::from(action.project_mut().unwrap().jobs.max(1));
        if matches!(action, Action::Build { out_dir: None, .. }) && jobs > 1 && members.len() > 1 {
            for group in members.chunks(jobs) {
                std::thread::scope(|scope| -> Result<()> {
                    let mut handles = Vec::new();
                    for member in group {
                        let mut task = action.clone();
                        *task.project_mut().unwrap() = member.clone();
                        handles.push(
                            std::thread::Builder::new()
                                .stack_size(16 * 1024 * 1024)
                                .spawn_scoped(scope, move || {
                                    interactive::workspace_worker();
                                    execute_one(task)
                                })?,
                        );
                    }
                    for job in handles {
                        status = status.max(
                            job.join()
                                .map_err(|_| anyhow::anyhow!("package build panicked"))??,
                        );
                    }
                    Ok(())
                })?;
            }
            return Ok(status);
        }
        for member in members {
            *action.project_mut().unwrap() = member;
            status = status.max(execute_one(action.clone())?);
        }
        if status == 0
            && let Some(ws_root) = ws_doc_index
        {
            let member_list = package::workspace_roots(Some(&ws_root.join("tep.toml")), None)?;
            let selected = action
                .project_mut()
                .unwrap()
                .target
                .first()
                .map(|p| target::lookup(p.to_str().context("expected a target triple")?))
                .transpose()?;
            let index = doc::render_workspace_index(&ws_root, &member_list, selected)?;
            ws_preview
                .unwrap()
                .show(&index, Some(&ws_root.join("build")), false)?;
        }
        return Ok(status);
    }
    execute_one(action)
}

fn execute_one(mut action: Action) -> Result<i32> {
    if let Action::Build {
        common,
        output,
        out_dir,
        ..
    } = &action
        && common.project.target.len() > 1
    {
        if output.is_some() {
            bail!("choose a single target for --output");
        }
        let mut code = 0;
        for selection in &common.project.target {
            let mut build = action.clone();
            if let Action::Build {
                common,
                out_dir: dir,
                ..
            } = &mut build
            {
                common.project.target = vec![selection.clone()];
                if let Some(base) = out_dir {
                    let name = selection.file_stem().context("invalid target")?;
                    *dir = Some(base.join(name));
                }
            }
            code = code.max(execute_one(build)?);
        }
        return Ok(code);
    }
    if let Action::Build {
        common,
        optimizations,
        ..
    } = &mut action
    {
        common.optimizations = std::mem::take(optimizations);
    }
    let execution = matches!(action, Action::Run { .. } | Action::Test { .. });
    match &mut action {
        Action::Build { common, .. }
        | Action::Check(common)
        | Action::Run { common, .. }
        | Action::Doc { common, .. }
        | Action::Test { common, .. }
        | Action::Interpret(common)
        | Action::Lint { common, .. } => {
            if common.project.target.len() > 1 {
                bail!("multiple targets require build");
            }
            common.configure()?;
            if execution && common.spec().os == "none" {
                bail!("use build for freestanding targets and run images in an emulator")
            }
        }
        _ => {}
    }
    let is_lint = matches!(action, Action::Lint { .. });
    let deny = matches!(
        action,
        Action::Lint {
            deny_warnings: true,
            ..
        }
    );
    let missing_docs = matches!(
        action,
        Action::Lint {
            missing_docs: true,
            ..
        }
    );
    let interpret = matches!(action, Action::Interpret(_));
    let (common, emit, out_dir, output, run, check_only) = match action {
        Action::Toolchain { operation } => return toolchain::manage(operation),
        Action::Component { operation } => return toolchain::components(operation),
        Action::Doctor => return toolchain::doctor(),
        Action::Debug {
            common,
            args,
            dap,
            build_only,
        } => return debugger::run(common, args, dap, build_only),
        Action::Watch(_) => unreachable!(),
        Action::Bench {
            common,
            warmup,
            samples,
            args,
        } => return workflow::bench(common, warmup, samples, &args),
        Action::Repl => return repl::run(),
        Action::Lsp => return lsp::serve(),
        Action::Target { operation } => return target::manage(operation),
        Action::New {
            name,
            lib,
            template,
        } => return templates::create(&name, lib, true, template),
        Action::Init { lib, template } => {
            return templates::create(&std::env::current_dir()?, lib, false, template);
        }
        Action::Packages(cmd) => return cmd.run(),
        Action::Vendor(project) => {
            package::vendor(&project.graph()?)?;
            return Ok(0);
        }
        Action::Playground { dir, open, port } => return preview::playground(dir, open, port),
        Action::Doc {
            common,
            out_dir,
            preview,
        } => return doc::generate(&common, out_dir, &preview),
        Action::Tree(project) => {
            let g = project.graph()?;
            g.tree(&g.root, 0);
            return Ok(0);
        }
        Action::Fetch(project) | Action::Update(project) => {
            project.graph()?;
            return Ok(0);
        }
        Action::Clean(project) => {
            let g = project.graph()?;
            artifact::clean(&project.build_root(&g))?;
            return Ok(0);
        }
        Action::Test {
            common,
            filter,
            no_run,
            doc,
            settings,
            ..
        } => return harness::test(&common, filter.as_deref(), no_run, doc, &settings),
        Action::Lint { common, .. } => (common, None, None, None, None, true),
        Action::Fmt {
            file: Some(file),
            check,
            package,
            manifest_path,
            width,
        } => {
            if package.is_some() || manifest_path.is_some() {
                eprintln!("error: manifest and package options require project mode");
                return Ok(2);
            }
            return format_file(&file, check, width, None);
        }
        Action::Fmt {
            file: None,
            check,
            package,
            manifest_path,
            width,
        } => {
            let roots = package::workspace_roots(manifest_path.as_deref(), package.as_deref())?;
            let mut status = 0;
            for (_, root) in roots {
                let g = Graph::inspect(&root)?;
                for sub in ["src", "tests"] {
                    for f in harness::files(&g.root.join(sub))? {
                        status = status.max(format_file(&f, check, width, Some(&g))?)
                    }
                }
            }
            return Ok(status);
        }
        Action::Interpret(c) => (c, None, None, None, None, false),
        Action::Version { verbose } => {
            println!("tep {}", env!("CARGO_PKG_VERSION"));
            if verbose {
                let info = artifact::clang_version()?;
                println!(
                    "edition 1\nhost {HOST}\nbackend {}",
                    String::from_utf8_lossy(info)
                        .lines()
                        .next()
                        .unwrap_or("unknown")
                );
            }
            return Ok(0);
        }
        Action::Check(c) => (c, None, None, None, None, true),
        Action::Build {
            common,
            emit,
            out_dir,
            output,
            ..
        } => (common, emit, out_dir, output, None, false),
        Action::Run { common, args } => (common, None, None, None, Some(args), false),
        Action::Tokens(c) => (c, Some(Emit::Tokens), None, None, None, false),
        Action::Expand(c) => (c, Some(Emit::Expand), None, None, None, false),
        Action::Ast(c) => (c, Some(Emit::Ast), None, None, None, false),
    };
    if output.is_some() && out_dir.is_some() {
        eprintln!("error: choose either --output or --out-dir");
        return Ok(2);
    }
    let graph = if common.file.is_none() {
        Some(common.project.graph()?)
    } else {
        None
    };
    if graph.is_none()
        && (common.project.manifest_path.is_some()
            || common.project.package.is_some()
            || common.project.locked
            || common.project.frozen)
    {
        eprintln!("error: manifest and lockfile options require project mode");
        return Ok(2);
    }
    let mut paths = if let Some(g) = &graph {
        g.targets()?
    } else {
        vec![common.file.clone().unwrap()]
    };
    if common.board.is_some() && graph.is_some() {
        paths.retain(|p| p.ends_with("main.tep"))
    }
    if common.lib && graph.is_some() {
        paths.retain(|p| p.ends_with("lib.tep"))
    }
    if run.is_some() && graph.is_some() {
        paths.retain(|p| p.ends_with("main.tep"))
    }
    if paths.is_empty() {
        eprintln!("error: no matching target");
        return Ok(2);
    }
    if paths.len() > 1 && output.is_some() {
        eprintln!("error: choose a single target for --output");
        return Ok(2);
    }
    for file in paths {
        let plan = BuildPlan {
            common: &common,
            graph: graph.as_ref(),
            emit,
            out_dir: out_dir.as_deref(),
            output: output.clone(),
            run: run.as_deref(),
            check_only,
            interpret,
            deny,
            missing_docs,
            is_lint,
        };
        let start = std::time::Instant::now();
        if common.verbose {
            eprintln!(
                "Checking {} [{} {}]",
                file.display(),
                common.spec().triple,
                common.profile()
            )
        }
        let code = plan.process(&file)?;
        if common.project.timings {
            eprintln!(
                "{} [{}, {}] {:.2} ms",
                file.display(),
                common.spec().triple,
                common.profile(),
                start.elapsed().as_secs_f64() * 1000.0
            )
        }
        if code != 0 {
            return Ok(code);
        }
    }
    Ok(0)
}
struct BuildPlan<'a> {
    common: &'a Common,
    graph: Option<&'a Graph>,
    emit: Option<Emit>,
    out_dir: Option<&'a Path>,
    output: Option<PathBuf>,
    run: Option<&'a [OsString]>,
    check_only: bool,
    interpret: bool,
    deny: bool,
    missing_docs: bool,
    is_lint: bool,
}
impl BuildPlan<'_> {
    fn process(self, file: &Path) -> Result<i32> {
        let _phase = tep_frontend::profile::scope("target_build");
        let Self {
            common,
            graph,
            emit,
            out_dir,
            output,
            run,
            check_only,
            interpret,
            deny,
            missing_docs,
            is_lint,
        } = self;
        let board = common.board.as_ref();
        let t = common.spec();
        let browser = t.os == "unknown";
        if board.is_some()
            && (common.lib || matches!(emit, Some(Emit::Staticlib | Emit::Cdylib | Emit::Header)))
        {
            bail!("freestanding targets build images, assembly, IR or objects");
        }
        // Pre-frontend incremental cache check for builds that write an artifact file.
        let planned_exec = if let Some(g) = graph {
            file == g.root.join("src/main.tep")
        } else {
            true
        } && !common.lib
            && !matches!(emit, Some(Emit::Header | Emit::Staticlib | Emit::Cdylib));
        let planned_is_lib = (!planned_exec && !browser) || (t.os == "none" && board.is_none());
        let planned_emit = emit.or_else(|| {
            if planned_is_lib {
                graph.and_then(|g| match g.node().kind.as_str() {
                    "staticlib" => Some(Emit::Staticlib),
                    "cdylib" => Some(Emit::Cdylib),
                    _ => None,
                })
            } else {
                None
            }
        });
        let planned_kind = match planned_emit {
            Some(Emit::Obj) => Artifact::Object,
            Some(Emit::Staticlib) => Artifact::Static,
            Some(Emit::Cdylib) => Artifact::Shared,
            None if planned_is_lib => Artifact::Object,
            Some(Emit::Asm) => Artifact::Assembly,
            _ => Artifact::Executable,
        };
        common
            .optimizations
            .validate_output(planned_kind, planned_emit)?;
        let planned_path = if let Some(g) = graph {
            let dir = common
                .project
                .build_root(g)
                .join(t.triple)
                .join(common.profile())
                .join(if planned_is_lib { "lib" } else { "bin" });
            Some(out_dir.unwrap_or(&dir).join(&g.node().name))
        } else {
            file.file_stem().map(|stem| {
                let base = file.parent().unwrap_or(Path::new("."));
                let dir = if t.triple != HOST && board.is_none() {
                    base.join("build").join(t.triple).join(common.profile())
                } else {
                    base.to_path_buf()
                };
                out_dir.unwrap_or(&dir).join(stem)
            })
        }
        .map(|mut p| {
            if let Some(ext) = match planned_emit {
                Some(Emit::Obj) => Some("o"),
                Some(Emit::Staticlib) => Some("a"),
                Some(Emit::Cdylib) => Some(match t.os {
                    "windows" => "dll",
                    "macos" => "dylib",
                    _ => "so",
                }),
                None if t.arch == "wasm32" && !planned_is_lib => Some("wasm"),
                None if t.os == "windows" && !planned_is_lib => Some("exe"),
                Some(Emit::Header) => Some("h"),
                None if planned_is_lib => Some("o"),
                Some(Emit::Asm) => Some("s"),
                Some(Emit::Ir) => Some("ll"),
                _ => None,
            } {
                p.as_mut_os_string().push(format!(".{ext}"));
            }
            output.clone().unwrap_or(p)
        });
        let cache_eligible = board.is_none()
            && common.tools.sysroot.is_none()
            && !browser
            && !check_only
            && !interpret
            && run.is_none()
            && !deny
            && !missing_docs
            && !is_lint
            && !matches!(
                planned_emit,
                Some(Emit::Tokens | Emit::Ast | Emit::Expand | Emit::Typed | Emit::Mir)
            )
            && !(matches!(planned_emit, Some(Emit::Ir | Emit::Header))
                && output.is_none()
                && out_dir.is_none())
            && artifact::can_reuse(common, planned_kind);
        let cache_key = if cache_eligible
            && let Some(p) = planned_path.as_deref()
            && p != file
        {
            let ck = if let Some(g) = graph {
                cache::CacheKey::compute(common, g, file, p, planned_emit, planned_exec)?
            } else {
                cache::CacheKey::compute_single(common, file, p, planned_emit, planned_exec)?
            };
            if ck.try_hit(p, planned_kind, common)? {
                if common.verbose {
                    eprintln!("Fresh {}", p.display());
                }
                return Ok(0);
            }
            Some(ck)
        } else {
            None
        };
        if matches!(emit, Some(Emit::Tokens | Emit::Ast | Emit::Expand)) {
            let mut db = Sources::default();
            let bytes =
                fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
            let id = match db.add_bytes(file, bytes) {
                Ok(id) => id,
                Err(e) => {
                    common.diagnostic(&db, &e);
                    return Ok(1);
                }
            };
            let (tokens, errors) = lex(&db[id]);
            for e in &errors {
                common.diagnostic(&db, e)
            }
            if !errors.is_empty() {
                return Ok(1);
            }
            if emit == Some(Emit::Tokens) {
                for t in tokens {
                    println!("{}..{} {:?} {:?}", t.span.start, t.span.end, t.kind, t.raw);
                }
                return Ok(0);
            }
            if graph.is_some() && !tep_frontend::parser::macro_imports(&db[id], &tokens).is_empty()
            {
                let Some(unit) = modules::load(file, graph, false, common)? else {
                    return Ok(1);
                };
                db = unit.db;
            }
            let (module, errors) = parse(&db[id], &tokens);
            for e in &errors {
                common.diagnostic(&db, e)
            }
            if !errors.is_empty() {
                return Ok(1);
            }
            if emit == Some(Emit::Expand) {
                match tep_frontend::parser::expanded_source(&db[id], &tokens) {
                    Ok(source) => print!("{source}"),
                    Err(e) => {
                        common.diagnostic(&db, &e);
                        return Ok(1);
                    }
                }
                return Ok(0);
            }
            if emit == Some(Emit::Ast) {
                println!("{module:#?}");
                return Ok(0);
            }
        }
        let Some(unit) = modules::load(file, graph, false, common)? else {
            return Ok(1);
        };
        let mut db = unit.db;
        let mut config = unit.config;
        if common.lib {
            config.executable = false
        }
        if matches!(emit, Some(Emit::Header | Emit::Staticlib | Emit::Cdylib)) {
            config.executable = false
        }
        let is_lib = !config.executable && board.is_none() && !browser;
        if is_lib && run.is_some() {
            eprintln!("cannot run a library target");
            return Ok(2);
        }
        let emit = planned_emit;
        let module = unit.module;
        let check_config = config.clone();
        let mut program = match interactive::check(module, config) {
            Ok(program) => program,
            Err(errors) => {
                for e in &errors {
                    common.diagnostic(&db, e)
                }
                return Ok(1);
            }
        };
        if is_lint || missing_docs {
            program.warnings.extend(doc::lint(
                &db,
                &check_config,
                &program,
                missing_docs,
                is_lint,
            ));
        }
        for d in &program.warnings {
            common.diagnostic(&db, d)
        }
        if interpret {
            match tep_compiler::interpreter::interpret(&program, 10_000_000) {
                Ok(output) => {
                    print!("{}", output.stdout);
                    eprint!("{}", output.stderr);
                    return Ok(output.status);
                }
                Err(d) => {
                    common.diagnostic(&db, &d);
                    return Ok(1);
                }
            }
        }
        if deny && !program.warnings.is_empty() {
            return Ok(1);
        }
        if (browser || t.os == "none") && !program.world.libraries().is_empty() {
            bail!("freestanding images cannot request hosted libraries via @link");
        }
        if check_only {
            let _phase = tep_frontend::profile::scope("program_drop");
            drop((program, db));
            return Ok(0);
        }
        if emit == Some(Emit::Typed) {
            for (name, body) in &program.functions {
                println!("fn {name} -> {}", program.world.functions[name].output);
                for (n, local) in body.locals.iter().enumerate() {
                    println!(
                        "  _{n} {}: {}",
                        local.name.as_deref().unwrap_or("<temp>"),
                        local.ty
                    );
                }
            }
            return Ok(0);
        }
        if emit == Some(Emit::Mir) {
            println!("{:#?}", program.functions);
            return Ok(0);
        }
        let libs = program.world.libraries();
        let hosted = program.world.config.layer != tep_compiler::Layer::Core;
        let mut original = Vec::new();
        if common.project.reproducible {
            for src in &mut db.0 {
                original.push(src.path.clone());
                if src.path.is_absolute() {
                    let path = graph
                        .and_then(|g| {
                            g.nodes.iter().find_map(|(base, node)| {
                                src.path.strip_prefix(base.join("src")).ok().map(|rel| {
                                    PathBuf::from(format!(
                                        "/tep/{}-{}/src",
                                        node.name, node.version
                                    ))
                                    .join(rel)
                                })
                            })
                        })
                        .unwrap_or_else(|| {
                            Path::new("/tep").join(src.path.file_name().unwrap_or_default())
                        });
                    src.path = path;
                }
            }
        }
        let ir = if emit == Some(Emit::Header) {
            program.world.header()
        } else {
            tep_llvm::llvm_ir_with_options(
                &program,
                &db,
                common.target_cpu.as_deref(),
                board.as_ref().and_then(|t| t.panic_handler.as_deref()),
                tep_llvm::EmitOptions {
                    debug: emit != Some(Emit::Ir) && t.triple == HOST,
                    optimize: common.profile() == "release",
                },
            )?
        };
        for (src, path) in db.0.iter_mut().zip(original) {
            src.path = path
        }
        if emit == Some(Emit::Header) && output.is_none() && out_dir.is_none() {
            print!("{ir}");
            return Ok(0);
        }
        if emit == Some(Emit::Ir) && output.is_none() && out_dir.is_none() {
            print!("{ir}");
            return Ok(0);
        }
        let kind = planned_kind;
        if let Some(args) = run {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join(match t.os {
                "windows" => "program.exe",
                "wasi" => "program.wasm",
                _ => "program",
            });
            let mut cmd = common.command(&path)?;
            common.compile(&ir, &path, kind, &program)?;
            let status = cmd
                .args(args)
                .status()
                .with_context(|| format!("cannot execute {cmd:?}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                return Ok(status
                    .code()
                    .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)));
            }
            #[cfg(not(unix))]
            return Ok(status.code().unwrap_or(1));
        }
        let path = planned_path.context("missing filename")?;
        if path == file {
            bail!("refusing to overwrite source {}", file.display())
        }
        if browser && emit.is_none() {
            if path.extension().is_some_and(|ext| ext == "mjs") {
                bail!("choose a different output extension for the WebAssembly module");
            }
            if !program.world.functions.values().any(|s| s.export.is_some()) {
                bail!(
                    "a browser module requires an @export function. Use wasm32-wasip1 to run a command"
                );
            }
        }
        let graph_inputs = graph.map(|g| format!("{:?}", g.nodes)).unwrap_or_default();
        let identity = cache_key
            .as_ref()
            .map_or_else(|| common.identity(), |ck| ck.identity.clone());
        let key = artifact::key(
            &format!("{ir} {libs:?} {hosted} {graph_inputs} {}", identity.key),
            common.profile(),
            emit,
        )?;
        // The system linker chooses the actual file behind each -l input. Until
        // we can fingerprint that resolution, always relink external libraries.
        // Linker scripts can include other scripts. Always relink board images.
        let reuse = board.is_none()
            && identity.supports(kind)
            && artifact::can_reuse(common, kind)
            && common.tools.sysroot.is_none()
            && (libs.is_empty() || !matches!(kind, Artifact::Executable | Artifact::Shared));
        let fresh = artifact::publish(&path, &key, reuse, |temp| {
            if matches!(emit, Some(Emit::Ir | Emit::Header)) {
                fs::write(temp, &ir)?;
                Ok(())
            } else {
                common.compile_product(&ir, temp, kind, &program, reuse)
            }
        })?;
        if browser && kind == Artifact::Executable && emit.is_none() {
            let js = path.with_extension("mjs");
            let mut bindings = include_str!("browser.mjs").to_owned();
            let exports: Vec<_> = program
                .world
                .functions
                .values()
                .filter_map(|sig| sig.export.as_deref())
                .collect();
            bindings.push_str(&format!(
                "\nexport const functions = Object.freeze({});\n",
                serde_json::to_string(&exports)?
            ));
            let key = blake3::hash(bindings.as_bytes()).to_hex();
            artifact::build(&js, &key, |tmp| Ok(fs::write(tmp, bindings)?))?;
        }
        let mut header_record = None;
        if matches!(kind, Artifact::Static | Artifact::Shared) {
            let header = program.world.header();
            let hkey = artifact::key(&header, common.profile(), Some(Emit::Header))?;
            let h = path.with_extension("h");
            if h != path {
                artifact::build(&h, &hkey, |temp| Ok(fs::write(temp, header)?))?;
                header_record = Some((h, hkey));
            }
        }
        if let Some(ck) = &cache_key {
            let header_ref = header_record
                .as_ref()
                .map(|(p, k)| (p.as_path(), k.as_str()));
            ck.store(
                &key,
                header_ref,
                &libs,
                &db,
                &check_config,
                &program.warnings,
                &unit.probes,
                &unit.layouts,
            )?;
        }
        if common.verbose {
            eprintln!(
                "{} {}",
                if fresh { "Fresh" } else { "Built" },
                path.display()
            );
        }
        Ok(0)
    }
}
fn format_file(file: &Path, check: bool, width: u16, graph: Option<&Graph>) -> Result<i32> {
    let mut db = Sources::default();
    let id = match db.add_bytes(file, fs::read(file)?) {
        Ok(id) => id,
        Err(d) => {
            eprint!("{}", d.render(&db, false));
            return Ok(1);
        }
    };
    if let Some(graph) = graph
        && db[id].text.contains('!')
        && !tep_frontend::parser::macro_imports(&db[id], &lex(&db[id]).0).is_empty()
    {
        let (unit, errors) = modules::snapshot(file, Some(graph), false, &Default::default())?;
        for d in &errors {
            eprint!("{}", d.render(&unit.db, false));
        }
        if !errors.is_empty() {
            return Ok(1);
        }
        db = unit.db;
    }
    let out = match tep_frontend::format::format_with_width(&db[id], usize::from(width)) {
        Ok(text) => text,
        Err(errors) => {
            for d in errors {
                eprint!("{}", d.render(&db, false))
            }
            return Ok(1);
        }
    };
    if out != db[id].text {
        if check {
            eprintln!("would reformat {}", file.display());
            return Ok(1);
        }
        let path = file.canonicalize()?;
        let temp = tempfile::NamedTempFile::new_in(path.parent().context("invalid path")?)?;
        fs::write(temp.path(), out)?;
        fs::set_permissions(temp.path(), fs::metadata(&path)?.permissions())?;
        if fs::read_to_string(&path)? != db[id].text {
            bail!("source changed while formatting")
        }
        temp.persist(path)?;
    }
    Ok(0)
}
