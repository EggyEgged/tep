# Native debugging

Install the [host toolchain](../../README.md#build-and-run), including LLVM
`opt`, plus GDB with Python support. The tested host is x86-64 Linux with
Clang/LLVM 23 and GDB 18.1. Set `TEP_GDB` to a different GDB executable
when necessary. Debugging runs the program with your account's permissions.
Use a trusted project.

From this checkout run `tep debug examples/add.tep`. At the GDB prompt try

```gdb
break add.tep:2 if a == 20
run
info args
print a + b
backtrace
finish
next
info locals
continue
quit
```

The conditional breakpoint stops inside `add` with `a = 20` and `b = 22`.
After returning to the caller and advancing past the assignment, `result`
is 42. In project mode use `tep debug` or `tep debug -p NAME` at a virtual
workspace root. Pass program arguments after `--`. The temporary executable
is deleted when GDB exits. Compiler errors prevent debugger startup.

| Task | GDB commands |
| --- | --- |
| Stop at a source line or symbol | `break main.tep:12`, `break tep.main`, `info breakpoints` |
| Move through a call | `step`, `next`, `finish` |
| Watch a value | `display count`, `watch count`, `print *ptr` |
| Inspect frames | `bt full`, `frame 1`, `info args`, `info locals` |
| Inspect threads | `info threads`, `thread 2`, `thread apply all bt` |
| Inspect layouts | `ptype value`, `print value.field`, `print /r value` |
| Investigate a panic | `break tep_rt_panic`, `run`, `up`, `list` |

GDB uses C expressions for watches and conditions. It can read native arrays,
records, references and pointers using the emitted field layouts. The driver
loads [pretty printers](../../tools/tep/src/printers.py) for UTF-8 String
and str, Vec, slices, tagged enums including Option and Result, and HashMap.
For safety they read at most 4096 bytes per string, 1024 sequence elements
or 4096 hash slots. Use raw fields or individual indices for larger values.
GDB stops on SIGABRT and the CLI prints the backtrace automatically.
Debugging does not change panic handling outside GDB.

## Editors and persistent builds

`tep debug --build-only PATH` selects the executable even when a package
also defines a library. `tep debug --dap` starts GDB's native Debug Adapter
Protocol over stdio. The editor supplies an absolute executable path as
`program`, plus `cwd` and `args` in its launch request. No network listener
is opened. GDB initialization files, automatic script loading and debuginfod
downloads are disabled for both modes.

Host builds embed DWARF 4 symbols in dev and release profiles. Use
`tep build examples/add.tep --release -o target/add` and
`llvm-dwarfdump --verify target/add` to inspect a persistent build.
Use dev for precise local inspection. Release optimizations may inline
calls, merge source lines or eliminate variables. The raw `--emit ir`
path remains free of debug records for downstream instrumentation.

## Experimental boundaries

- Source locations come from checked MIR. Compiler-generated glue and
  macro expansions can map to a surrounding source location. Locals use
  function scope, so inspect them only while initialized and before moves.
- Async parameters appear as frame locals in poll functions. There is no
  reconstruction of suspended task stacks. Opaque runtime handles and
  closure environments have limited inspection.
- Debugging is host-only. The bundled library and project sources must be
  available locally to show source text. Build paths are included in DWARF.
- Run `cargo test --locked -p tep --test debugger` on a host permitting
  GDB to trace child processes. This exercises conditional stops, inspection,
  stepping, panic traces, both symbol profiles and DAP initialization.
