# Startup, binary sizes and WebAssembly execution

From a prepared checkout on Linux x86-64, use a fresh run name.

```sh
python3 benchmarks/v09/harness/run.py --id deployment-first \
    --groups deployment --profiles portable --trials 20 --sizes 1 2 4
```

The [deployment harness](../harness/deployment.py) builds the two tep
versions, [C with Clang and GCC](../harness/deployment.c) and
[Rust](../harness/deployment.rs). Keep the two input trees intact.
`metadata.deployment_commands` records the exact build invocations.
The generated binaries remain under the run directory. Each entry in the
results records the unstripped file's SHA-256 and its original and stripped
file sizes. The timing rows use the original binaries.

## Native execution

Each sample measures a fresh process through exit, including fork, exec,
dynamic loading when needed, entry, runtime work and the launcher's wait.
The driver shuffles the toolchains per round and discards two warmup rounds.
Kernel page cache contents can persist across samples. A cold disk boot is
outside this experiment.

* `startup_empty` returns success without input or output. The initial 0.8
  x86-64 `main` disassembles to a zero return and `ret`. There is no argument
  initialization call in that path.
* `startup_args` captures the ASCII argument list into owned strings,
  sums byte lengths, prints `17` and releases the values. The harness always
  launches `./args one two three` so program-name bytes agree across builds.
  The tep IR enables `tep_rt_set_args` before invoking the user's main.
  This row includes string construction, output and shutdown. Subtracting
  two startup medians cannot isolate a single runtime call.
* `freestanding_trace` links the [existing core-only switch example](../../../examples/freestanding)
  or its equivalent against the same Linux x86-64 assembly entry point.
  The supplied trace has a rising edge at tick five and a falling edge at
  tick eight. The entry point checks the packed return value and exits via
  the system call. Each variant is allowed to fold the fixed trace at
  compile time. The measured unit is launching the image. The build
  rejects an interpreter or any undefined symbol. The Rust and C archives
  contain one freestanding object each.

`needed` lists direct ELF `DT_NEEDED` names from `readelf -d`.
`staticlib_bytes` and `staticlib_sha256` describe each `switch_trace.a`.
Unstripped bytes may include debug sections, unwind tables and symbols.
The stripped sizes still include executable headers and alignment padding.
Do not equate file length with executable code, peak RSS or deployed flash.

## Browser modules under Node

The [Node driver](../harness/deployment.mjs) instantiates the existing
[tep browser example](../../../examples/portable/browser/src/lib.tep)
directly and compares the common `add`, `count` and `escape` exports.
It verifies the observer import, overflow trap, null empty span and fixed
escape points before every timed trial. The C and Rust modules expose
those three functions plus memory. The tep module also exposes
`tep_alloc` and `tep_free`. Module sizes therefore include different
support facilities. JavaScript wrapper file sizes are excluded.

The installed GCC has no WebAssembly target. Clang supplies the Wasm C
control. The Rust path uses an installed wasm32 target or an unpacked
`wasm32-wasip1` sysroot selected via `TEP_WASM_SYSROOT` or the matching
0.8 build directory. Its `no_std` object links directly with `wasm-ld`
without a WASI runtime. A missing Rust target is reported as unavailable.
The best competitor is selected among the supported controls.

* `wasm_count` scans 16, 32 or 64 KiB of host-initialized data at one
  boundary crossing per scan. The driver grows memory for a new host
  span outside the timed interval. The Python oracle independently counts
  occurrences of the low seed byte.
* `wasm_escape` processes 256, 512 or 1024 Julia-set points. Precomputed
  coordinates are passed individually. Every call crosses the JS/Wasm
  boundary, and the JS consumer computes a weighted sum. Python recomputes
  the ordered recurrence and checksum. Disable C floating-point contraction.

The browser target runs inside a new Node process per measured trial.
`setup_ns` covers module reading and instantiation. `cold_ns` records the
first full data call after ABI checks. A warmup batch of 64 and a pilot
of 32 calls precede a calibrated measured batch. `batch_reps` gives each
sample's repetition count. `ns` is elapsed time per completed workload,
including its JavaScript caller. `wall_ns` and `peak_kib` refer to the
whole Node process. No claim is made about other JavaScript engines.

## Initial size evidence and budgets

These are measured **0.8 artifact bytes** from the Linux setup check.
The compiler uses `--reproducible` to remap source paths. Without remapping,
different checkout path lengths alone changed the test module by 63 bytes.

| 0.8 artifact | Original bytes | Stripped bytes |
| --- | ---: | ---: |
| Empty hosted executable | 16248 | 14264 |
| Argument capture executable | 22240 | 18656 |
| Core switch archive | 4966 | — |
| Freestanding image | 10656 | 8704 |
| Browser module | 1396 | 1106 |

A minimal process still needs a fork, an exec and an exit observed via
wait. At an illustrative 0.5 µs per direct syscall, those four operations
alone cost about 2 µs before loading or scheduling. Use the freestanding
launch as a more realistic reference for this host. At an optimistic
64 B/cycle and 4.6 GHz, reading 16 KiB already resident in cache would
take about 0.056 µs. At 256 points the escape workload performs 1313
iterations for seed 913. Seven floating-point operations per update at an
idealized eight operations per cycle would take 0.25 µs before tests,
dependent operations and 256 boundary crossings. These partial estimates
cannot predict the end-to-end result.

## Ranked investigations

1. Inspect the empty program's three initial direct dependencies,
   `libm.so.6`, `libc.so.6` and `ld-linux-x86-64.so.2`. The Clang and GCC
   controls list only libc. Evaluate selective runtime object linking and
   platform-specific linker policy. Test hosted math, dynamic loading,
   threads, foreign libraries and user-specified link flags.
2. Split measurement of language startup from argument materialization.
   Keep the complete application row and add in-process allocation and
   timing probes for repeated valid and invalid argument decoding.
3. Investigate section retention in the switch image. Compare map files
   and kept unwind sections across linkers. Check exported symbols, panic
   handling, debug support and actual emulated boots before any change.
4. Compare batch and scalar Julia exports in all supported languages.
   Preserve exact per-point results and address validation. Keep the
   original scalar rows to quantify crossing costs.
5. Test opt-in trimming of unused browser support only when bindings can
   preserve their API. Exercise nested host buffers, growth, traps and
   JS wrapper compatibility. Preserve default exported symbols.
