# Files, streams and processes

This page describes the Linux hosted `std` API. The
[platform matrix](../project/platforms.md) records how much of it has
been tested elsewhere. Select the platform at
[build time](../tools/cross-compilation.md). Browser modules require
explicit host imports for I/O. WASI Preview 1 uses the runtime's granted
directories and streams. It lacks child processes, sockets and the async
runtime in this checkpoint.
Synchronous calls can block the calling thread. Below, host results are written as their
success types. Actual signatures return `Result[T, IoError]` including
`Result[(), IoError]` for effect-only calls. Constructors of Command,
PathBuf, BufReader and BufWriter are ordinary tep operations.
`io.Error` aliases IoError. Display uses the OS error message.
Return `Result[(), io.Error]` from main to propagate failures with `?`.
The [file test](../../tests/runtime/host.tep) and [process test](../../tests/runtime/process.tep)
are executable usage examples.

Text inputs borrow UTF-8 for one call. Embedded NUL in paths, program names
or arguments fails. Returned strings and vectors own their storage.
Host allocation and OS errors are fallible. Infallible tep container growth
can panic. Whole-input operations use space proportional to input size.

## std.fs and std.path

| Call | Success and failure behavior |
| --- | --- |
| `read_text(path: &str)`, `read_bytes(path: &str)` | String with UTF-8 validation or Vec[u8] with original bytes |
| `write_text(path, text)`, `append_text(path, text)` | Write a borrowed string with truncation or append, creating a missing file |
| `write_bytes(path, data)`, `append_bytes(path, data)` | Same operations on a borrowed byte slice |
| `write_text_atomic(path, text)` | Write a sibling temporary file then rename it. No writer locking, metadata preservation or fsync |
| `exists(path)`, `is_file(path)`, `is_dir(path)` | bool using lstat. The last two exclude symlinks |
| `file_size(path)`, `canonicalize(path)` | u64 byte size or resolved absolute String. Follow links |
| `create_dir(path)`, `remove_dir(path)` | Create a single directory or remove an empty one |
| `read_dir(path)` | Vec[String] of UTF-8 names in OS order, excluding dot and dot-dot |
| `rename(from, to)`, `remove_file(path)` | Rename or unlink. Existing destinations can be replaced by rename |
| `current_dir()` | Owned absolute working directory |
| `open(path)`, `create(path)`, `OpenOptions` | Owning `File` for reading, truncating, appending, or `create_new` |
| `metadata(path)`, `symlink_metadata(path)`, `is_symlink(path)` | File type, mode, size, and mtime (`Metadata`) |
| `create_dir_all(path)`, `remove_dir_all(path)`, `copy(src, dst)` | Recursive directory helpers and file copy |
| `write_bytes_atomic(path, data)` | Atomic sibling temp write + rename for raw bytes |
| `read_text_limited(path, max)`, `read_bytes_limited(path, max)` | Bounded whole-file reads |
| `set_permissions(path, mode)`, `read_link`, `symlink`, `hard_link`, `set_current_dir`, `temp_file`, `temp_dir` | POSIX metadata, links, cwd, and temporary entries |

`File` also adds `seek_pos`, `sync_all`, `sync_data`, `set_len`, and explicit
`close(self) -> Result[(), IoError]`.

Checks and subsequent opens are separate operations. Names can change
between them. The [directory search](../../examples/apps/search) demonstrates
traversal for trusted local trees. Use an isolated test directory.
Ordinary writes can leave partial data on error.

`path.PathBuf.from(text: &str)` copies the UTF-8 spelling as given.
`as_str()` borrows it. `join(child: &str)` returns a new buffer and `push`
mutates in place. An absolute child replaces the base. `normalize`,
`with_file_name`, `with_extension`, `starts_with`, and `strip_prefix` perform
lexical operations without filesystem access, alongside `is_absolute`,
`is_relative`, `parent`, `file_name`, `file_stem`, `extension`, and
`components()`. `canonicalize()` resolves an existing path into a fallible
owned `PathBuf`. See [path.tep](../../library/std/path.tep).

### Windows paths

Lexical operations use the selected target's rules even in the interpreter.
On Windows, `C:\data` and `\\server\share` are absolute. `C:data` is
relative to the drive's current directory. A rooted child such as
`\logs` inherits the base's drive or share. A child specifying a drive
or UNC share replaces the base. Both slash styles delimit components.
New separators use backslashes. On POSIX only a forward slash delimits
components.

`components()` excludes any drive or share prefix. `normalize()` cannot
walk above a root with `..`. Prefix comparisons are lexical and
case-sensitive. Device and verbatim namespace rules are outside this
subset. Normalizing a string cannot establish filesystem containment.
The [path tests](../../tools/tep/tests/windows_path.rs) use the interpreter
and exercise no Windows system calls. Supported Windows filesystem calls
convert UTF-8 to UTF-16 at the OS boundary.

### Parse a binary file

Run `tep run examples/systems/binary.tep -- picture.bmp` on a bottom-up, uncompressed 24-bit BMP with a 40-byte information header. The [parser](../../examples/systems/binary.tep) uses `fs.read_bytes_limited` with a 16 MiB limit. It checks that four bytes remain before forming each raw pointer and reading an unaligned little-endian integer. The pixel loop validates row stride and image extent before counting nonwhite pixels. Padding bytes never count as pixels. Unsupported or malformed inputs exit with status 1. The [integration test](../../tools/tep/tests/compile_time.rs) generates a two-row fixture and checks malformed inputs in both native profiles.

## std.io and buffered files

`std.io` defines `SeekFrom`, `Read`, `Write`, and `Seek` traits, an in-memory
`Cursor`, `copy_limited`, `read_to_end_limited`, `write_stderr`, `flush_stderr`,
`read_line_limited`, and `read_to_end_stdin_limited` alongside stdio helpers.

`io.read_line()` returns a String without LF or CRLF. A blank line succeeds
and EOF before any bytes returns ENODATA. `io.input(prompt: &str)` writes
and flushes a prompt first. `io.read_to_string()` and `io.read_to_end()`
consume stdin through EOF into String and Vec[u8] respectively.
`io.write(text: &str)` and `io.write_all(data: &[u8])` write stdout without
a newline. `io.flush()` reports pending stdio errors. The inherited SIGPIPE
disposition can terminate a process on a broken pipe.

File methods require a mutable receiver. `read(limit: usize)` returns
Vec[u8] containing up to limit bytes, empty at EOF. Limits are 1 through
16 MiB. `write(bytes: &[u8])` returns a usize byte count.
`write_all(bytes: &[u8])` loops over partial writes. `seek(offset: u64)`
uses absolute byte positions. Unsupported seeks and offsets above i64.MAX fail.
File drop closes the descriptor once and reports a close error on stderr.

`io.BufReader.new(file)` and `BufWriter.new(file)` (plus `with_capacity` and
`into_inner`) consume a `File` and default to 8 KiB chunks. `BufReader` adds
`read`, `read_exact`, `read_line_limited`, `read_to_end_limited`,
`read_to_string_limited`, and `seek_from`. `BufWriter` adds `write`,
`write_str`, and `seek_from`. Call `writer.flush()?` (or `into_inner()?`) to
observe errors. A partially flushed prefix is remembered to avoid duplicating
bytes when retrying. Seek flushes first. Drop attempts a final flush and
reports failure on stderr. Flush does not guarantee durable storage.

## std.env and std.process

`env.args()` returns Vec[String] including argv[0]. `env.get(name: &str)`
returns a String or an error for a missing or invalid name. `env.vars()`
returns owned NAME=VALUE strings. Invalid UTF-8 fails the whole enumeration.
`env.current_dir()`, `env.executable()` and `env.temp_dir()` return String.
On Linux, executable lookup uses `/proc/self/exe`. The temporary directory
uses `TMPDIR` or `/tmp`. Windows uses the corresponding wide-character OS
APIs. WASI lacks executable and temporary path lookup here.

`process.Command.new(program: &str)` supports `arg`, `current_dir`, `env`,
`env_remove`, `env_clear`, `stdin_bytes`, `stdin_null`, `max_output_bytes`, and
`timeout_ms`. `status()` waits with inherited stdio (signal exits encoded as
`128 + signal`). `output()` captures stdout and stderr simultaneously via
nonblocking `pipe2(O_CLOEXEC | O_NONBLOCK)` and `poll(2)` in
[runtime/process.inc](../../runtime/process.inc), enforcing configured output
limits and timeouts without temporary files. `spawn()` returns an owned
`Child` handle supporting `id()`, `try_wait()`, `wait()`, `wait_timeout(ms)`,
and `kill()`. `Output` provides `stdout_text()` and `stderr_text()`. The
runtime uses direct argv with no shell.

## Asynchronous operations

For whole files use `fs.read_bytes_async`, `read_text_async`, `write_bytes_async` or `write_text_async`. For incremental work use `fs.AsyncFile.open`, `create`, `read`, `write_all`, `flush` and `close`. Await close when its error matters.

`process.Command` adds `status_async`, `output_async` and `spawn_async`. A managed `AsyncChild` has `id`, `wait` and `kill`. Dropping an unawaited child can kill and reap it synchronously. See [the runnable example](../../examples/concurrency/async_fs_proc.tep) and [cancellation semantics](async.md).
