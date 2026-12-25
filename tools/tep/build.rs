//! Give local builds at the same semver distinct cache identities, without
//! reading the entire (often unstripped) tep executable on every invocation.
use std::{env, fs, path::Path};

#[path = "src/installation.rs"]
mod installation;
#[path = "src/link_plan.rs"]
mod link_plan;

fn input(hash: &mut blake3::Hasher, path: &Path) {
    if path.is_dir() {
        let mut children: Vec<_> = fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        children.sort();
        for child in children {
            input(hash, &child);
        }
    } else if path.is_file() {
        hash.update(path.as_os_str().as_encoded_bytes());
        hash.update(&[0]);
        hash.update(blake3::hash(&fs::read(path).unwrap()).as_bytes());
    }
}

fn main() {
    let out = env::var_os("OUT_DIR").unwrap();
    let mut inputs = native_inputs().unwrap_or_default();
    let plan = link_plan::discover(Path::new(&out), &mut inputs).unwrap_or_default();
    let tools = inputs.join("\n");
    let id = installation::system_snapshot(&tools)
        .map(|h| h.to_hex().to_string())
        .unwrap_or_default();
    println!("cargo:rerun-if-env-changed=TEP_CLANG");
    println!("cargo:rustc-env=TEP_SYSTEM_SNAPSHOT={id}");
    fs::write(Path::new(&out).join("link-plan.txt"), &plan).unwrap();
    fs::write(Path::new(&out).join("native.txt"), tools).unwrap();
    let mut hash = blake3::Hasher::new();
    hash.update(plan.as_bytes());
    for name in [
        "src",
        "build.rs",
        "Cargo.toml",
        "../../Cargo.toml",
        "../../Cargo.lock",
        "../../library",
        "../../runtime",
        "../../compiler/tep_compiler/build.rs",
        "../../compiler/tep_llvm/build.rs",
        "../../compiler/tep_llvm/src",
        "../../compiler/tep_frontend/src",
        "../../compiler/tep_compiler/src",
    ] {
        println!("cargo:rerun-if-changed={name}");
        input(&mut hash, Path::new(name));
    }
    for name in ["TARGET", "PROFILE", "CARGO_ENCODED_RUSTFLAGS"] {
        if let Some(value) = env::var_os(name) {
            hash.update(value.as_encoded_bytes());
        }
        hash.update(&[0]);
    }
    println!("cargo:rustc-env=TEP_BUILD_ID={}", hash.finalize().to_hex());
}

// A native Linux source build can record the trusted system installation
// without embedding any user configuration or private paths. Failure to probe
// is harmless: installations on other machines still use normal discovery.
#[cfg(target_os = "linux")]
fn native_inputs() -> Option<Vec<String>> {
    use std::{collections::BTreeSet, process::Command};
    if env::var("HOST") != env::var("TARGET") || env::var_os("TEP_CLANG").is_some() {
        return None;
    }
    let mut files = BTreeSet::new();
    for tool in [
        "/usr/bin/clang",
        "/usr/bin/ld",
        "/usr/bin/opt",
        "/usr/bin/llvm-ar",
    ] {
        let output = Command::new("/usr/bin/ld.so")
            .args(["--list", tool])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        files.insert(tool.to_owned());
        for line in std::str::from_utf8(&output.stdout).ok()?.lines() {
            let path = line.split(" (").next()?.split("=> ").last()?.trim();
            if path.starts_with("linux-vdso") {
                continue;
            }
            files.insert(path.to_owned());
        }
    }
    let out = env::var_os("OUT_DIR")?;
    let mut result = Command::new("/usr/bin/clang")
        .current_dir(out.clone())
        .args([
            "-x",
            "c",
            "-",
            "-pthread",
            "-lm",
            "-ldl",
            "-o",
            "probe",
            "-Wl,--dependency-file=native.d",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    std::io::Write::write_all(&mut result.stdin.take()?, b"int main(void){return 0;}").ok()?;
    if !result.wait().ok()?.success() {
        return None;
    }
    let deps = fs::read_to_string(Path::new(&out).join("native.d")).ok()?;
    for dep in deps.lines().skip(1).take_while(|s| !s.is_empty()) {
        let dep = dep.trim().trim_end_matches('\\').trim();
        if dep.ends_with(".o") && !Path::new(dep).exists() {
            continue;
        }
        files.insert(dep.to_owned());
    }
    files.insert("/etc/ld.so.cache".to_owned());
    if !files.iter().any(|s| s.ends_with("crti.o")) {
        return None;
    }
    let mut paths = BTreeSet::new();
    for file in files {
        let path = fs::canonicalize(&file).ok()?;
        if !path.starts_with("/usr") && !path.starts_with("/lib") && file != "/etc/ld.so.cache" {
            return None;
        }
        // Directory replacements and newly installed toolchain versions
        // can also change search order without touching existing libraries.
        if path.starts_with("/usr") {
            paths.insert(path.parent()?.to_str()?.to_owned());
        }
        paths.insert(file);
    }
    for path in ["/usr/lib/gcc", "/usr/lib/clang"] {
        if Path::new(path).exists() {
            paths.insert(path.to_owned());
        }
    }
    Some(paths.into_iter().collect())
}

#[cfg(not(target_os = "linux"))]
fn native_inputs() -> Option<Vec<String>> {
    None
}
