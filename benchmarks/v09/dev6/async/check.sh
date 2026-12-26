#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
work=target/dev6/async/check
mkdir -p "$work"
flags=(-pthread -O1 -g -fno-omit-frame-pointer -lm -ldl)
export ASAN_OPTIONS=detect_leaks=1:halt_on_error=1 UBSAN_OPTIONS=halt_on_error=1 TSAN_OPTIONS=halt_on_error=1
for sanitizer in address,undefined thread; do
    clang "${flags[@]}" "-fsanitize=$sanitizer" tests/runtime/async_races.c -Wl,--wrap=calloc -o "$work/races"
    timeout 60s "$work/races"
    clang "${flags[@]}" "-fsanitize=$sanitizer" -Iruntime benchmarks/v09/dev6/async/reactor.c -o "$work/reactor"
    timeout 30s "$work/reactor" 1536 3
done
