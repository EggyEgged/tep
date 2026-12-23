# Files, streams and processes in 0.3.0-dev.1

These experimental APIs require native std on x86-64 Linux with glibc.
They block the calling thread. Below, host results are written as their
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
| `open(path)`, `create(path)` | Owning File for reading or for writing with truncation |

Checks and subsequent opens are separate operations. Names can change
between them. The [directory search](../../examples/apps/search) demonstrates
traversal for trusted local trees. Use an isolated test directory.
Ordinary writes can leave partial data on error.

`path.PathBuf.from(text: &str)` copies POSIX path spelling.
`as_str()` borrows it. `join(child: &str)` creates a new buffer and an
absolute child replaces its base. is_absolute and is_relative inspect
a leading slash. parent, file_name, file_stem and extension return optional
borrowed text. A plain relative name has an empty parent. Root has none.
A leading dot alone does not introduce an extension. `components()`
allocates a vector of nonempty borrowed slash-separated components.
These lexical operations preserve dot and parent components and do no
filesystem access. `canonicalize()` resolves an existing path into a
fallible owned PathBuf. See [path.tep](../../library/std/path.tep).

## std.io and buffered files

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

`io.BufReader.new(file)` and `io.BufWriter.new(file)` consume a File and use
8 KiB chunks. `reader.read_byte()` and `reader.read_line()` return fallible
Option[u8] and Option[String]. None indicates EOF. Lines may span chunks and
use memory proportional to line length. Seek discards prefetched bytes after
a successful reposition. `writer.write_all(bytes)` can buffer writes.
Call `writer.flush()?` to observe errors. A partially flushed prefix is
remembered to avoid duplicating bytes when retrying. Seek flushes first.
Drop attempts a final flush and reports failure on stderr. Flush does not
guarantee durable storage.

## std.env and std.process

`env.args()` returns Vec[String] including argv[0]. `env.get(name: &str)`
returns a String or an error for a missing or invalid name. `env.vars()`
returns owned NAME=VALUE strings. Invalid UTF-8 fails the whole enumeration.
`env.current_dir()`, `env.executable()` and `env.temp_dir()` return String.
Executable lookup requires /proc. The temporary directory uses TMPDIR or /tmp.

`process.Command.new(program: &str)` copies a program name. `arg(value: &str)`
appends a literal argument. `current_dir(path: &str)` sets a child directory
and an empty value restores inheritance. Both mutate the command. The command
is reusable. `status()` waits with inherited stdio and returns u64, with
signal termination encoded as 128 plus signal number. `output()` waits with
inherited stdin and captures stdout and stderr separately in temporary files.
It returns Output with status and two Vec[u8] fields. `stdout_text()` and
`stderr_text()` validate UTF-8 and allocate copies. Spawn and wait errors
are distinct from nonzero child exit. The runtime uses posix_spawnp with the
parent environment and direct argv. No shell is inserted. The call can wait
indefinitely and consume disk and memory proportional to child output.
There is no asynchronous handle, timeout, termination or environment override.
