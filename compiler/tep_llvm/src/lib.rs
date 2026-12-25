//! Native emission from checked MIR. Clang consumes LLVM IR directly.
mod emit;
use anyhow::{Context, Result, bail};
pub use emit::{
    EmitOptions, emit_entry, llvm_ir, llvm_ir_for, llvm_ir_with_debug, llvm_ir_with_options,
};
use std::{env, fs, path::Path, process::Command};

pub const HOST: &str = env!("TEP_HOST");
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
    let target = tep_compiler::target::lookup(HOST).expect("host descriptor");
    let tools = Toolchain::discover(target, None, None);
    let dir = tempfile::tempdir()?;
    let runtime = dir.path().join("runtime.o");
    if hosted {
        tools.runtime(&runtime)?;
    }
    tools.compile(
        ir,
        output,
        kind,
        profile,
        &Link {
            libraries,
            runtime: hosted.then_some(&runtime),
            ..Link::default()
        },
    )
}

mod toolchain;
pub use toolchain::{Codegen, Image, Link, Lto, Pgo, RUNTIME, Toolchain, find};
