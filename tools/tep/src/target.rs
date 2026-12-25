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
                runtime(&driver)?;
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

impl Common {
    pub fn spec(&self) -> Target {
        self.project
            .selected
            .unwrap_or_else(|| spec::lookup(HOST).unwrap_or(spec::TARGETS[0]))
    }

    pub fn configure(&mut self) -> Result<()> {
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
    pub fn identity(&self) -> String {
        format!(
            "{} {:?} {:?} {:?} reproducible={}",
            fingerprint(&self.driver()),
            self.cfg,
            self.target_cpu,
            self.spec(),
            self.project.reproducible
        )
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
        let driver = self.driver();
        let t = driver.target;
        let hosted = program.world.config.layer != tep_compiler::Layer::Core || t.os == "unknown";
        let local = tempfile::tempdir()?;
        let runtime = if t.os != "none"
            && hosted
            && matches!(
                kind,
                Artifact::Executable | Artifact::Shared | Artifact::Static
            ) {
            if driver.embedded() || driver.sysroot.is_some() {
                let path = local.path().join("runtime.o");
                driver.runtime(&path)?;
                Some(path)
            } else {
                Some(runtime(&driver)?)
            }
        } else {
            None
        };
        let exports: Vec<_> = program
            .world
            .functions
            .values()
            .filter_map(|s| s.export.clone())
            .collect();
        driver.compile(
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
        )
    }
}

fn fingerprint(driver: &tep_llvm::Toolchain) -> String {
    let mut hash = blake3::Hasher::new();
    hash.update(format!("{driver:?}").as_bytes());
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
    for (name, source) in tep_llvm::RUNTIME {
        hash.update(name.as_bytes());
        hash.update(source);
    }
    hash.finalize().to_hex().to_string()
}

fn runtime(driver: &tep_llvm::Toolchain) -> Result<PathBuf> {
    let key = fingerprint(driver);
    let object = cache::single_cache_dir()
        .join(driver.target.triple)
        .join("runtime")
        .join(format!("{key}.o"));
    artifact::publish(&object, &key, true, |path| driver.runtime(path))?;
    Ok(object)
}
