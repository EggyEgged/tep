#!/bin/sh
# Exercise every scaffold in a fresh project. Set TEP to an absolute executable.
set -eu
tep=${TEP:-"$PWD/target/debug/tep"}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"
for template in basic lib cli rest http wasm native async embedded kernel workspace; do
    echo "$template"
    "$tep" new "demo_$template" --template "$template"
    (cd "demo_$template"
    "$tep" build --workspace -j 2 --timings
    case "$template" in
      embedded|kernel) "$tep" test --target x86_64-pc-linux-gnu;;
      wasm) node test.mjs;;
      *) "$tep" test -j2;;
    esac)
done
