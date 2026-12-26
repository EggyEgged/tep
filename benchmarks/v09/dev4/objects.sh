#!/bin/sh
set -eu
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
for dir in target/dev4/base/runtime runtime; do
    echo "$dir"
    clang -O3 -fstack-usage -I"$dir" -c benchmarks/v09/dev4/objects.c -o "$d/host.o"
    clang -pthread "$d/host.o" -lm -ldl -o "$d/objects"
    "$d/objects"
    grep -E ':(tep_rt_async_rt_block_on|tep_async_run_task|tep_rt_async_cancel_token_cancel|tep_rt_fmt_int|tep_rt_parse_f64|tep_pool_enqueue)[[:space:]]' "$d/host.su"
done
