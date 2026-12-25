//! A fast path for a stock Linux development link. Capture Clang's actual
//! ordered arguments on the build host. Never replay an arbitrary driver,
//! parse shell syntax or substitute a different CRT, library or linker.

use std::path::Path;

#[cfg(not(test))]
pub fn discover(out: &Path, inputs: &mut Vec<String>) -> Option<String> {
    if inputs.is_empty() || std::env::var("TARGET").ok()? != "x86_64-unknown-linux-gnu" {
        return None;
    }
    // The dry run still needs to find both object names on disk.
    for file in ["module.o", "runtime.o"] {
        std::fs::write(out.join(file), []).ok()?;
    }
    let trace = std::process::Command::new("/usr/bin/clang")
        .env_clear()
        .env("PATH", "/usr/bin")
        .current_dir(out)
        .args([
            "-###",
            "-target",
            "x86_64-pc-linux-gnu",
            "-Wl,--gc-sections",
            "module.o",
            "runtime.o",
            "-pthread",
            "-lm",
            "-ldl",
            "-o",
            "program",
        ])
        .output()
        .ok()?;
    if !trace.status.success() {
        return None;
    }
    parse(std::str::from_utf8(&trace.stderr).ok()?, inputs)
}

pub fn parse(trace: &str, inputs: &mut Vec<String>) -> Option<String> {
    // Only a single ordinary GNU ld invocation. Any other driver trace goes
    // through normal tool discovery, including additional probes or plugins.
    let mut commands = trace.lines().filter(|line| line.starts_with(" \""));
    let command = commands.next()?.strip_prefix(" \"/usr/bin/ld\" ")?;
    if commands.next().is_some() || trace.contains("Configuration file:") {
        return None;
    }
    let mut search = Vec::new();
    let args = command
        .split_ascii_whitespace()
        .map(|s| s.strip_prefix('"')?.strip_suffix('"'))
        .collect::<Option<Vec<_>>>()?;
    for &arg in &args {
        match arg {
            "-o"
            | "program"
            | "module.o"
            | "runtime.o"
            | "--gc-sections"
            | "--hash-style=gnu"
            | "--hash-style=both"
            | "--build-id"
            | "--eh-frame-hdr"
            | "-m"
            | "elf_x86_64"
            | "-pie"
            | "-dynamic-linker"
            | "/lib64/ld-linux-x86-64.so.2"
            | "-lm"
            | "-ldl"
            | "-lgcc"
            | "--as-needed"
            | "-lgcc_s"
            | "--no-as-needed"
            | "-lpthread"
            | "-lc" => {}
            _ if arg.ends_with(".o") && inputs.iter().any(|file| file == arg) => {}
            _ if arg.starts_with("-L/") => {
                let path = Path::new(&arg[2..]).canonicalize().ok()?;
                if !path.starts_with("/usr/lib") && !path.starts_with("/usr/lib64") {
                    return None;
                }
                search.push(path.to_str()?.to_owned());
            }
            _ => return None,
        }
    }
    for required in ["program", "-o", "module.o", "runtime.o", "--gc-sections"] {
        if args.iter().filter(|&&arg| arg == required).count() != 1 {
            return None;
        }
    }
    if !args.windows(2).any(|pair| pair == ["-o", "program"]) {
        return None;
    }
    inputs.extend(search);
    inputs.sort();
    inputs.dedup();
    Some(args.join("\n"))
}
