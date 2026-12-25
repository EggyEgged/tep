//! Explicit board descriptions. Input paths are relative to the specification.
use super::*;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    triple: String,
    pub entry: String,
    pub startup: PathBuf,
    pub linker_script: PathBuf,
    pub panic_handler: Option<String>,
    pub heap_provider: Option<PathBuf>,
}

impl Board {
    pub fn load(path: &Path) -> Result<Self> {
        let mut target: Self = toml::from_str(
            &fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?,
        )
        .context("invalid target specification")?;
        if lookup(&target.triple)?.os != "none" {
            bail!("expected a freestanding target triple");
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
        if let Some(p) = target.heap_provider.as_mut() {
            *p = parent
                .join(&*p)
                .canonicalize()
                .context("missing board heap provider")?;
        }
        Ok(target)
    }
}

use std::env;
use tep_compiler::target::{self as spec, Target};

pub fn lookup(triple: &str) -> Result<Target> {
    spec::lookup(triple)
        .with_context(|| format!("unknown target '{triple}'. Run 'tep target list'"))
}

#[derive(Clone, Subcommand)]
pub enum Operation {
    List,
    Info {
        triple: String,
    },
    /// Register local tools, probing Clang and compiling the target runtime.
    Add {
        triple: String,
        #[command(flatten)]
        tools: Settings,
    },
    /// Forget this registration. Installed tools and SDKs are untouched.
    Remove {
        triple: String,
    },
}

#[derive(Clone, Debug, Default, Args, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Target C compiler driver, e.g. aarch64-linux-gnu-gcc or zig.
    #[arg(long)]
    pub linker: Option<PathBuf>,
    #[arg(long)]
    pub sysroot: Option<PathBuf>,
    /// Runner and fixed arguments, separated by whitespace. No shell expansion.
    #[arg(long)]
    pub runner: Option<String>,
}

fn registration(t: Target) -> Result<PathBuf> {
    let base = env::var_os("TEP_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".tep")))
        .context("set TEP_HOME or HOME for local target registrations")?;
    Ok(base.join("targets").join(format!("{}.toml", t.triple)))
}

fn registered(t: Target) -> Result<Settings> {
    let Ok(path) = registration(t) else {
        return Ok(Settings::default());
    };
    if !path.try_exists()? {
        return Ok(Settings::default());
    }
    if !artifact::matches_receipt(&path, None)? {
        bail!("invalid target registration {}", path.display());
    }
    Ok(toml::from_str(&fs::read_to_string(path)?)?)
}

pub fn manage(op: Operation) -> Result<i32> {
    match op {
        Operation::List => {
            for t in spec::TARGETS {
                let registered = registration(*t).is_ok_and(|p| p.is_file());
                println!(
                    "{}{}{}",
                    t.triple,
                    if t.triple == HOST { " (host)" } else { "" },
                    if registered { " (registered)" } else { "" }
                );
            }
        }
        Operation::Info { triple } => {
            let t = lookup(&triple)?;
            let cfg = registered(t)?;
            let driver = tep_llvm::Toolchain::discover(t, cfg.linker, cfg.sysroot);
            println!(
                "target {}\nLLVM {}\narch {}\nos {}\nenv {}\nABI {}\nformat {}\npointer width {}\nendian {}\ndata layout {}\nfeatures {}\nmax atomic bits {}\nruntime {}\nlinker {:?}\nsysroot {:?}\nrunner {:?}",
                t.triple,
                t.llvm_triple,
                t.arch,
                t.os,
                t.env,
                t.abi,
                t.format,
                t.pointer_width,
                t.endian,
                t.data_layout,
                t.features.join(","),
                t.max_atomic,
                match t.os {
                    "none" => "core and board startup",
                    "unknown" => "core, alloc and pure std",
                    "linux" => "Linux libc",
                    "wasi" => "WASI Preview 1 subset",
                    _ => "experimental platform subset",
                },
                driver.linker.unwrap_or_else(|| if t.os == "none" {
                    "ld.lld".into()
                } else {
                    tep_llvm::clang().get_program().into()
                }),
                driver.sysroot,
                cfg.runner
            );
        }
        Operation::Add { triple, mut tools } => {
            let t = lookup(&triple)?;
            let path = registration(t)?;
            if let Some(p) = tools.sysroot.as_mut() {
                *p = p.canonicalize().context("invalid sysroot")?;
            }
            if let Some(p) = tools.linker.as_mut()
                && p.components().count() > 1
            {
                *p = p.canonicalize().context("invalid linker")?;
            }
            let driver =
                tep_llvm::Toolchain::discover(t, tools.linker.clone(), tools.sysroot.clone());
            let dir = tempfile::tempdir()?;
            let probe = format!(
                "target triple = \"{}\"\ndefine void @probe() {{ ret void }}\n",
                t.llvm_triple
            );
            driver.compile(
                &probe,
                &dir.path().join("probe.o"),
                Artifact::Object,
                "dev",
                &Default::default(),
            )?;
            if t.os != "none" {
                driver.runtime(&dir.path().join("runtime.o"))?;
            }
            // Persist the discovered local selection so a later shell need not
            // repeat environment hints such as TEP_ZIG or WASI_SDK_PATH.
            tools.linker = driver.linker;
            tools.sysroot = driver.sysroot;
            let text = toml::to_string(&tools)?;
            artifact::build(&path, &blake3::hash(text.as_bytes()).to_hex(), |p| {
                Ok(fs::write(p, text)?)
            })?;
            println!(
                "Registered {} locally (object probe passed, final link untested)",
                t.triple
            );
        }
        Operation::Remove { triple } => {
            let path = registration(lookup(&triple)?)?;
            if !artifact::matches_receipt(&path, None)? {
                bail!("no unchanged registration for {triple}");
            }
            fs::remove_file(&path)?;
            fs::remove_file(artifact::receipt(&path))?;
            println!("Removed registration for {triple}");
        }
    }
    Ok(0)
}

#[derive(Clone, Debug, Default, Args)]
pub struct Optimizations {
    /// Override release optimization (default 3).
    #[arg(long, value_parser = clap::value_parser!(u8).range(2..=3))]
    opt_level: Option<u8>,
    /// Link the program and hosted runtime as bitcode (Linux host, LLD).
    #[arg(long, value_parser = ["thin", "full"])]
    lto: Option<String>,
    /// Instrument a hosted release executable for LLVM profile collection.
    #[arg(long, conflicts_with = "pgo_use")]
    pgo_generate: bool,
    /// Use an indexed LLVM IR profile for a hosted release executable.
    #[arg(long, value_name = "PROFILE")]
    pgo_use: Option<PathBuf>,
    #[arg(skip)]
    pub native: bool,
}

impl Optimizations {
    fn needs_link(&self) -> bool {
        self.lto.is_some() || self.pgo_generate || self.pgo_use.is_some()
    }
    pub fn external_inputs(&self) -> bool {
        self.native || self.needs_link()
    }
    fn enabled(&self) -> bool {
        self.opt_level.is_some() || self.external_inputs()
    }
    pub fn validate_output(&self, kind: Artifact, emit: Option<Emit>) -> Result<()> {
        if self.enabled()
            && !matches!(
                emit,
                None | Some(Emit::Obj | Emit::Asm | Emit::Staticlib | Emit::Cdylib)
            )
        {
            bail!("release optimization switches require machine code output");
        }
        if self.needs_link() && kind != Artifact::Executable {
            bail!("LTO and PGO require a linked executable");
        }
        Ok(())
    }
    fn codegen(&self) -> tep_llvm::Codegen<'_> {
        tep_llvm::Codegen {
            native: self.native,
            release_o2: self.opt_level == Some(2),
            lto: self.lto.as_deref().map(|mode| match mode {
                "thin" => tep_llvm::Lto::Thin,
                "full" => tep_llvm::Lto::Full,
                _ => unreachable!("validated by Clap"),
            }),
            pgo: if self.pgo_generate {
                Some(tep_llvm::Pgo::Generate)
            } else {
                self.pgo_use.as_deref().map(tep_llvm::Pgo::Use)
            },
            ..Default::default()
        }
    }
}

impl Common {
    pub fn spec(&self) -> Target {
        self.project
            .selected
            .unwrap_or_else(|| spec::lookup(HOST).unwrap_or(spec::TARGETS[0]))
    }

    pub fn configure(&mut self) -> Result<()> {
        let _phase = tep_frontend::profile::scope("target_configuration");
        let root = if self.file.is_none() {
            Some(package::discover(self.project.manifest_path.as_deref())?)
        } else {
            None
        };
        if self.project.target.is_empty()
            && let Some(root) = &root
            && let Some(path) = package::board(root)?
        {
            self.project.target.push(path);
        }
        let t = match self.project.target.first() {
            Some(p) if p.extension().is_some_and(|e| e == "toml") => {
                let board = Board::load(p)?;
                let t = lookup(&board.triple)?;
                self.board = Some(board);
                t
            }
            Some(name) => lookup(name.to_str().context("expected a target triple")?)?,
            None => package::default_target(root.as_deref())?,
        };
        self.project.selected = Some(t);
        let local = registered(t)?;
        let project = package::settings(root.as_deref(), t)?;
        self.target_cpu = self.target_cpu.take().or(project.cpu);
        if !self.release && self.profile.is_none() {
            self.profile = project
                .profile
                .or_else(|| self.project.workspace_profile.clone());
        }
        if let Some(profile) = self.profile.as_deref()
            && !matches!(profile, "dev" | "release" | "size" | "test")
        {
            bail!("unknown profile {profile}");
        }
        if self.target_cpu.as_deref() == Some("native") {
            // Host tuning affects instruction selection only. The explicit ISA
            // tiers continue to be the source of target_feature guarantees.
            if t.triple != HOST || t.arch != "x86_64" {
                bail!("--target-cpu native requires the x86-64 host target");
            }
            if self.optimizations.lto.is_some() {
                // The LTO plugin receives the CPU name without Clang's full
                // list of disabled host features on some installations.
                bail!("choose an explicit CPU tier with LTO");
            }
            self.optimizations.native = true;
            self.target_cpu = None;
        }
        if self.optimizations.enabled() && self.profile() != "release" {
            bail!("optimization switches require the release profile");
        }
        self.cfg.extend(project.cfg);
        self.config()?;
        self.tools.runner = self.tools.runner.take().or(project.runner).or(local.runner);
        self.tools.linker = self.tools.linker.take().or(project.linker).or(local.linker);
        self.tools.sysroot = self
            .tools
            .sysroot
            .take()
            .or(project.sysroot)
            .or(local.sysroot);
        if self.optimizations.needs_link() && (t.os != "linux" || !self.driver().embedded()) {
            bail!("LTO and PGO require the default Linux host driver and sysroot");
        }
        if let Some(path) = &self.optimizations.pgo_use
            && !path.is_file()
        {
            bail!("missing LLVM profile {}", path.display());
        }
        Ok(())
    }

    pub fn config(&self) -> Result<Config> {
        Config {
            cfg: self.cfg.iter().cloned().collect(),
            layer: if self
                .board
                .as_ref()
                .is_some_and(|b| b.heap_provider.is_some())
            {
                tep_compiler::Layer::Alloc
            } else {
                tep_compiler::Layer::Std
            },
            ..Config::default()
        }
        .with_target(self.spec())
        .with_cpu(self.target_cpu.as_deref())
        .map_err(anyhow::Error::msg)
    }
    fn driver(&self) -> tep_llvm::Toolchain {
        tep_llvm::Toolchain::discover(
            self.spec(),
            self.tools.linker.clone(),
            self.tools.sysroot.clone(),
        )
    }
    pub fn identity(&self) -> Identity {
        let (fingerprint, native) = fingerprint(&self.driver());
        let key = format!(
            "{} {:?} {:?} {:?} {:?} reproducible={}",
            fingerprint,
            self.optimizations,
            self.cfg,
            self.target_cpu,
            self.spec(),
            self.project.reproducible
        );
        Identity { key, native }
    }

    pub fn command(&self, path: &Path) -> Result<Command> {
        if let Some(runner) = &self.tools.runner {
            let mut args = runner.split_whitespace();
            let mut cmd = Command::new(args.next().context("empty runner")?);
            cmd.args(args).arg(path);
            return Ok(cmd);
        }
        let t = self.spec();
        if t.triple == HOST {
            return Ok(Command::new(path));
        }
        if t.os == "wasi"
            && let Some(rt) = tep_llvm::find("wasmtime")
        {
            let mut cmd = Command::new(rt);
            cmd.arg(path);
            return Ok(cmd);
        }
        bail!(
            "cannot run {} on {HOST}. Set --runner, for example 'qemu-aarch64 -L /usr/aarch64-linux-gnu' or 'wasmtime'",
            t.triple
        )
    }

    pub fn compile(
        &self,
        ir: &str,
        path: &Path,
        kind: Artifact,
        program: &tep_compiler::Program,
    ) -> Result<()> {
        self.compile_product(ir, path, kind, program, false)
    }

    pub fn compile_product(
        &self,
        ir: &str,
        path: &Path,
        kind: Artifact,
        program: &tep_compiler::Program,
        reusable: bool,
    ) -> Result<()> {
        let driver = self.driver();
        let t = driver.target;
        let mut codegen = self.optimizations.codegen();
        let hosted = program.world.config.layer != tep_compiler::Layer::Core || t.os == "unknown";
        let local = tempfile::tempdir()?;
        let runtime = if t.os != "none"
            && hosted
            && matches!(
                kind,
                Artifact::Executable | Artifact::Shared | Artifact::Static
            ) {
            // The default host copies a precompiled runtime. An external SDK
            // can select headers that the driver cannot enumerate, so keep
            // its object private to this invocation.
            let path = local.path().join("runtime.o");
            driver.runtime_with_lto(&path, codegen.lto)?;
            Some(path)
        } else {
            None
        };
        let exports: Vec<_> = program
            .world
            .functions
            .values()
            .filter_map(|s| s.export.clone())
            .collect();
        // An executable qualifies for reuse only on the exact package-managed
        // installation and with no custom driver, SDK, search path or libraries.
        let plan = include_str!(concat!(env!("OUT_DIR"), "/link-plan.txt"));
        codegen.development_link = (reusable && !plan.is_empty()).then_some(plan);
        driver.compile_with(
            ir,
            path,
            kind,
            self.profile(),
            &tep_llvm::Link {
                libraries: &program.world.libraries(),
                exports: &exports,
                runtime: runtime.as_deref(),
                board: self.board.as_ref().map(|b| tep_llvm::Image {
                    entry: &b.entry,
                    startup: &b.startup,
                    script: &b.linker_script,
                    heap_provider: b.heap_provider.as_deref(),
                }),
            },
            &codegen,
        )
    }
}

#[path = "installation.rs"]
mod installation;

#[derive(Clone)]
pub struct Identity {
    pub key: String,
    native: bool,
}

impl Identity {
    /// A version string and driver contents can identify code generation,
    /// but cannot enumerate an unknown installation's startup objects or CRT.
    pub fn supports(&self, kind: Artifact) -> bool {
        self.native || matches!(kind, Artifact::Object | Artifact::Assembly)
    }
}

fn fingerprint(driver: &tep_llvm::Toolchain) -> (String, bool) {
    let _phase = tep_frontend::profile::scope("toolchain_identity");
    let mut hash = blake3::Hasher::new();
    hash.update(format!("{driver:?}").as_bytes());
    hash.update(env!("TEP_BUILD_ID").as_bytes());
    let clang = tep_llvm::clang();
    let path = driver
        .linker
        .as_deref()
        .unwrap_or(Path::new(clang.get_program()));
    let full = if path.components().count() == 1 {
        tep_llvm::find(&path.to_string_lossy())
    } else {
        Some(path.to_path_buf())
    };
    for p in full
        .iter()
        .chain(driver.sysroot.iter())
        .chain(env::current_exe().iter())
    {
        hash.update(p.as_os_str().as_encoded_bytes());
        if let Ok(meta) = p.metadata() {
            hash.update(format!("{} {:?}", meta.len(), meta.modified()).as_bytes());
        }
    }
    // The build identity already covers the embedded standard library,
    // compiler sources and every runtime source, including cross runtimes.
    for key in [
        "PATH",
        "TEP_CLANG",
        "LD_LIBRARY_PATH",
        "LIBRARY_PATH",
        "SDKROOT",
        "TEP_ZIG",
        "WASI_SDK_PATH",
        "SOURCE_DATE_EPOCH",
        "MACOSX_DEPLOYMENT_TARGET",
    ] {
        hash.update(key.as_bytes());
        hash.update(&[0]);
        if let Some(value) = env::var_os(key) {
            hash.update(value.as_encoded_bytes());
        }
        hash.update(&[0]);
    }
    let files = include_str!(concat!(env!("OUT_DIR"), "/native.txt"));
    let system = env!("TEP_SYSTEM_SNAPSHOT");
    let snapshot = installation::system_snapshot(files);
    if let Some(stamp) = &snapshot {
        hash.update(stamp.as_bytes());
    }
    let native = snapshot.is_some_and(|id| id.to_hex().as_str() == system)
        && env::var_os("TEP_CLANG").is_none()
        && ["clang", "ld", "opt", "llvm-ar"].into_iter().all(|tool| {
            tep_llvm::find(tool).is_some_and(|p| p == Path::new("/usr/bin").join(tool))
        });
    if native {
        if driver.linker.is_some()
            && let Some(tool) = &full
            && let Ok(digest) = artifact::file_digest(tool)
        {
            hash.update(digest.as_bytes());
        }
        tep_frontend::profile::count("system_toolchain_hits", 1);
        hash.update(system.as_bytes());
    } else {
        tep_frontend::profile::count("system_toolchain_misses", 1);
        // No compatible native snapshot, e.g. a distributed binary. Preserve
        // ordinary version discovery and include resolved driver contents.
        if let Ok(version) = tep_llvm::clang().arg("--version").output() {
            hash.update(&version.stdout);
        }
        for path in full
            .iter()
            .cloned()
            .chain(
                ["clang", "opt", "ld", "llvm-ar"]
                    .into_iter()
                    .filter_map(tep_llvm::find),
            )
            .collect::<std::collections::BTreeSet<_>>()
        {
            hash.update(path.as_os_str().as_encoded_bytes());
            if let Ok(digest) = artifact::file_digest(&path) {
                hash.update(digest.as_bytes());
            }
        }
    }
    (hash.finalize().to_hex().to_string(), native)
}
