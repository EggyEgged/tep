#!/usr/bin/env bash
# Link a core-only tep archive against a Linux entry point without libc or CRT.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked
src=examples/freestanding
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for profile in dev release; do
    target/debug/tep build --manifest-path "$src/tep.toml" --frozen \
        --profile "$profile" --out-dir "$work"
    clang -nostdlib -static -Wl,--gc-sections -o "$work/image" \
        "$src/start.S" "$work/switch_trace.a"
    test -z "$(nm --undefined-only "$work/image")"
    if readelf -l "$work/image" | grep -q INTERP; then
        echo "Unexpected dynamic loader" >&2
        exit 1
    fi
    "$work/image"
    echo "$profile trace passed"
    size "$work/image"
done
