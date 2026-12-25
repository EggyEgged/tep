#!/usr/bin/env bash
# Targeted x86-64 Linux executable checks with independent failure injection.
set -euo pipefail
cd "$(dirname "$0")/../../.."
old=${BASELINE:-target/dev3/dev2/tep}
new=${CANDIDATE:-target/release/tep}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export TEP_HOME="$work/home" XDG_CACHE_HOME="$work/cache"
unset TEP_CLANG
cat >"$work/driver" <<'DRIVER'
#!/usr/bin/env bash
for flag; do
    if [[ "$flag" == -c ]]; then exec clang "$@"; fi
done
exec clang "$@" "$FAILURE_OBJECT" -Wl,--wrap=realloc
DRIVER
chmod +x "$work/driver"
for shim in growth rehash; do
    clang -O2 -fPIC -c "tests/runtime/fail_$shim.c" -o "$work/$shim.o"
done
for src in examples/checked.tep tests/runtime/{drop,storage}.tep tests/concurrency/handoff.tep; do
    "$old" run "$src" --release >"$work/$(basename "$src").expected"
done

check_mode() {
    local src
    for src in examples/checked.tep tests/runtime/{drop,storage}.tep tests/concurrency/handoff.tep; do
        "$new" build "$src" --release "$@" -o "$work/trial"
        llvm-dwarfdump --verify "$work/trial" >"$work/dwarf" || { cat "$work/dwarf"; return 1; }
        "$work/trial" >"$work/actual"
        diff -u "$work/$(basename "$src").expected" "$work/actual"
    done
    TEP_CLANG="$work/driver" FAILURE_OBJECT="$work/growth.o" \
        "$new" build tests/runtime/failure.tep --release "$@" -o "$work/trial"
    "$work/trial" >"$work/actual"
    printf 'retained\n37\n' | diff -u - "$work/actual"
    TEP_CLANG="$work/driver" FAILURE_OBJECT="$work/rehash.o" \
        "$new" build tests/runtime/rehash.tep --release "$@" -o "$work/trial"
    FAIL_AT=2 "$work/trial"
    echo "Verified $*"
}
check_mode --opt-level 2
check_mode --opt-level 3
check_mode --target-cpu native
check_mode --lto thin
check_mode --lto full
