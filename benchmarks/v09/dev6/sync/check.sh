#!/usr/bin/env bash
# Run from the repository root. Keep the same exact test under both sanitizers.
set -euo pipefail
d=target/dev6/sync-check
mkdir -p "$d"
export ASAN_OPTIONS=detect_leaks=1:halt_on_error=1 UBSAN_OPTIONS=halt_on_error=1
export TSAN_OPTIONS=halt_on_error=1:second_deadlock_stack=1
python3 benchmarks/v09/dev6/sync/callbacks.py
for san in address,undefined thread; do
    flags=(-pthread -O1 -g -fno-omit-frame-pointer "-fsanitize=$san")
    clang "${flags[@]}" tests/runtime/dev6_sync.c \
        -Wl,--wrap=malloc,--wrap=calloc,--wrap=posix_memalign -ldl -lm -o "$d/stress"
    timeout 105 "$d/stress"
    clang "${flags[@]}" -c runtime/host.c -o "$d/runtime.o"
    clang "${flags[@]}" -DTEP_TEST_PAR_SORT tests/runtime/integer_sort.c \
        "$d/runtime.o" -lm -ldl -o "$d/sort"
    timeout 150 "$d/sort"
    for src in tests/concurrency/{dev6_sync,par_callbacks,guard_lifetime}.tep \
               examples/concurrency/{sync_atomics,thread_pool,par_iter,channels}.tep; do
        target/release/tep build "$src" --release --emit ir > "$d/test.ll"
        opt -passes=verify -disable-output "$d/test.ll"
        if [[ $src == tests/concurrency/dev6_sync.tep ]]; then
            for width in 8 16 32 64; do
                grep -Fq "call void @tep_rt_par_sort$width(" "$d/test.ll"
            done
            grep -Fq 'call void @tep_rt_par_sort(' "$d/test.ll"
            grep -Fq 'atomicrmw add' "$d/test.ll"
            grep -Fq 'atomicrmw umin' "$d/test.ll"
        fi
        sed -E "s/^(define .*) \\{$/\\1 sanitize_${san%%,*} {/" "$d/test.ll" > "$d/instrumented.ll"
        clang "${flags[@]}" "$d/instrumented.ll" "$d/runtime.o" -ldl -lm -o "$d/probe"
        timeout 60 "$d/probe" > "$d/stdout"
        if [[ $src == tests/concurrency/dev6_sync.tep || $src == tests/concurrency/par_callbacks.tep ]]; then grep -Fxq ok "$d/stdout"; fi
        echo "checked $src ($san)"
    done
done
