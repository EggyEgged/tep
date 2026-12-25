#!/bin/sh
# Usage: ./install.sh /absolute/path/to/prefix
set -eu
cd "$(dirname "$0")"
case "${1:-}" in /*) export TEP_HOME="$1";; *) echo 'supply an absolute installation prefix' >&2; exit 2;; esac
version=$(./tep version)
./tep toolchain install "${version#tep }" --from ./tep
./tep component add docs --from handbook
./tep component add playground --from playground
./tep component add vscode --from tep.vsix
./tep toolchain verify
printf 'Use %s/bin/tep doctor to probe native tools.\n' "$TEP_HOME"
