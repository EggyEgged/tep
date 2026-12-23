# Concurrency

[Handbook](../../README.md) · [Ownership](../reference/ownership.md) · [Standard library](library.md)

The first hosted concurrency model uses native threads, explicit ownership transfer, scoped tasks, blocking channels, locks and atomic operations. A single-threaded freestanding program needs none of the thread runtime.

## Transfer and sharing

The compiler uses two structural properties.

- `Send` means ownership may cross threads. Moving a value to another thread also transfers responsibility for cleanup.
- `Sync` means shared references to the value may cross threads. Concurrent operations offered through shared access must therefore be safe.

| Value | Transfer rule | Sharing rule |
| --- | --- | --- |
| Ordinary scalar | Yes | Yes |
| Record, tuple or enum | All fields or payloads are `Send` | All fields or payloads are `Sync` |
| `&T` | `T: Sync` | `T: Sync` |
| `&mut T` | `T: Send` | `T: Sync`, shared access cannot grant writes |
| `Box[T]` or `Vec[T]` | `T: Send` | `T: Sync` |
| `Rc[T]` or raw pointer | No automatic transfer | No automatic sharing |
| `Arc[T]` | `T: Send + Sync` | `T: Send + Sync` |
| `Mutex[T]` | `T: Send` | `T: Send` |
| Lock guard | Thread-local | No cross-thread sharing in the first draft |

The compiler derives these properties recursively through stored fields and captured environments. Library primitives have audited exceptions. A wrapper around a raw pointer does not automatically regain either property. User-provided overrides await a formal unsafe trait design.

## Owned threads

```tep
import std.thread

fn sum(values: &[i32]) -> i64:
    var result: i64 = 0
    for n in values:
        result += i64.from(*n)
    return result

fn main():
    let data = [2, 3, 5]
    let worker = thread.spawn(move || sum(&data)).expect("start worker")
    print(worker.join())
```

The proposed output is 10. The closure owns the vector. The temporary borrow is created inside the worker. Spawning accepts a zero-argument callable usable once, whose environment and result are transferable and contain no nonstatic external references. The library uses a dedicated zero-argument callable contract for this operation.

Creating a thread returns `Result[Join[T], SpawnError]`. On failure the closure is destroyed by the caller's thread. Joining consumes the handle, waits for the worker and returns its value. Successful join establishes visibility of the worker's completed writes. Dropping an unjoined owned handle detaches it and triggers a lint. A detached worker cannot keep the process alive after termination of the hosted program. A worker panic aborts the process.

**Rejected** · Replace `move ||` with `||` above. The closure would borrow `data` from `main`. Even an immediately following join cannot satisfy an API that permits detaching.

## Scoped threads

```tep
import std.thread

fn parallel_sum(values: &[i32]) -> i64:
    let middle = values.len() / 2
    let left = &values[0..middle]
    let right = &values[middle..values.len()]
    return thread.scope(|scope| sum_pair(scope, left, right))

fn sum_pair(scope: &thread.Scope, left: &[i32], right: &[i32]) -> i64:
    let worker = scope.spawn(move || sum(left)).expect("start worker")
    let other = sum(right)
    return worker.join() + other
```

This example uses `sum` from the previous section. The scope lifetime must be represented in helper signatures. The surface syntax for that relation is **candidate**, pending a design for higher-ranked callbacks. The example states the desired behavior for a future scoped API. Owned threads can ship first.

The scope owns all its workers, including those whose handles were forgotten. It must wait for them on every ordinary exit, including an early failure. Scope handles cannot escape. Each capture must outlive the whole scope. Splitting exclusive slices before spawning permits parallel writes to disjoint regions. Leaking a user handle must never enable a worker to outlive borrowed data.

## Channels and locks

A bounded channel has a capacity chosen at creation. Sending transfers ownership. A full channel blocks the sender until capacity is available or the receiver closes. Capacity zero requires sender and receiver to meet. A failed send returns the original item. A receiver drains buffered values after the last sender closes and then observes `None`. Nonblocking operations distinguish temporary emptiness or fullness from permanent closure.

```tep
import std.sync

fn increment(counter: &sync.Mutex[u64]):
    var guard = counter.lock()
    *guard += 1
```

The guard grants exclusive access through a compiler-recognized dereference. It releases the lock when dropped. A reference to the protected value cannot outlive the guard. Lock acquisition synchronizes with the previous release. Recursive acquisition, starvation and deadlock are outside the progress guarantee. Avoid blocking calls and callbacks while holding a lock. Use a consistent order for multiple locks. Poison recovery is unnecessary under abort-on-panic semantics.

Shared ownership and shared mutation are different capabilities. `Arc[T]` keeps the value alive. A mutex or an atomic supplies permitted concurrent updates. A reference count alone grants no mutable access.

## Memory ordering

A data race is a pair of unordered conflicting accesses to overlapping storage from different threads, at least one a write, unless both are compatible atomic accesses. Such races are forbidden. Safe interfaces must prevent them. A race between logical operations can still produce an unwanted result, such as two workers independently deciding a queue is empty.

The first public atomic API supports sequential consistency only. Operations on a given atomic have a single modification order. Sequentially consistent operations participate in a total order consistent with program order and synchronization. A read observing a corresponding publishing write acquires prior writes. Thread start, join, successful message transfer and lock release/acquisition are additional synchronization edges.

Expose only atomic widths supported by the selected target description. Report whether they are lock-free. Do not silently call a blocking implementation in an interrupt context. Relaxed, acquire, release, fences and mixed-size access rules require a separate validated memory model. Volatile access is for external devices and does not replace atomics.

## Verification obligations

Test a dropped receiver while the channel is full, last-sender closure after queued messages, worker creation failure, discarded join handles and nested locking diagnostics. Compile-fail cases must include moving an `Rc` into a worker, sharing an unsynchronized mutable cell, returning a protected reference after the guard drops and passing overlapping slices to simultaneous writers. Run small scheduler-controlled interleaving tests before enabling a primitive by default.
