#!/usr/bin/env bash
# Recompile the hosted helpers and the generated LLVM IR with instrumentation.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -q
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
clang -pthread -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
        -Xclang -disable-O0-optnone -c runtime/host.c -o "$work/runtime.o"
instrument() {
    target/debug/tep build "$1" --emit ir > "$work/test.ll"
    opt -passes=verify -disable-output "$work/test.ll"
    sed -E 's/^(define .*) \{$/\1 sanitize_address {/' "$work/test.ll" > "$work/instrumented.ll"
    shift
    clang -pthread -O1 -fsanitize=address,undefined -fno-omit-frame-pointer \
        "$work/instrumented.ll" "$work/runtime.o" "$@" -lm -o "$work/test"
}
export ASAN_OPTIONS=detect_leaks=1 UBSAN_OPTIONS=halt_on_error=1
for src in examples/*.tep examples/metaprogramming/*.tep examples/ffi/*.tep examples/systems/{allocator,layout,lookup,simd}.tep tests/runtime/storage.tep tests/runtime/{hash_probe,text_boundaries,decimal,drop,guard,watch,failure,process,allocator_queue,stream_codec,heap_tree,json_array_limits,text_codecs,fast_text,borrowed_codecs,format_storage,custom_json,dev5_collections}.tep; do
    if [[ "$src" == examples/metaprogramming/wasm.tep ]]; then continue; fi
    instrument "$src"
    "$work/test" >/dev/null
    echo "checked $src"
done

# Exercise ownership transfer on both paths of the same fallible allocation.
instrument tests/runtime/failure.tep tests/runtime/fail_growth.c -Wl,--wrap=realloc
"$work/test" > "$work/output"
printf 'retained\n37\n' | diff -u - "$work/output"
echo "checked forced allocation failure"

instrument tests/runtime/rehash.tep tests/runtime/fail_rehash.c -Wl,--wrap=realloc
FAIL_AT=2 "$work/test"
echo "checked rehash allocation failure 2"

instrument tests/runtime/host.tep
(cd "$work" && printf 'λ\r\n' | TEP_FIXTURE=test ./test sample > output)
printf 'sample\nname? λ!\n1\n' | diff -u - "$work/output"
echo "checked hosted files, streams, paths, arguments and clocks"

if [[ $(uname -s) == Linux ]]; then
    clang -pthread -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
        tests/runtime/pool_storage.c "$work/runtime.o" -lm -ldl -o "$work/pool-storage"
    "$work/pool-storage"
    echo "checked pool storage, alignment and destruction"
    clang -pthread -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
        -DINJECT_FAILURE tests/runtime/net_headers.c -Wl,--wrap=malloc -lm -ldl -o "$work/net-headers"
    "$work/net-headers"
fi

# Exercise every primitive sort width and both UTF-8 paths. The UTF-8
# harness allocates exact-size inputs, including partial vector tails.
for src in integer_sort utf8_blocks; do
    clang -pthread -O2 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
        "tests/runtime/$src.c" -lm -ldl -o "$work/$src"
    "$work/$src"
done
clang -pthread -O2 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
    -U__SSE2__ tests/runtime/utf8_blocks.c -lm -ldl -o "$work/scalar"
"$work/scalar"
