# Developing a tep application

Build the driver from the repository root with `cargo build --release --locked`
and run `export PATH="$PWD/target/release:$PATH"` in the same shell.
The examples target hosted x86-64 Linux. Each directory contains its own
manifest, lockfile, main function and inline tests. The parent [virtual
workspace](tep.toml) can drive all fifteen packages.

```sh
cd examples/apps
tep check --frozen
tep test --frozen
tep build --release --frozen
printf '2*(3+4)\nquit\n' | tep run -p calc --frozen
printf '{"answer":42}\n' | tep run -p jsonfmt --frozen -- --compact
```

For an independent package, start with `tep new mytool`, put the entry point
in `src/main.tep` and run `tep test` before adding `--frozen`. For fallible
hosted work import `std.io` and return `Result[(), io.Error]`. Propagate errors
with `?` or match them locally. Use an integer main when several exit codes
are required. The program inherits the caller's current directory.
Check the [hosted interface](../../docs/systems/hosted.md) before handling
large or untrusted inputs. The applications read complete files into memory.

From the repository root `python3 scripts/apps.py --release` runs all
packages with temporary files, redirected input and loopback sockets.
Use `cargo build --locked` then `python3 scripts/apps.py --sanitize` to
instrument the applications and C runtime. The test runner uses Python 3,
Clang and LLVM opt. It leaves the user's task list untouched.

- [Interactive calculator](calc/README.md) — Evaluate decimal expressions with unary signs, parentheses, multiplication, division, addition and subtraction.

- [Task manager](tasks/README.md) — Keep a task list between runs.

- [Word frequency](wordfreq/README.md) — Print lines, words, bytes, unique words and the five most frequent words.

- [File search](search/README.md) — Search a file or directory recursively and print matching lines with their paths and one-based line numbers.

- [JSON formatter](jsonfmt/README.md) — Validate a UTF-8 document from stdin or a single file. Default output uses indentation.

- [CSV statistics](csvstats/README.md) — Summarize rectangular UTF-8 CSV input including quoted fields and embedded newlines.

- [Conway’s Game of Life](life/README.md) — Display a moving glider over 24 generations on a 12 × 12 toroidal grid.

- [Loopback HTTP server](server/README.md) — Serve one HTTP/1.1 request on an ephemeral 127.0.0.1 port.

- [Task API (SQLite REST service)](taskapi/README.md) — Full CRUD REST API backed by `libsqlite3` via `@link("sqlite3")`, structured JSON logs, layered config, and end-to-end HTTP/SQLite/restart checks.

  ```sh
  tep run -p taskapi --frozen -- --db tasks.db --port 8080
  python3 taskapi/integration_test.py
  ```

  When linking sanitized `taskapi` binaries manually or via `scripts/apps.py --sanitize`, include `-lsqlite3`.

- [Multithreaded file processor](mtproc/README.md) — Scan files with a bounded work queue and count matches, lines, words and bytes.

- [Parallel statistics](parstats/README.md) — Compute descriptive statistics for a numeric CSV or TSV column.

- [Mandelbrot renderer](mandelbrot/README.md) — Render independent rows of an ASCII PPM image in parallel.

- [Async HTTP server](httpserver/README.md) — Handle concurrent HTTP/1.1 connections with keep-alive and a configurable connection limit.

- [Local chat](chat/README.md) — Run a server and clients in separate terminals or try the two-client loopback demo with `tep run -p chat --frozen -- demo`.

- [Task scheduler](scheduler/README.md) — Run a bounded set of asynchronous jobs with retries, cancellation and deadlines.
