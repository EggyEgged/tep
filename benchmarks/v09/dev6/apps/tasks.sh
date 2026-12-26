#!/bin/bash
set -euo pipefail
src=benchmarks/v09/dev6/apps
dest=${1:-target/dev6/taskapi}
mkdir -p "$dest"
for cc in gcc clang; do
  "$cc" -std=c11 -O3 -Wall -Wextra -Werror -pthread "$src/task_server.c" "$src/tasks.c" -lsqlite3 -o "$dest/$cc"
done
clang -O3 -c "$src/tasks.c" -o "$dest/tasks.o"
rustc --edition=2024 -C opt-level=3 -C codegen-units=1 "$src/task_server.rs" -C "link-arg=$dest/tasks.o" -C link-arg=-lsqlite3 -o "$dest/rust"
for lang in dev5 tep; do
    if [[ $lang == tep ]]; then
        driver=${TEP:-target/release/tep}
        app=examples/apps/taskapi
    else
        driver=target/dev6/base/target/release/tep
        app="$dest/dev5-src"
        mkdir -p "$app"
        cp -r target/dev6/base/examples/apps/taskapi/{src,tep.toml,tep.lock} "$app/"
        chmod -R u+w "$app"
    fi
    "$driver" build --manifest-path "$app/tep.toml" --release --frozen -o "$dest/$lang"
done
