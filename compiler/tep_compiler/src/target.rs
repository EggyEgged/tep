//! Target facts shared by resolution, layout, code generation and the driver.
//! No host probing here. The LLVM layouts describe the ABI, not the CPU
//! executing the compiler. See tests/targets.rs for independent layout checks.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub triple: &'static str,
    pub llvm_triple: &'static str,
    pub data_layout: &'static str,
    pub arch: &'static str,
    pub os: &'static str,
    pub env: &'static str,
    pub abi: &'static str,
    pub format: &'static str,
    pub endian: &'static str,
    pub pointer_width: u8,
    /// Guaranteed baseline features, never inferred from the host.
    pub features: &'static [&'static str],
    /// Widest supported atomic integer in bits. Zero disables shared memory.
    pub max_atomic: u8,
}

impl Target {
    pub fn max_object_size(self) -> u64 {
        (1u64 << (self.pointer_width - 1)) - 1
    }

    /// LLVM's *ABI* alignment, distinct from preferred and atomic alignment.
    pub fn scalar_align(self, bytes: u64) -> u64 {
        match (self.arch, bytes) {
            ("x86", 8) => 4,
            ("arm", 16) => 8,
            _ => bytes.max(1),
        }
    }

    /// ABI attributes for C integer arguments and results, including callbacks.
    /// The RISC-V psABI sign extends even unsigned 32-bit integers to XLEN.
    pub fn c_extension(self, bits: u8, signed: bool) -> &'static str {
        if bits == 32 && self.arch == "riscv64" {
            return "signext ";
        }
        if bits >= 32 || self.os == "windows" || (self.arch == "aarch64" && self.os != "macos") {
            ""
        } else if signed {
            "signext "
        } else {
            "zeroext "
        }
    }

    pub fn supports_cpu(self, cpu: &str) -> bool {
        match cpu {
            "baseline" => true,
            "x86-64" | "x86-64-v2" | "x86-64-v3" | "x86-64-v4" => self.arch == "x86_64",
            "simd128" => self.arch == "wasm32",
            "neon" => self.arch == "aarch64",
            "rv64gcv" => self.arch == "riscv64" && self.os == "linux",
            _ => false,
        }
    }

    pub(crate) fn cpu_feature(self, cpu: &str, feature: &str) -> bool {
        if !self.supports_cpu(cpu) {
            return false;
        }
        match cpu {
            "simd128" => feature == "simd128",
            "rv64gcv" => feature == "v",
            "x86-64-v2" | "x86-64-v3" | "x86-64-v4" => {
                matches!(
                    feature,
                    "sse3" | "ssse3" | "sse4.1" | "sse4.2" | "popcnt" | "cx16"
                ) || (cpu != "x86-64-v2"
                    && matches!(
                        feature,
                        "avx" | "avx2" | "bmi" | "bmi2" | "fma" | "f16c" | "lzcnt" | "movbe"
                    ))
                    || (cpu == "x86-64-v4"
                        && matches!(
                            feature,
                            "avx512f" | "avx512bw" | "avx512cd" | "avx512dq" | "avx512vl"
                        ))
            }
            _ => false,
        }
    }

    pub fn flag(self, key: &str) -> bool {
        let Some((name, value)) = key.split_once('=') else {
            return false;
        };
        match name {
            "target_arch" => value == self.arch,
            "target_os" => value == self.os,
            "target_env" => value == self.env,
            "target_abi" => value == self.abi,
            "target_triple" => value == self.triple,
            "target_endian" => value == self.endian,
            "target_pointer_width" => {
                matches!((self.pointer_width, value), (32, "32") | (64, "64"))
            }
            "target_feature" => self.features.contains(&value),
            "target_family" => match self.os {
                "linux" | "macos" => value == "unix",
                "windows" => value == "windows",
                _ if self.arch == "wasm32" => value == "wasm",
                _ => false,
            },
            "target_has_atomic" => match value {
                "ptr" => self.max_atomic >= self.pointer_width,
                "8" | "16" | "32" | "64" => value.parse::<u8>().is_ok_and(|n| n <= self.max_atomic),
                _ => false,
            },
            _ => false,
        }
    }
}

pub fn lookup(triple: &str) -> Option<Target> {
    let triple = match triple {
        "x86_64-unknown-linux-gnu" => "x86_64-pc-linux-gnu",
        "wasm32-unknown-wasip1" => "wasm32-wasip1",
        "aarch64-unknown-none-elf" => "aarch64-unknown-none",
        "thumbv7m-unknown-none-eabi" => "thumbv7m-none-eabi",
        "riscv64-unknown-none-elf" => "riscv64imac-unknown-none-elf",
        other => other,
    };
    TARGETS.iter().find(|t| t.triple == triple).copied()
}

// Capture Clang's LLVM 23 layouts with:
// clang --target=TRIPLE -S -emit-llvm -x c /dev/null -o -
const X64: Target = Target {
    triple: "x86_64-pc-linux-gnu",
    llvm_triple: "x86_64-pc-linux-gnu",
    data_layout: "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128",
    arch: "x86_64",
    os: "linux",
    env: "gnu",
    abi: "sysv64",
    format: "ELF",
    endian: "little",
    pointer_width: 64,
    features: &["sse", "sse2"],
    max_atomic: 64,
};
const A64: Target = Target {
    triple: "aarch64-unknown-linux-gnu",
    llvm_triple: "aarch64-unknown-linux-gnu",
    data_layout: "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32",
    arch: "aarch64",
    abi: "aapcs64",
    features: &["neon", "fp-armv8"],
    ..X64
};
const ARM: Target = Target {
    triple: "armv7-unknown-linux-gnueabihf",
    llvm_triple: "armv7-unknown-linux-gnueabihf",
    data_layout: "e-m:e-p:32:32-Fi8-i64:64-v128:64:128-a:0:32-n32-S64",
    arch: "arm",
    abi: "aapcs-vfp",
    features: &["armv7-a", "vfp3", "neon"],
    pointer_width: 32,
    ..X64
};
const RV64: Target = Target {
    triple: "riscv64-unknown-linux-gnu",
    llvm_triple: "riscv64-unknown-linux-gnu",
    data_layout: "e-m:e-p:64:64-i64:64-i128:128-n32:64-S128",
    arch: "riscv64",
    abi: "lp64d",
    features: &["i", "m", "a", "f", "d", "c"],
    ..X64
};
const WIN64: Target = Target {
    triple: "x86_64-pc-windows-gnu",
    llvm_triple: "x86_64-pc-windows-gnu",
    data_layout: "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128",
    os: "windows",
    abi: "win64",
    format: "PE/COFF",
    ..X64
};
const WIN_ARM64: Target = Target {
    triple: "aarch64-pc-windows-gnu",
    llvm_triple: "aarch64-pc-windows-gnu",
    data_layout: "e-m:w-p270:32:32-p271:32:32-p272:64:64-p:64:64-i32:32-i64:64-i128:128-n32:64-S128-Fn32",
    arch: A64.arch,
    features: A64.features,
    abi: "winarm64",
    ..WIN64
};
const WASM: Target = Target {
    triple: "wasm32-unknown-unknown",
    llvm_triple: "wasm32-unknown-unknown",
    data_layout: "e-m:e-p:32:32-p10:8:8-p20:8:8-i64:64-i128:128-n32:64-S128-ni:1:10:20",
    arch: "wasm32",
    os: "unknown",
    env: "unknown",
    abi: "wasm",
    format: "WebAssembly",
    endian: "little",
    pointer_width: 32,
    features: &["bulk-memory", "mutable-globals", "sign-ext"],
    max_atomic: 0,
};

pub const TARGETS: &[Target] = &[
    X64,
    A64,
    Target {
        triple: "i686-unknown-linux-gnu",
        llvm_triple: "i686-unknown-linux-gnu",
        data_layout: "e-m:e-p:32:32-p270:32:32-p271:32:32-p272:64:64-i128:128-f64:32:64-f80:32-n8:16:32-S128",
        arch: "x86",
        abi: "sysv32",
        pointer_width: 32,
        ..X64
    },
    RV64,
    ARM,
    WIN64,
    WIN_ARM64,
    Target {
        triple: "x86_64-pc-windows-msvc",
        llvm_triple: "x86_64-pc-windows-msvc",
        env: "msvc",
        ..WIN64
    },
    Target {
        triple: "aarch64-pc-windows-msvc",
        llvm_triple: "aarch64-pc-windows-msvc",
        env: "msvc",
        ..WIN_ARM64
    },
    Target {
        triple: "x86_64-apple-darwin",
        llvm_triple: "x86_64-apple-darwin",
        data_layout: "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128",
        os: "macos",
        env: "darwin",
        format: "Mach-O",
        ..X64
    },
    Target {
        triple: "aarch64-apple-darwin",
        llvm_triple: "aarch64-apple-darwin",
        data_layout: "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32",
        os: "macos",
        env: "darwin",
        abi: "darwinpcs",
        format: "Mach-O",
        ..A64
    },
    WASM,
    Target {
        triple: "wasm32-wasip1",
        llvm_triple: "wasm32-unknown-wasip1",
        os: "wasi",
        env: "p1",
        ..WASM
    },
    Target {
        triple: "x86_64-unknown-none-elf",
        llvm_triple: "x86_64-unknown-none-elf",
        os: "none",
        env: "elf",
        ..X64
    },
    Target {
        triple: "thumbv7m-none-eabi",
        llvm_triple: "thumbv7m-unknown-none-eabi",
        os: "none",
        env: "eabi",
        abi: "aapcs",
        max_atomic: 32,
        features: &["armv7-m", "thumb-mode", "hwdiv"],
        ..ARM
    },
    Target {
        triple: "aarch64-unknown-none",
        llvm_triple: "aarch64-unknown-none",
        os: "none",
        env: "elf",
        ..A64
    },
    Target {
        triple: "riscv64imac-unknown-none-elf",
        llvm_triple: "riscv64-unknown-none-elf",
        os: "none",
        env: "elf",
        abi: "lp64",
        features: &["i", "m", "a", "c"],
        ..RV64
    },
];
