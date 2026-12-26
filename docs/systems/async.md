# Async programming

[Handbook](../../README.md) · [Concurrency](concurrency.md) · [Networking](networking.md)

The [dev.6 executor notes](../performance/ASYNC6.md) explain when a
child can use parent storage, how wake registration interacts with
completion, and how often a self-waking root checks the reactor.

An async function returns a future. Calling it captures its arguments. Polling drives the body until completion or suspension. Awaiting consumes the future. The hosted driver runs an async main on a current-thread executor.

```tep
import std.task

async fn twice(n: i32) -> i32:
    await task.yield_now()
    return n * 2

async fn main():
    let (a, b) = await task.join(twice(10), twice(11))
    print(a + b)
```

The program prints `42`. Both computations make progress on one thread. In [the language example](../../examples/async_basic.tep), `await fallible(a)?` awaits the result and propagates its error. The checked interpreter can drive pure async functions. OS scheduling and hosted I/O require native execution.

## Tasks and lifetimes

The compiler stores locals, drop flags and the current child future in a pinned heap frame. Moving a future handle leaves its frame in place. Normal loan and move checks still apply. A directly awaited function can borrow its caller. A task that can run independently must own its inputs. Conversion to `task.Future[T]` requires a transferable frame without external borrows. `task.LocalFuture[T]` permits thread-local state while retaining the lifetime requirement.

Use [Runtime.current_thread or Runtime.multi_thread](../../examples/concurrency/async_runtime.tep) from synchronous code and call `block_on`. The multithreaded executor uses worker threads and a reactor. `task.spawn` schedules on the active runtime. `spawn_local` is for current-thread execution. The runtime handle itself stays on its owner's thread because it can hold local tasks. A multithreaded runtime distributes transferable tasks to its workers. Avoid nested event loops and shutdown from a worker. Await each task's `join()` to obtain its value. Dropping a task handle detaches it. Shutdown requests cancellation of unfinished work.

Scheduling is cooperative. A waker notifies the executor when a timer, descriptor or other event can make progress. A long CPU loop should yield or run in a separate pool. Blocking locks, synchronous I/O and thread joins can stall the entire current-thread runtime.

## Cancellation and coordination

- [Timers and cancellation](../../examples/concurrency/async_cancel_timeout.tep) use monotonic deadlines. `timeout_ms` drops its input on expiry. `select` drops the losing future. `join_all` collects results in input order.
- A task's `cancel()` schedules cleanup. Wait for `is_finished()` if cleanup must have happened. Joining a cancelled task panics. For graceful returns, signal a `CancellationToken` and have workers await `cancelled()` or check `is_cancelled()`. Child tokens observe parent cancellation.
- [Async channels](../../examples/concurrency/async_channels.tep) suspend senders when a bounded queue fills. An unsuccessful send returns the payload. Dropping a pending send discards its still-owned payload. [Cleanup tests](../../tests/concurrency/cancel_cleanup.tep) exercise both queued sends and an async lock held across suspension.
- `AsyncMutex.lock()` returns a future. The future and then its guard retain the allocation. Dropping a guard hands the lock to a waiter. Keep critical sections short. A task waiting on itself can deadlock even with an async mutex.

### Return a cancellation result

Use `task.cancellable` when the caller needs to join a worker and distinguish
cancellation from success. Pass a child token to keep the root in the caller.

```tep
import std.task

async fn main():
    let root = task.CancellationToken.new()
    let worker = task.spawn(task.cancellable(root.child(), task.sleep_ms(60000)))
    root.cancel()
    match await worker.join():
        case Err(task.TaskError.Cancelled):
            print("cancelled")
        case Ok(_):
            print("completed")
```

A token cancelled before the first poll prevents the work from being polled.
Otherwise the combinator selects between the cancellation notification and
the work. If both are ready, either can win. On cancellation the unfinished
future is dropped before the caller receives `Err(TaskError.Cancelled)`.
This releases owned frame values and removes pending waiters. It cannot
undo external side effects or interrupt a running poll. Calling
`worker.cancel()` instead still cancels the outer task and makes its
`join()` panic. See the [cleanup regression](../../tests/concurrency/cancellable.tep).

### Completion and shutdown in 0.5

A completed or cancelled task publishes `is_finished()` only after its
future frame has been dropped. Its result may still be held for a join.
[The cancellation regression](../../tests/concurrency/cancel_publish.tep)
checks this ordering with a shared owner and repeated cancellation.
Shutdown stops the blocking pool from taking queued jobs. It joins workers,
releases the pending jobs and their wakers, and drops outstanding tasks.
Already-running work can delay shutdown. Repeating shutdown on the owner
thread is harmless.

## Hosted I/O

[Nonblocking TCP and UDP](../../examples/concurrency/async_tcp_udp.tep) use epoll. Each pending socket operation retains a close-on-exec descriptor. Closing the source handle leaves already-created operations valid. Concurrent operations still share the underlying stream or datagram queue. Serialize reads and writes when order matters.

[Files and child processes](../../examples/concurrency/async_fs_proc.tep) use blocking workers where required, as does address resolution. The runtime copies borrowed buffers needed by deferred operations. Pending file operations retain the open file description, including its shared offset. Cancellation can stop waiting for submitted work without undoing a write or terminating a process. Check exit status explicitly.

[HTTP](../../examples/concurrency/async_http.tep) demonstrates pooled requests, per-connection limits and token-driven shutdown. Bound both input sizes and concurrency. The server runs a synchronous handler per request, so blocking handlers still occupy an executor thread. Use [the scheduler](../../examples/apps/scheduler/README.md) for a runnable example with deadlines and retries.
