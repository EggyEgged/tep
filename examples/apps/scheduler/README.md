# Async task scheduler

Native asynchronous task scheduler built on `std.task` (`Runtime`, `spawn`, `sleep_ms`, `timeout_ms`, `CancellationToken`, and bounded async permit channels) and `std.sync` (`Arc`, `AtomicUsize`).

## Usage

```sh
target/debug/tep test --manifest-path examples/apps/scheduler/tep.toml --frozen
target/debug/tep build --manifest-path examples/apps/scheduler/tep.toml --frozen -o scheduler
./scheduler --demo --workers 2 --max-concurrent 2
./scheduler --max-concurrent 2 --exec /bin/echo --arg 'first task' --exec /bin/date --arg -u
```

## CLI Flags

- `--exec PROGRAM [--arg ARG]...` schedules one child process per occurrence. Arguments are passed directly without a shell. Jobs inherit stdout and stderr, read from /dev/null, and have a 30-second process timeout. A nonzero exit, timeout or spawn error marks that job failed and causes the scheduler to exit with status 1 after joining all jobs.
- `--demo` (default): run the self-contained demo schedule covering delayed, periodic, retried, timed-out, cancelled, and concurrency-capped jobs.
- `--workers N` (default `2`): runtime worker threads (`0` = online CPUs, `1` = `current_thread`, `2..=64` = `multi_thread(N)`).
- `--max-concurrent M` (default `2`): maximum simultaneously active job attempts (`1..=64`).

## Output

Prints one structured line per job:

```text
job=oneshot-fast status=succeeded attempts=1 ticks=1 retried=0
```

The demo ends with a summary such as

```text
summary: total=7 succeeded=5 timed_out=1 retried=1 cancelled=1 max_active=2
```

## Architecture

- `src/scheduler.tep` implements `JobSpec`, `JobOutcome`, `ScheduleSummary`, and `Scheduler`.
- Concurrency limits are enforced asynchronously by acquiring and returning `()` permits from a bounded `AsyncSender[()]/AsyncReceiver[()]` channel so no OS worker thread ever blocks.
- Initial delays, periodic intervals, retry backoff sleeps, permit waits, and demo attempts all race against `CancellationToken.cancelled()` via `task.select`. Demo deadlines use `task.timeout_ms` to drop slow futures deterministically. Command jobs await `Command.status_async()` until the child exits or its process timeout expires, keeping the concurrency permit throughout.
