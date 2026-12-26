#!/usr/bin/env bash
# From the repository root. Build separate runtime and observer objects.
set -euo pipefail
d=target/dev6/sync
s=benchmarks/v09/dev6/sync
mkdir -p "$d"
flags=(-O3 -march=native -ffp-contract=off -ffunction-sections -fdata-sections -pthread)
RUSTFLAGS="-C target-cpu=native" cargo build --manifest-path "$s/Cargo.toml" --offline --locked --release -j2 --target-dir "$d/rust"
clang "${flags[@]}" -c "$s/probe.c" -o "$d/probe.o"
for impl in dev5 dev6 clang gcc rust; do
    cc=clang
    extra=()
    obj=()
    case "$impl" in
        dev5|dev6)
            rt=runtime
            if [[ "$impl" == dev5 ]]; then rt=target/dev6/base/runtime; fi
            clang "${flags[@]}" -fstack-usage -c "$rt/host.c" -o "$d/$impl-host.o"
            obj=("$d/$impl-host.o")
            extra=(-DTEP)
            ;;
        gcc) cc=gcc ;;
    esac
    for w in 1 64; do
        if [[ "$impl" == rust ]]; then
            adapter="$d/rust/release/libsync_control.a"
        else
            adapter="$d/$impl-$w.o"
            "$cc" "${flags[@]}" -Wall -Wextra -Werror -DWIDTH=$w "${extra[@]}" -c "$s/adapter.c" -o "$adapter"
        fi
        "$cc" -Wl,--gc-sections "$d/probe.o" "$adapter" "${obj[@]}" -pthread -lm -ldl -o "$d/$impl-$w"
    done
done
