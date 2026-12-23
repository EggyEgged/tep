#!/usr/bin/env bash
# Recompile the hosted helpers and the generated LLVM IR with instrumentation.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -q
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for src in examples/*.tep tests/runtime/{drop,guard,watch,failure}.tep; do
    target/debug/tep build "$src" --emit ir > "$work/test.ll"
    opt -passes=verify -disable-output "$work/test.ll"
    clang -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
        -Xclang -disable-O0-optnone -c runtime/host.c -o "$work/runtime.o"
    sed -E 's/^(define .*) \{$/\1 sanitize_address {/' "$work/test.ll" > "$work/instrumented.ll"
    clang -O1 -fsanitize=address,undefined -fno-omit-frame-pointer \
        "$work/instrumented.ll" "$work/runtime.o" -o "$work/test"
    ASAN_OPTIONS=detect_leaks=1 UBSAN_OPTIONS=halt_on_error=1 "$work/test" >/dev/null
    echo "checked $src"
done

# Exercise ownership transfer on both paths of the same fallible allocation.
target/debug/tep build tests/runtime/failure.tep --emit ir > "$work/failure.ll"
opt -passes=verify -disable-output "$work/failure.ll"
sed -E 's/^(define .*) \{$/\1 sanitize_address {/' "$work/failure.ll" > "$work/instrumented.ll"
clang -O1 -fsanitize=address,undefined -fno-omit-frame-pointer \
    "$work/instrumented.ll" "$work/runtime.o" tests/runtime/fail_growth.c \
    -Wl,--wrap=realloc -o "$work/fail"
ASAN_OPTIONS=detect_leaks=1 UBSAN_OPTIONS=halt_on_error=1 "$work/fail" > "$work/output"
printf 'retained\n37\n' | diff -u - "$work/output"
echo "checked forced allocation failure"
