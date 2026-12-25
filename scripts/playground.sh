#!/bin/sh
# Requires Rust std for wasm32-wasip1. Optionally use an unpacked sysroot.
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C link-arg=--max-memory=134217728 -C link-arg=-zstack-size=8388608 ${TEP_WASM_SYSROOT:+--sysroot=$TEP_WASM_SYSROOT}"
cargo build --locked --release -p tep-playground --target wasm32-wasip1
mkdir -p target/playground
cp target/wasm32-wasip1/release/tep-playground.wasm target/playground/
cp tools/playground/*.html tools/playground/*.js target/playground/
