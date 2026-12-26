#!/bin/bash
# From the repository root on the local Linux verification host.
# Run locked workspace builds for both profiles before starting.
set -u
export CARGO_NET_OFFLINE=true
test "$(target/release/tep --version)" = "tep 0.9.0-dev.6" || exit 1
test "$(target/debug/tep --version)" = "tep 0.9.0-dev.6" || exit 1
export TEP_WASM_SYSROOT=$(realpath target/v08/rust-std-*/rust-std-wasm32-wasip1)
export RUST_TEST_THREADS=2 CARGO_BUILD_JOBS=5
export GUESTS="$PWD/target/cross" PATH="$PATH:$PWD/target/cross/usr/bin"
dir="${VALIDATION_DIR:-$PWD/target/dev6/validation}"
export PYTHONDONTWRITEBYTECODE=1
mkdir -p "$dir"
run_test() {
 local label="$1"
 shift
 echo "$(date -u +%T) $label" >>"$dir/status"
 TEP_HOME="$dir/testhome/$label" XDG_CACHE_HOME="$dir/testcache/$label" "$@" >"$dir/$label.log" 2>&1
 local result=$?
 echo "$(date -u +%T) $label rc=$result" >>"$dir/status"
 if [ $result != 0 ]; then tail -24 "$dir/$label.log"; fi
 return "$result"
}
exec 8>target/dev6/measure.lock
flock 8
if [ $# -gt 0 ]; then run_test "$@"; exit; fi
if [ -e "$dir/status" ]; then echo "Use a fresh validation directory" >&2; exit 1; fi
run_test fmt cargo fmt --all -- --check
run_test pytests python3 -m unittest discover -s benchmarks/v09/dev3
run_test pyharness python3 -m unittest discover -s benchmarks/v09/harness
run_test pytests2 python3 -m unittest discover -s benchmarks/v09/dev2 -p '*_tests.py'
(
 run_test release cargo test --workspace --release --locked --no-fail-fast -j 6
) &
(
 run_test decimals python3 benchmarks/v09/profiling/decimals.py target/dev6/base .
 run_test text python3 benchmarks/v09/profiling/text.py target/dev6/base/target/release/tep target/release/tep
 run_test edits python3 benchmarks/v09/dev2/competition_oracle.py --baseline target/dev6/base/target/release/tep --candidate target/release/tep --out "$dir/edits.json"
 run_test release_objects python3 benchmarks/v09/dev3/check_targets.py --tep target/release/tep
 run_test utf8 python3 tests/runtime/fast_text.py
 run_test text_differential python3 tests/runtime/text_differential.py --base target/dev6/base/target/release/tep
 run_test spans python3 tests/runtime/buffered_spans.py
 run_test appcheck python3 benchmarks/v09/dev5/apps_oracle.py --base target/dev6/base
 run_test numcheck python3 benchmarks/v09/dev5/format_oracle.py
 run_test heapcheck python3 benchmarks/v09/dev5/check_heap.py
) &
(
 run_test debug cargo test --workspace --locked --no-fail-fast -j 4
 run_test clippy cargo clippy --workspace --all-targets --locked --features profile -- -D warnings
) &
(
 run_test apps_sanitize python3 scripts/apps.py --sanitize
 run_test apps_release python3 scripts/apps.py --release
 run_test apps python3 scripts/apps.py
) &
(
 run_test differential python3 scripts/differential.py
 run_test equivalence python3 benchmarks/v09/profiling/equivalence.py target/dev6/base/target/release/tep target/release/tep
 run_test sanitize bash scripts/sanitize.sh
 run_test playground bash scripts/playground.sh
 run_test playground_node node tools/playground/test.cjs
 run_test browser env NODE_PATH="$PWD/target/v08/browser/node_modules" CHROMIUM=/opt/helium-browser-bin/helium node tools/playground/browser.cjs
) &
(
 run_test concurrency python3 scripts/concurrency.py --tsan
 run_test kernel python3 scripts/kernel.py
 run_test boards python3 scripts/boards.py
 run_test templates bash scripts/templates.sh
 run_test freestanding bash scripts/freestanding.sh
 run_test book python3 scripts/book.py
 run_test ecosystem env TEP_ZIG="$GUESTS/ziglang/zig" python3 scripts/ecosystem.py
 run_test editor bash -c 'cd editors/vscode && npm test'
 true
) &
(
 run_test kernels python3 benchmarks/v09/harness/sanitize.py --fuzz 4
 run_test modes env BASELINE=target/dev6/base/target/release/tep bash benchmarks/v09/dev3/check_modes.sh
 run_test windows env TEP_ZIG="$GUESTS/ziglang/zig" CARGO_BUILD_JOBS=4 python3 scripts/cross-driver.py x86_64-pc-windows-gnu --sysroot "$(realpath target/v08/rust-std-*-x86_64-pc-windows-gnu/rust-std-x86_64-pc-windows-gnu)"
 run_test apple env TEP_ZIG="$GUESTS/ziglang/zig" CARGO_BUILD_JOBS=4 python3 scripts/cross-driver.py aarch64-apple-darwin --sysroot "$(realpath target/v08/rust-std-*-aarch64-apple-darwin/rust-std-aarch64-apple-darwin)"
 run_test ffi python3 scripts/targets.py --hosted x86_64-pc-linux-gnu --cc gcc
 run_test net_headers clang -std=gnu17 -pthread -Wall -Wextra -Werror -O2 -c runtime/host.c -o "$dir/host.o"
 run_test wine bash benchmarks/v09/dev6/wine.sh
) &
(
 export TEP_ZIG="$GUESTS/ziglang/zig"
 run_test targets python3 scripts/targets.py --objects --browser --hosted wasm32-wasip1
 run_test aarch64-unknown-linux-gnu python3 scripts/targets.py --hosted aarch64-unknown-linux-gnu --simd-cpu neon \
  --runner "qemu-aarch64 -L $GUESTS/arm64" --cc "$TEP_ZIG cc -target aarch64-linux-gnu.2.36"
 run_test i686-unknown-linux-gnu python3 scripts/targets.py --hosted i686-unknown-linux-gnu \
  --runner "qemu-i386 -L $GUESTS/i386 -E LD_LIBRARY_PATH=/usr/lib/i386-linux-gnu" \
  --cc "$TEP_ZIG cc -target x86-linux-gnu.2.36"
 run_test riscv64-unknown-linux-gnu python3 scripts/targets.py --hosted riscv64-unknown-linux-gnu --simd-cpu rv64gcv \
  --runner "qemu-riscv64 -cpu rv64,v=true -L $GUESTS/riscv64" \
  --cc "$TEP_ZIG cc -target riscv64-linux-gnu.2.36"
 run_test armv7 python3 scripts/targets.py --hosted armv7-unknown-linux-gnueabihf \
  --runner "qemu-arm -L $GUESTS/armhf" --cc "$TEP_ZIG cc -target arm-linux-gnueabihf.2.36"
) &
wait
if grep -E 'rc=[1-9]' "$dir/status"; then exit 1; fi
