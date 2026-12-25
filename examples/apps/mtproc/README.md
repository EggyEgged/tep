# mtproc

Multithreaded file processing utility written in `tep` using `std.thread.ThreadPool`, bounded `std.channel` work/result queues, and `std.sync.AtomicUsize` counters.

## Usage

```sh
tep build --manifest-path examples/apps/mtproc/tep.toml --frozen -o mtproc
./mtproc [--workers N] [--pattern <needle>] <path>...
```

### Flags

- `--workers N` (or `--workers=N`): number of worker threads (default: `std.thread.available_parallelism()`). Must be `>= 1`.
- `--pattern <needle>` (or `--pattern=<needle>`): count non-overlapping UTF-8 byte occurrences of `<needle>` in each file. Must be non-empty.
- `--`: treat remaining arguments as file or directory paths.
- `-h`, `--help`: print usage and exit with status `0`.

## Concurrency Design

1. A dedicated feeder thread walks root paths, follows explicit root symlinks via `fs.metadata`, skips nested symlinks via `fs.symlink_metadata`, and tracks canonicalized visited directories to avoid cycles (up to depth 64).
2. Discovered regular file paths are pushed into a bounded `std.channel.bounded` work queue (capacity `max(4, workers * 4)`).
3. A `std.thread.ThreadPool` runs `workers` worker tasks that pull paths from the work queue, count lines, words, bytes, and optional pattern occurrences, update shared `AtomicUsize` totals via `Arc`, and send per-file records to a bounded result channel.
4. The main thread continuously drains the result channel until all senders drop (avoiding bounded-channel backpressure deadlocks), joins the feeder thread, shuts down the pool, sorts results lexicographically by path, and prints deterministic output.

## Output

```text
books/a.txt: lines=2 words=4 bytes=18 matches=2
books/b.txt: lines=1 words=2 bytes=9 matches=1
total: files=2 lines=3 words=6 bytes=27 matches=3 workers=4
```

Exits `0` when all paths succeed, or `1` with diagnostics on `stderr` for invalid options, `--workers 0`, missing/unreadable paths, or empty `--pattern`.

## Testing

```sh
tep test --manifest-path examples/apps/mtproc/tep.toml --frozen
```
