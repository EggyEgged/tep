//! Native emission from checked MIR. Clang consumes LLVM IR directly.
mod emit;
use anyhow::{Context, Result, bail};
pub use emit::{emit_entry, llvm_ir, llvm_ir_for};
use std::{env, fs, path::Path, process::Command};

pub const HOST: &str = "x86_64-pc-linux-gnu";
pub const HOST_OBJECT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/host.o"));

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Artifact {
    Executable,
    Static,
    Shared,
    Object,
    Assembly,
}
pub fn clang() -> Command {
    Command::new(env::var_os("TEP_CLANG").unwrap_or_else(|| "clang".into()))
}
fn execute(cmd: &mut Command) -> Result<()> {
    let result = cmd
        .output()
        .with_context(|| format!("cannot start {cmd:?}"))?;
    if !result.status.success() {
        bail!(
            "native tool failed ({})\n{}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        )
    }
    Ok(())
}
pub fn compile(ir: &str, output: &Path, kind: Artifact, profile: &str) -> Result<()> {
    compile_linked(ir, output, kind, profile, &[], true)
}
pub fn compile_linked(
    ir: &str,
    output: &Path,
    kind: Artifact,
    profile: &str,
    libraries: &[String],
    hosted: bool,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("module.ll");
    fs::write(&source, ir)?;
    let object = dir.path().join("module.o");
    let mut cmd = clang();
    cmd.args([
        "-x",
        "ir",
        "-fPIC",
        "-ffunction-sections",
        "-fdata-sections",
        match profile {
            "release" => "-O3",
            "size" => "-Oz",
            _ => "-O0",
        },
        if kind == Artifact::Assembly {
            "-S"
        } else {
            "-c"
        },
    ]);
    cmd.arg(source).arg("-o").arg(
        if matches!(
            kind,
            Artifact::Executable | Artifact::Static | Artifact::Shared
        ) {
            &object
        } else {
            output
        },
    );
    execute(&mut cmd)?;
    if matches!(
        kind,
        Artifact::Executable | Artifact::Static | Artifact::Shared
    ) {
        let runtime = dir.path().join("runtime.o");
        fs::write(&runtime, HOST_OBJECT)?;
        let mut linker = if kind == Artifact::Static {
            let mut cmd = Command::new("llvm-ar");
            cmd.arg("rcsD").arg(output);
            cmd
        } else {
            let mut cmd = clang();
            if kind == Artifact::Shared {
                cmd.arg("-shared");
            }
            cmd.arg("-Wl,--gc-sections").arg("-o").arg(output);
            cmd
        };
        linker.arg(&object);
        if hosted {
            linker.arg(&runtime);
        }
        if kind != Artifact::Static {
            for lib in libraries {
                linker.arg(format!("-l{lib}"));
            }
            if hosted {
                linker.arg("-pthread");
                linker.arg("-lm");
            }
        }
        execute(&mut linker)?;
    }
    Ok(())
}

/// x86-64 System V data layout, no hosted startup, loader or libraries.
pub const BARE: &str = "x86_64-unknown-none-elf";

pub fn compile_image(
    ir: &str,
    output: &Path,
    kind: Artifact,
    profile: &str,
    entry: &str,
    startup: &Path,
    script: &Path,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("module.ll");
    fs::write(&source, ir)?;
    let object = dir.path().join("module.o");
    let mut cmd = clang();
    cmd.args([
        "-target",
        BARE,
        "-ffreestanding",
        "-fno-pic",
        "-ffunction-sections",
        "-fdata-sections",
        "-mno-red-zone",
        match profile {
            "release" => "-O3",
            "size" => "-Oz",
            _ => "-O0",
        },
        if kind == Artifact::Assembly {
            "-S"
        } else {
            "-c"
        },
    ]);
    execute(
        cmd.arg(source)
            .arg("-o")
            .arg(if kind == Artifact::Executable {
                &object
            } else {
                output
            }),
    )?;
    if kind == Artifact::Executable {
        let boot = dir.path().join("startup.o");
        execute(
            clang()
                .args(["-target", BARE, "-x", "assembler", "-c"])
                .arg(startup)
                .arg("-o")
                .arg(&boot),
        )?;
        execute(
            Command::new("ld.lld")
                .args([
                    "-static",
                    "--fatal-warnings",
                    "--gc-sections",
                    "-e",
                    entry,
                    "-T",
                ])
                .arg(script)
                .arg(&boot)
                .arg(object)
                .arg("-o")
                .arg(output),
        )?;
    }
    Ok(())
}
