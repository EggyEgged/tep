#!/bin/bash
set -euo pipefail
src=benchmarks/v09/dev6/apps
dest=${1:-target/dev6/apps}
mkdir -p "$dest"
for cc in gcc clang; do
  "$cc" -std=c11 -O3 -Wall -Wextra -Werror -pthread "$src/work.c" $(pkg-config --libs --cflags glib-2.0 yyjson) -o "$dest/$cc"
done
cargo build --frozen --release --manifest-path "$src/Cargo.toml" --target-dir "$dest/rs"
cp "$dest/rs/release/worker-control" "$dest/rust"
target/dev6/base/target/release/tep build --release "$src/work.tep" -o "$dest/dev5"
"${TEP:-target/release/tep}" build --release "$src/work.tep" -o "$dest/tep"
