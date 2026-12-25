//! Built-in text templates. Check every destination before creating any files.
use super::*;
use anyhow::ensure;
use std::{collections::BTreeMap, io::Write};

#[derive(Clone, Copy, ValueEnum)]
pub enum Template {
    Basic,
    Lib,
    Cli,
    Rest,
    Http,
    Wasm,
    Native,
    Async,
    Embedded,
    Kernel,
    Workspace,
}

const LIB: &str = include_str!("../templates/lib.tep");
const ABI: &str = include_str!("../templates/native.tep");
fn package(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"1\"\n")
}
pub fn create(path: &Path, lib: bool, new: bool, template: Option<Template>) -> Result<i32> {
    let template = template.unwrap_or(if lib { Template::Lib } else { Template::Basic });
    let root = std::env::current_dir()?.join(path);
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .context("invalid directory name")?;
    ensure!(
        package::valid_name(name),
        "use a lowercase package name such as hello_world"
    );
    let mut files = BTreeMap::<&str, String>::new();
    let mut manifest = package(name);
    let mut src = "src/main.tep";
    let mut how = "Run `tep test`, then `tep run`.";
    let body = match template {
        Template::Basic => include_str!("../templates/basic.tep"),
        Template::Cli => {
            how = "Use `tep test` and `tep run -- Ada`.";
            include_str!("../templates/cli.tep")
        }
        Template::Async => include_str!("../templates/async.tep"),
        Template::Rest => {
            how = "Run `tep test` and `tep run`. Request /status on loopback port 8080. Stop with Ctrl+C.";
            include_str!("../templates/rest.tep")
        }
        Template::Http => {
            how = "Run `tep test`, then `tep run` and visit the printed loopback address. This server handles one request.";
            include_str!("../../../examples/apps/server/src/main.tep")
        }
        Template::Lib => {
            src = "src/lib.tep";
            how = "Run `tep test` and `tep doc`. Import this package by name from a consumer.";
            LIB
        }
        Template::Native => {
            src = "src/lib.tep";
            manifest.push_str("\n[build]\nkind = \"staticlib\"\n");
            how = "Run `tep test` and `tep build --release`. Include the generated C header and link the archive from the release lib directory.";
            ABI
        }
        Template::Wasm => {
            src = "src/lib.tep";
            manifest.push_str("\n[build]\nkind = \"lib\"\ntarget = \"wasm32-unknown-unknown\"\n");
            how = "Run `tep build`, then `node test.mjs`. The browser ABI exports tep_double. Use the adjacent .mjs bindings in a browser.";
            files.insert("test.mjs",format!("import {{readFileSync}} from 'node:fs'\nconst bytes = readFileSync('build/wasm32-unknown-unknown/dev/bin/{name}.wasm')\nconst {{instance}} = await WebAssembly.instantiate(bytes, {{}})\nif (instance.exports.tep_double(21) !== 42) throw Error('wrong answer')\n"));
            ABI
        }
        Template::Embedded | Template::Kernel => {
            let embedded = matches!(template, Template::Embedded);
            let (target, board, device) = if embedded {
                files.insert(
                    "cortex_m.S",
                    include_str!("../../../examples/systems/boards/cortex_m.S").into(),
                );
                files.insert(
                    "cortex_m.ld",
                    include_str!("../../../examples/systems/boards/cortex_m.ld").into(),
                );
                (
                    "thumbv7m-none-eabi",
                    include_str!("../../../examples/systems/boards/cortex_m.toml"),
                    include_str!("../../../examples/systems/boards/pulses.tep"),
                )
            } else {
                files.insert(
                    "boot.S",
                    include_str!("../../../examples/systems/kernel/boot.S").into(),
                );
                files.insert(
                    "kernel.ld",
                    include_str!("../../../examples/systems/kernel/kernel.ld").into(),
                );
                files.insert(
                    "grub.cfg",
                    include_str!("../../../examples/systems/kernel/grub.cfg").into(),
                );
                (
                    "x86_64-unknown-none-elf",
                    include_str!("../../../examples/systems/kernel/qemu.toml"),
                    include_str!("../../../examples/systems/kernel/kernel.tep"),
                )
            };
            manifest.push_str(&format!(
                "\n[build]\ntarget = \"{target}\"\nboard = \"board.toml\"\n"
            ));
            files.insert("board.toml", board.into());
            files.insert("src/device.tep", device.into());
            how = "Build a freestanding image with `tep build` (Clang + LLD). Run the host logic test with `tep test --target HOST`. See board.toml for boot files. Run the image only in the matching QEMU guest.";
            "@cfg(\"target_os=none\")\nimport package.device\n\nfn bitmap_bit(index: u32) -> u32:\n    return 1 << index\n\ntest \"interrupt bitmap\":\n    assert(bitmap_bit(3) == 8)\n"
        }
        Template::Workspace => {
            manifest = "[workspace]\nmembers = [\"app\", \"math\"]\n".into();
            files.insert("math/tep.toml", package("math"));
            files.insert("math/src/lib.tep", LIB.into());
            files.insert(
                "app/tep.toml",
                package("app") + "\n[dependencies]\nmath = { path = \"../math\" }\n",
            );
            src = "app/src/main.tep";
            how = "Run `tep build --workspace -j 2`, `tep test` and `tep run -p app`.";
            "import math\n\nfn main():\n    print(math.square(7))\n\ntest \"uses math\":\n    assert(math.square(4) == 16)\n"
        }
    };
    files.insert(src, body.into());
    files.insert("tep.toml", manifest);
    if !root.join("README.md").try_exists()? {
        files.insert(
            "README.md",
            format!("# {name}\n\n{}\n", how.replace("HOST", HOST)),
        );
    }
    if !root.join(".gitignore").try_exists()? {
        files.insert(".gitignore", "/build/\n".into());
    }
    if new {
        fs::create_dir(&root)?
    }
    for key in files.keys() {
        let path = root.join(key);
        for parent in path.ancestors().take_while(|p| *p != root) {
            ensure!(
                !parent.is_symlink()
                    && (!parent.try_exists()? || (parent != path && parent.is_dir())),
                "refusing to replace {}",
                parent.display()
            );
        }
    }
    for (name, contents) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::File::create_new(path)?.write_all(contents.as_bytes())?;
    }
    Ok(0)
}
