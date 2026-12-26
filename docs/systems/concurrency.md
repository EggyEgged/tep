# Native threads and shared memory

[Handbook](../../README.md) · [Ownership](../reference/ownership.md) · [Async programming](async.md)

The hosted x86-64 Linux implementation uses POSIX threads and C11 atomics. These APIs are experimental. Core-only images need no thread runtime.

## Choose a transfer model

Use an owned thread when a worker can take everything it needs. This program prints `42`.

```tep
import std.thread

fn main():
    let worker = thread.spawn(move || 42).expect("spawn")
    print(worker.join())
```

`spawn` accepts a zero-argument `FnOnce`. The closure and its result must satisfy `Send + 'static`. Moving a reference into a closure preserves the reference's lifetime. On failure, the caller drops the captures. Joining consumes the handle and returns the result. Dropping an owned handle detaches the thread. A detached worker cannot keep the process alive. A panic aborts the process.

Use [scoped workers](../../examples/concurrency/scoped_threads.tep) to borrow data. Pass the scope and the borrowed inputs to a helper. Split a mutable slice with `split_at_mut` before moving the halves into separate workers. A scoped handle joins on drop and discards an unclaimed result. The scope also tracks all workers and joins outstanding work before returning. Join explicitly when other work must start before a worker can finish. A discarded handle can otherwise block the caller too early. The checker rejects captures of callback-local owners and borrowed results. [The nested worker test](../../tests/concurrency/scoped_reborrow.tep) shows a
helper returning a scoped handle and two ways to reborrow through a local
reference slot. The checker distinguishes moving a reborrow of the original
input from passing the slot's address to a worker. The original input and
the slot remain protected until the handle is consumed. Each possible source
must outlive the scope. More complex nested projections remain conservative.

[Thread configuration](../../examples/concurrency/threads.tep) covers `Builder.name`, stack sizes, current thread IDs, parking, sleep, yield and CPU counts. [ThreadPool](../../examples/concurrency/thread_pool.tep) runs a FIFO work queue on fixed workers. Bound admission with a channel if producers can outrun consumers. [LocalKey](../../examples/concurrency/tls.tep) initializes one value per thread. Return owned results from `with` and `with_mut`. Recursive access to the same key panics.

## Transfer and sharing rules

`Send` permits moving ownership between threads. `Sync` permits sharing a reference. The compiler checks every field, variant payload and closure capture, including private fields. Marker overrides are rejected. Special rules apply to recognized library declarations.

| Value | Send requires | Sync requires |
| --- | --- | --- |
| `&T` | `T: Sync` | `T: Sync` |
| `&mut T` | `T: Send` | `T: Sync` |
| `Box[T]`, `Vec[T]` | `T: Send` | `T: Sync` |
| `Rc[T]`, raw pointers, local futures | Never | Never |
| `Arc[T]`, `Weak[T]` | `T: Send + Sync` | `T: Send + Sync` |
| `Mutex[T]`, `AsyncMutex[T]` | `T: Send` | `T: Send` |
| `RwLock[T]`, `OnceLock[T]` | `T: Send` | `T: Send + Sync` |
| Synchronous lock guards | Never | `T: Sync` |
| Async mutex guard | `T: Send` | `T: Sync` |

The current checker conservatively excludes reference payloads at owned thread, channel and shared storage boundaries. Use owned strings or `Arc` handles. See the [compiler tests](../../compiler/tep_compiler/tests/concurrency.rs).

## Synchronization

```tep
import std.sync

fn increment(counter: &sync.Mutex[u64]):
    var guard = counter.lock()
    *guard += 1
```

A guard keeps the lock allocation alive and releases it on drop. An exclusive guard must be mutable to write. Returning a view into a dropped guard is invalid. Calling `into_inner` with outstanding guards panics. Use `drop(guard)` before blocking or awaiting. A reference count alone grants no permission to mutate the payload.

- [Arc, Weak and Mutex](../../examples/concurrency/sync_mutex.tep) show shared ownership, downgrade, upgrade and unique extraction.
- [Coordination](../../examples/concurrency/sync_rwlock_condvar.tep) covers reader/writer exclusion, barriers, permits, initialization and timed waits. Always test a condition variable's predicate under the same mutex in a loop. A notification can arrive before a waiter or another worker can consume the condition.
- [ConcurrentQueue and ConcurrentMap](../../examples/concurrency/sync_collections.tep) synchronize individual operations. Protect multi-operation invariants separately.

## Message passing

[MPMC channels](../../examples/concurrency/channels.tep) have cloneable endpoints. `channel.bounded(0)` requires a rendezvous. A positive capacity applies backpressure. An unbounded queue can grow until memory runs out. Sending moves the value. A failed send returns it through `err.into_inner()`. The last sender's departure allows the receiver to drain the queue, then receive a disconnection error. Nonblocking calls distinguish full or empty from disconnected. Timeouts are in milliseconds.

[One-shot and broadcast](../../examples/concurrency/channel_oneshot_broadcast.tep) support a single reply or independent cursors over a bounded ring. Blocking broadcast receive reports lagged messages. [Select](../../examples/concurrency/channel_select.tep) returns the index of a ready or disconnected receiver. A registration retains channel storage without keeping an endpoint connected. Readiness reserves no message. Use `try_recv` when consumers compete.

## Memory model

Program order and synchronization edges generate a transitive happens-before relation. A data race consists of conflicting unordered accesses to overlapping storage on different threads, at least one a write, unless both are compatible atomic accesses. Data races are forbidden. The implementation has no proof that all safe programs enforce this rule.

Work before thread start is visible to the new thread. Completion precedes successful join. Unlock synchronizes with a subsequent acquisition of the same lock. A successful message transfer publishes prior writes to the receiver. A failed or timed-out operation provides no such transfer guarantee. Deadlock freedom, fairness and starvation freedom are outside these guarantees.

[Atomic operations](../../examples/concurrency/sync_atomics.tep) use `sync.Ordering`. Each atomic object has its own modification order. Start with `SeqCst` unless the algorithm has a specific weaker ordering argument.

| Order | Effect |
| --- | --- |
| Relaxed | Atomicity and per-object modification order only |
| Release | Publishes preceding operations |
| Acquire | A read observing a release or its release sequence acquires those preceding operations |
| AcqRel | Both effects for read-modify-write |
| SeqCst | Appropriate acquire/release effects plus a common order for sequentially consistent operations |

Loads allow Relaxed, Acquire or SeqCst. Stores allow Relaxed, Release or SeqCst. Compare-exchange failure is a load and cannot be stronger than success. Invalid combinations panic. Atomic pointer access confers no allocation lifetime. Volatile access supplies no inter-thread fence.

## Parallel collections

[Parallel iterators](../../examples/concurrency/par_iter.tep) operate on arrays, slices and vectors. Use `par_iter` for references, `par_into_iter` for owned elements, and `par_chunks_mut` for disjoint writes. A pipeline ends in a terminal operation such as `sum`, `collect`, `reduce` or `for_each`. Shared callbacks must allow concurrent calls. Use an associative reduction and a neutral identity. Floating-point sums can differ from serial evaluation.

Optimized native builds can sort primitive integers up to 64 bits
in place under the standard order. Equal keys are indistinguishable.
Custom comparison and element types with observable identity retain
stable merging. The [worker study](../performance/CONCURRENCY.md)
describes chunk sizes, ordering and when adding workers helps.

[Parallel sorting](../../examples/concurrency/par_sort.tep) and [fork-join](../../examples/concurrency/par_fork_join.tep) use the active worker pool. Use `par.ParPool.new(n)` and `install` to control parallelism. Avoid waiting for unrelated blocking work inside a parallel callback.
