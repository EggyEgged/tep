//! A C driver handles platform CRT, libc and linker selection. Only Clang
//! consumes generated IR. No cross build may use the embedded host object.
mod live;

use super::*;
use std::path::PathBuf;
use tep_compiler::target::Target;

include!(concat!(env!("OUT_DIR"), "/runtime.rs"));

#[derive(Clone, Copy, Debug)]
pub enum Lto {
    Thin,
    Full,
}

impl Lto {
    fn flag(self) -> &'static str {
        match self {
            Self::Thin => "-flto=thin",
            Self::Full => "-flto=full",
        }
    }
}

pub enum Pgo<'a> {
    Generate,
    Use(&'a Path),
}

/// Driver-provided code generation decisions. The default retains the normal
/// toolchain selected by the profile and target.
#[derive(Default)]
pub struct Codegen<'a> {
    /// A validated Clang linker plan, one argument per line.
    pub development_link: Option<&'a str>,
    pub release_o2: bool,
    pub native: bool,
    pub lto: Option<Lto>,
    pub pgo: Option<Pgo<'a>>,
}

#[derive(Clone, Debug)]
pub struct Toolchain {
    pub target: Target,
    pub linker: Option<PathBuf>,
    pub sysroot: Option<PathBuf>,
}

pub fn find(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|p| p.join(name))
        .find(|p| p.is_file())
}

fn run_tool(phase: &'static str, cmd: &mut Command) -> Result<()> {
    let _phase = tep_frontend::profile::scope(phase);
    tep_frontend::profile::count("backend_subprocesses", 1);
    execute(cmd)
}

impl Toolchain {
    pub fn discover(target: Target, linker: Option<PathBuf>, mut sysroot: Option<PathBuf>) -> Self {
        let _phase = tep_frontend::profile::scope("toolchain_discovery");
        let linker = linker.or_else(|| {
            if target.triple == HOST || matches!(target.os, "unknown" | "none") {
                return None;
            }
            if target.os == "macos" && sysroot.is_none() {
                sysroot = env::var_os("SDKROOT").map(PathBuf::from).or_else(|| {
                    let out = Command::new("xcrun")
                        .args(["--sdk", "macosx", "--show-sdk-path"])
                        .output()
                        .ok()?;
                    out.status
                        .success()
                        .then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
                });
            }
            if target.os == "wasi"
                && let Some(sdk) = env::var_os("WASI_SDK_PATH")
            {
                return Some(PathBuf::from(sdk).join("bin/clang"));
            }
            let prefix = match target.os {
                "linux" => target
                    .triple
                    .replace("-unknown-", "-")
                    .replace("armv7-", "arm-"),
                "windows" if target.env == "gnu" => format!("{}-w64-mingw32", target.arch),
                _ => String::new(),
            };
            if !prefix.is_empty()
                && let Some(cc) = find(&format!("{prefix}-gcc"))
            {
                return Some(cc);
            }
            if sysroot.is_none()
                && (matches!(target.os, "linux" | "wasi")
                    || target.os == "windows" && target.env == "gnu")
            {
                return env::var_os("TEP_ZIG")
                    .map(PathBuf::from)
                    .or_else(|| find("zig"));
            }
            None
        });
        Self {
            target,
            linker,
            sysroot,
        }
    }

    fn driver(&self) -> Result<Command> {
        let t = self.target;
        let mut cmd = self
            .linker
            .as_deref()
            .map(Command::new)
            .unwrap_or_else(clang);
        let name = Path::new(cmd.get_program())
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if name == "zig" {
            let arch = t.arch;
            let zig = match t.os {
                "wasi" => "wasm32-wasi".into(),
                "macos" => format!("{arch}-macos"),
                "linux" => format!(
                    "{arch}-linux-{}.2.36",
                    if arch == "arm" { "gnueabihf" } else { "gnu" }
                ),
                "windows" if t.env == "gnu" => format!("{arch}-windows-gnu"),
                _ => bail!("unsupported Zig driver target {}", t.triple),
            };
            cmd.args(["cc", "-target", &zig]);
            if arch == "arm" {
                cmd.arg("-mcpu=generic+v7a+vfp3");
            }
        } else if self.linker.is_none() || name.starts_with("clang") {
            cmd.args(["-target", t.llvm_triple]);
            if t.triple != HOST && t.os != "wasi" && !(t.os == "macos" && cfg!(target_os = "macos"))
            {
                cmd.arg("-fuse-ld=lld");
            }
        }
        if let Some(root) = &self.sysroot {
            if !root.is_dir() {
                bail!("missing sysroot {}", root.display());
            }
            if t.os == "macos" {
                cmd.arg("-isysroot").arg(root);
            } else {
                let mut flag = std::ffi::OsString::from("--sysroot=");
                flag.push(root);
                cmd.arg(flag);
            }
        }
        Ok(cmd)
    }

    pub fn embedded(&self) -> bool {
        self.target.triple == HOST && self.linker.is_none() && self.sysroot.is_none()
    }

    pub fn runtime(&self, output: &Path) -> Result<()> {
        self.runtime_with_lto(output, None)
    }

    pub fn runtime_with_lto(&self, output: &Path, lto: Option<Lto>) -> Result<()> {
        let _phase = tep_frontend::profile::scope("native_runtime");
        if self.embedded() && lto.is_none() {
            return Ok(fs::write(output, HOST_OBJECT)?);
        }
        let dir = tempfile::tempdir()?;
        for &(name, data) in RUNTIME {
            fs::write(dir.path().join(name), data)?;
        }
        let t = self.target;
        let browser = t.os == "unknown";
        // A user-selected generic driver can silently compile for the host.
        // Reject that before publishing a wrong-architecture runtime archive.
        let arch = match t.arch {
            "arm" => "__arm__",
            "aarch64" => "__aarch64__",
            "x86" => "__i386__",
            "x86_64" => "__x86_64__",
            "riscv64" => "__riscv",
            "wasm32" => "__wasm32__",
            _ => bail!("no C ABI probe for {}", t.triple),
        };
        let os = match t.os {
            "linux" => "__linux__",
            "windows" => "_WIN32",
            "wasi" => "__wasi__",
            "macos" => "__APPLE__",
            "unknown" => "__wasm__",
            _ => bail!("no hosted runtime for {}", t.triple),
        };
        let probe = dir.path().join("target.h");
        fs::write(
            &probe,
            format!(
                "#if !defined({arch}) || !defined({os}) || __SIZEOF_POINTER__ * 8 != {}\n#error C driver target mismatch for {}\n#endif\n",
                t.pointer_width, t.triple
            ),
        )?;
        let mut cmd = self.driver()?;
        cmd.arg("-include").arg(&probe);
        if let Some(mode) = lto {
            // Keep fallible allocation calls visible even if whole-program
            // inlining exposes a matching, otherwise dead destruction.
            cmd.arg(mode.flag()).args([
                "-fno-builtin-malloc",
                "-fno-builtin-realloc",
                "-fno-builtin-calloc",
                "-fno-builtin-free",
                "-fno-builtin-posix_memalign",
                "-ffp-contract=off",
                "-fno-strict-aliasing",
            ]);
        }
        if browser {
            cmd.args(["-ffreestanding", "-fno-builtin", "-nostdlib"]);
        }
        if matches!(t.os, "linux" | "macos") {
            cmd.args(["-pthread", "-fPIC"]);
        }
        cmd.args([
            "-std=c17",
            "-O2",
            "-ffunction-sections",
            "-fdata-sections",
            "-c",
        ])
        .arg(dir.path().join(if browser { "linear.c" } else { "host.c" }))
        .arg("-o")
        .arg(output);
        run_tool("runtime_compile", &mut cmd).with_context(||format!("cannot compile {} runtime. Configure a target C driver with --linker and matching headers with --sysroot",t.triple))
    }

    pub fn compile(
        &self,
        ir: &str,
        output: &Path,
        kind: Artifact,
        profile: &str,
        link: &Link<'_>,
    ) -> Result<()> {
        self.compile_with(ir, output, kind, profile, link, &Codegen::default())
    }

    pub fn compile_with(
        &self,
        ir: &str,
        output: &Path,
        kind: Artifact,
        profile: &str,
        link: &Link<'_>,
        codegen: &Codegen<'_>,
    ) -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut source = dir.path().join("module.ll");
        {
            let _phase = tep_frontend::profile::scope("ir_write");
            tep_frontend::profile::count("ir_bytes", ir.len() as u64);
            if codegen.pgo.is_some() {
                // LLVM prefixes internal profile names with the IR filename.
                // A random temporary directory would orphan those counters
                // on every rebuild. Debug locations live in the DI metadata.
                use std::io::Write;
                let mut module = fs::File::create(&source)?;
                writeln!(module, r#"source_filename = "tep""#)?;
                module.write_all(ir.as_bytes())?;
            } else {
                fs::write(&source, ir)?;
            }
        }
        let object = dir.path().join("module.o");
        let t = self.target;
        // COFF resolves externals before section GC. Unused bundled helpers
        // can mention unavailable OS services. Preserve unoptimized live code.
        // On ELF, pruning unused helpers before generating DWARF avoids
        // invalid address ranges for symbols discarded by --gc-sections.
        let debug_link = t.os == "linux"
            && matches!(kind, Artifact::Executable | Artifact::Shared)
            && ir.contains("!llvm.dbg.cu");
        let unoptimized = matches!(profile, "dev" | "test");
        let all_live =
            debug_link && unoptimized && t.triple == HOST && kind == Artifact::Executable && {
                let _phase = tep_frontend::profile::scope("globaldce_proof");
                live::all_live(ir)
            };
        if (debug_link || matches!(t.os, "windows" | "macos" | "wasi" | "unknown"))
            && unoptimized
            && !all_live
        {
            let pruned = dir.path().join("live.bc");
            run_tool(
                "globaldce",
                Command::new("opt")
                    .arg("-passes=globaldce")
                    .arg(&source)
                    .arg("-o")
                    .arg(&pruned),
            )?;
            source = pruned;
        }
        let linking = matches!(
            kind,
            Artifact::Executable | Artifact::Static | Artifact::Shared
        );
        let mut cmd = clang();
        cmd.args([
            "-target",
            t.llvm_triple,
            "-x",
            "ir",
            "-ffunction-sections",
            "-fdata-sections",
        ]);
        if matches!(t.os, "linux" | "macos") {
            cmd.arg("-fPIC");
        }
        if t.os == "none" {
            cmd.args(["-ffreestanding", "-fno-pic"]);
            if t.arch == "x86_64" {
                cmd.arg("-mno-red-zone");
            }
            if t.arch == "riscv64" {
                cmd.args(["-mcmodel=medany", "-march=rv64imac", "-mabi=lp64"]);
            }
        }
        if codegen.native {
            cmd.arg("-march=native");
        }
        if let Some(mode) = codegen.lto {
            cmd.arg(mode.flag());
        }
        match codegen.pgo {
            Some(Pgo::Generate) => {
                cmd.arg("-fprofile-generate");
            }
            Some(Pgo::Use(path)) => {
                let mut flag = std::ffi::OsString::from("-fprofile-use=");
                flag.push(path);
                cmd.arg(flag).args([
                    "-mllvm",
                    "-pgo-warn-missing-function",
                    "-Werror=backend-plugin",
                    "-Werror=profile-instr-out-of-date",
                    "-Werror=profile-instr-unprofiled",
                ]);
            }
            None => {}
        }
        cmd.arg(match profile {
            "release" if codegen.release_o2 => "-O2",
            "release" => "-O3",
            "size" => "-Oz",
            _ => "-O0",
        })
        .arg(if kind == Artifact::Assembly {
            "-S"
        } else {
            "-c"
        })
        .arg(&source)
        .arg("-o")
        .arg(if linking { &object } else { output });
        run_tool("clang_codegen", &mut cmd)
            .with_context(|| format!("Clang cannot emit {}", t.triple))?;
        if !linking {
            return Ok(());
        }
        if kind == Artifact::Static {
            let mut ar = Command::new("llvm-ar");
            ar.arg("rcsD").arg(output).arg(&object);
            if let Some(runtime) = link.runtime {
                ar.arg(runtime);
            }
            return run_tool("archive", &mut ar);
        }
        if t.os == "none" {
            let board = link.board.as_ref().context(
                "bare-metal executable requires --target BOARD.toml with startup and linker script",
            )?;
            let boot = dir.path().join("startup.o");
            let bare_clang = || {
                let mut cc = clang();
                cc.args(["-target", t.llvm_triple, "-ffreestanding", "-fno-pic", "-c"]);
                if t.arch == "riscv64" {
                    cc.args(["-mcmodel=medany", "-march=rv64imac", "-mabi=lp64"]);
                }
                if t.arch == "x86_64" {
                    cc.arg("-mno-red-zone");
                }
                cc
            };
            run_tool(
                "startup_object",
                bare_clang()
                    .args(["-x", "assembler-with-cpp"])
                    .arg(board.startup)
                    .arg("-o")
                    .arg(&boot),
            )?;
            let mut ld = Command::new(self.linker.as_deref().unwrap_or(Path::new("ld.lld")));
            ld.args([
                "-static",
                "--fatal-warnings",
                "--gc-sections",
                "-e",
                board.entry,
                "-T",
            ])
            .arg(board.script)
            .arg(&boot)
            .arg(object);
            if let Some(provider) = board.heap_provider {
                for &(name, data) in RUNTIME {
                    fs::write(dir.path().join(name), data)?;
                }
                let linear = dir.path().join("linear.c");
                for (src, name) in [(provider, "provider.o"), (linear.as_path(), "linear.o")] {
                    let obj = dir.path().join(name);
                    run_tool(
                        "board_object",
                        bare_clang()
                            .args([
                                "-DTEP_BOARD",
                                "-ffunction-sections",
                                "-fdata-sections",
                                "-O2",
                                "-x",
                                "c",
                            ])
                            .args((t.arch == "aarch64").then_some("-mstrict-align"))
                            .arg(src)
                            .arg("-o")
                            .arg(&obj),
                    )?;
                    ld.arg(obj);
                }
            }
            return run_tool("link", ld.arg("-o").arg(output));
        }
        if t.arch == "wasm32" && kind == Artifact::Shared {
            bail!(
                "WebAssembly shared libraries are unsupported. Build a module with @export functions"
            );
        }
        let mut cmd = self.driver()?;
        let products = dir.path().join("linked");
        fs::create_dir(&products)?;
        let binary = if kind == Artifact::Shared {
            products.join(output.file_name().context("missing library filename")?)
        } else if t.os == "windows" {
            products.join("program.exe")
        } else {
            products.join("program")
        };
        if let Some(plan) = codegen.development_link
            && let Some(runtime) = link.runtime
            && profile == "dev"
            && kind == Artifact::Executable
            && self.embedded()
            && t.triple == "x86_64-pc-linux-gnu"
            && link.libraries.is_empty()
        {
            let mut ld = Command::new("/usr/bin/ld");
            for arg in plan.lines() {
                ld.arg(match arg {
                    "module.o" => &object,
                    "runtime.o" => runtime,
                    "program" => &binary,
                    _ => Path::new(arg),
                });
            }
            tep_frontend::profile::count("link_plan_hits", 1);
            run_tool("link", &mut ld).context("linking with the host Clang plan failed")?;
            fs::copy(binary, output)?;
            return Ok(());
        }
        if let Some(mode) = codegen.lto {
            cmd.arg(mode.flag())
                .arg("-fuse-ld=lld")
                .arg(if codegen.release_o2 { "-O2" } else { "-O3" });
        }
        if matches!(codegen.pgo, Some(Pgo::Generate)) {
            cmd.arg("-fprofile-generate");
        }
        if kind == Artifact::Shared
            && t.env == "msvc"
            && link.runtime.is_none()
            && link.libraries.is_empty()
        {
            let mut flag = std::ffi::OsString::from("/out:");
            flag.push(&binary);
            run_tool(
                "link",
                Command::new("lld-link")
                    .args(["/dll", "/noentry", "/nodefaultlib"])
                    .arg(flag)
                    .arg(&object),
            )?;
            fs::copy(binary, output)?;
            return Ok(());
        }
        if kind == Artifact::Shared {
            cmd.arg(if t.os == "macos" {
                "-dynamiclib"
            } else {
                "-shared"
            });
        }
        match t.os {
            "unknown" => {
                cmd.args([
                    "-nostdlib",
                    "-Wl,--no-entry",
                    "-Wl,--export-memory",
                    "-Wl,--export=tep_alloc",
                    "-Wl,--export=tep_free",
                ]);
            }
            "macos" => {
                cmd.arg("-Wl,-dead_strip");
                if kind == Artifact::Shared {
                    let name = binary
                        .file_name()
                        .unwrap()
                        .to_str()
                        .context("invalid dylib name")?;
                    cmd.args(["-Xlinker", "-install_name", "-Xlinker"])
                        .arg(format!("@rpath/{name}"));
                }
            }
            "windows" if t.env == "msvc" => {
                cmd.arg("-Wl,/OPT:REF");
            }
            _ => {
                cmd.arg("-Wl,--gc-sections");
            }
        }
        if t.arch == "wasm32" {
            for name in link.exports {
                cmd.arg(format!("-Wl,--export={name}"));
            }
        }
        cmd.arg(&object);
        if let Some(runtime) = link.runtime {
            cmd.arg(runtime);
            if t.os == "linux" {
                cmd.args(["-pthread", "-lm", "-ldl"]);
            }
            if t.os == "windows" {
                cmd.args(["-lws2_32", "-lbcrypt", "-lshell32"]);
            }
        }
        for lib in link.libraries {
            cmd.arg(format!("-l{lib}"));
        }
        run_tool("link", cmd.arg("-o").arg(&binary)).with_context(|| {
            format!(
                "linking {} failed. Check --linker, --sysroot and target CRT/libraries",
                t.triple
            )
        })?;
        fs::copy(binary, output)?;
        Ok(())
    }
}

#[derive(Default)]
pub struct Link<'a> {
    pub runtime: Option<&'a Path>,
    pub libraries: &'a [String],
    pub exports: &'a [String],
    pub board: Option<Image<'a>>,
}
pub struct Image<'a> {
    pub entry: &'a str,
    pub startup: &'a Path,
    pub script: &'a Path,
    pub heap_provider: Option<&'a Path>,
}
