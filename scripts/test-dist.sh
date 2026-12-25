#!/bin/sh
# Smoke-test the Linux ZIP using only a temporary prefix.
set -eu
cd "$(dirname "$0")/.."
version=$(target/release/tep version)
name="tep-${version#tep }-linux-x64"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export TEP_HOME="$dir/local tep" XDG_CACHE_HOME="$dir/cache"
(cd target/dist && sha256sum -c "$name.zip.sha256" && unzip -q "$name.zip" -d "$dir")
cd "$dir"
"./$name/install.sh" "$TEP_HOME"
tep="$TEP_HOME/bin/tep"
test "$("$tep" version)" = "$version"
"$tep" toolchain verify
"$tep" component list
test -f "$TEP_HOME/components/docs/docs/guide/book.md"
test -f "$TEP_HOME/components/vscode/tep.vsix"
test -f "$TEP_HOME/components/playground/tep-playground.wasm"
"$tep" doctor
"$tep" new greeting
(cd greeting && "$tep" test && "$tep" build --release && "$tep" run --frozen)
"$tep" toolchain uninstall
test ! -e "$tep"
test ! -e "$TEP_HOME/components/docs/docs/guide/book.md"
echo 'Linux archive installation and removal passed'
