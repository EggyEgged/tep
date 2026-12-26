# Standard library

[Handbook](../../README.md) · [Types](../reference/types.md) · [Errors](../reference/errors.md)

The library is part of the language plan. This chapter sets the minimum intended contracts for common operations. Signatures in tables abbreviate receivers. `T` denotes an element, `E` an error and `n` a collection length. Costs exclude user callbacks, comparison, formatting and destruction unless stated.

## Implemented modules in 0.7.0-dev.1

Use [core.reflect](../reference/reflection.md) for visible type information
and [core.comptime](../reference/constants.md) for bounded constant text
operations. Neither requires a runtime registry. The prelude declares
[operator contracts](../reference/traits.md#operators) and the common
[derivable traits](../reference/derive.md). Allocation enables growable
[collection literals](../reference/comprehensions.md), owned string
formatting and typed rest arguments. Import [std.json](structured.md) for
the Serialize and Deserialize protocols and checked JSON conversion.

See [platform services](platform-runtime.md) for the Linux, Windows, Darwin
and WASI adapters, error handling and unsafe `std.dynamic.Library` contract.
Portable source uses the same import and function names. Target-specific
services can be selected with [cfg declarations](../reference/constants.md).
The browser and board runtimes have separate [linear memory](webassembly.md)
and [heap provider](embedded.md) contracts.

All interfaces are experimental. The tables later in this chapter include
design targets. The following guides describe the running code and examples.

| Runtime | Current modules and operations |
| --- | --- |
| core | Scalar and outcome operations, borrowed [text](text.md), raw pointer and slice primitives. No required heap or OS. A freestanding link may supply panic and primitive helpers |
| core systems | [core.simd, core.arch, core.arch.x86_64 and core.mmio](hardware.md), [core.bytes and core.buffer](allocators.md). Target-specific operations require native code |
| Hosted storage | [std.memory](allocators.md) and explicit allocation functions in core.ptr use the hosted allocation registry |
| alloc | Box, String, Vec and [alloc.collections](collections.md) require buffer allocation and release. Eq, Hash and Ord are available in the prelude |
| std with numeric or allocation helpers | [std.math and std.random](numerics.md), [std.json, std.codec and std.csv](structured.md), decimal parsing. Native math uses libm where needed |
| Native concurrency | [std.thread, std.sync, std.channel, std.par](concurrency.md) for OS threads, locks, atomics, message transfer and parallel algorithms |
| Native async | [std.task](async.md), async files, processes, sockets, TLS and HTTP/1.1 |
| C interop | [core.ffi.CStr and std.ffi.CString](c-interop.md) for borrowed and owned NUL-terminated bytes |
| Native std on Linux | [std.io, std.fs, std.path, std.env and std.process](hosted.md), [std.time](numerics.md), [std.net and std.http](networking.md) |

The driver embeds library sources and resolves selected modules with the
same checker and native backend as application code. Public wrappers own
resources. The C runtime handles platform calls. Higher layers are rejected
when a lower runtime profile is requested. The checked interpreter cannot
execute OS services. See [the implementation notes](../../IMPLEMENTATION.md).

### Iteration and text additions

[Mutable iteration and adapters](../../examples/iter_mut_adapters.tep) demonstrate `iter_mut`, `peekable`, `cloned`, `cycle`, `fuse`, `intersperse`, `map_while`, `scan`, `chunks`, `windows` and lazy collection traversal. Bound a cycling iterator with `take` before collecting it. The mutable iterator yields disjoint element borrows.

[String operations](../../examples/string_ops.tep) include `String.with_capacity(n)`, `clear`, `pop` and `truncate`. Use `reserve` to grow an existing string. Capacity and truncation use byte counts. Pop removes one Unicode scalar and returns an option. Clear keeps the buffer for reuse.

## Three layers

| Layer | Modules | Primary contracts |
| --- | --- | --- |
| `core` | `option`, `result`, `cmp`, `num`, `iter`, `slice`, `str`, `fmt` | Values, checked operations, views, formatting into caller-supplied writers |
| `core` systems | `mem`, `ptr`, `ffi`, `sync.atomic` | Layout queries, replacement, unsafe primitives, supported atomic widths |
| `alloc` | `boxed`, `vec`, `string`, `collections`, `rc` | Owned allocations, contiguous buffers, maps and reference counts |
| `std` | `io`, `fs`, `path`, `env`, `time`, `process` | Host files, streams, arguments, clocks and process interaction |
| `std` concurrency | `thread`, `sync`, `channel` | Threads, locks, shared ownership and blocking communication |
| Later hosted work | `net`, `os` and richer text facilities | Sockets, platform extensions, normalization and segmentation |

Higher layers include lower ones. A package declares its minimum requirements and the final target chooses available providers. No hidden import of `std` is allowed from `core` or `alloc`.

### Prelude

Every module receives primitive names, `Option`, `Result`, their four constructors, `Range`, `RangeError`, `Ordering`, `Copy`, `Clone`, `Drop`, `Eq`, `Ord`, `Hash`, `Display`, `Debug`, `Iterator`, `IntoIterator`, `Fn`, `FnMut`, `FnOnce`, `Send`, `Sync`, `drop`, `assert` and `panic`. The allocation layer adds `Box`, `Vec` and `String`. Hosted mode adds `print` and `eprint`. Import other names explicitly.

## Sequences

| Operation | Result and failure | Cost |
| --- | --- | --- |
| `len()`, `is_empty()` | Element count, emptiness | Constant |
| `get(i)`, `get_mut(i)` | `Option[&T]` or `Option[&mut T]` | Constant |
| `get_range(a..b)` | `Option[&[T]]`, invalid or inverted extent gives `None` | Constant |
| `split_at_mut(i)` | Disjoint exclusive slices, panic if `i > len` | Constant |
| `as_ptr()` | Borrow-derived pointer, no ownership transfer | Constant |
| `Vec.new()` | Empty owner, no initial allocation | Constant |
| `Vec.with_capacity(n)` | Capacity at least `n` or panic | At most one initial storage allocation |
| `push(value)` | Append, may grow, panic on capacity failure | Amortized constant, worst case linear |
| `try_push(value)` | `Result[(), (AllocError, T)]` | Same growth bound |
| `pop()` | Last element or `None` | Constant |
| `remove(i)` | Return element and preserve order, invalid index panics | Linear in following elements |
| `swap_remove(i)` | Fill gap with last element, invalid index panics | Constant |
| `clear()` | Drop all elements, retain capacity | Linear destruction |
| `try_reserve(extra)` | Space for at least `len + extra`, overflow or allocation failure yields `Err` | Linear if moved |

Borrowed array and vector methods reuse slice operations. A vector may grow geometrically but the factor is unspecified. Spare capacity contains no initialized elements accessible to safe code. `Vec.clone` requires cloneable elements and creates an independent vector using element clones. Iteration order is always index order.

```tep
fn positives(input: &[i32]) -> Vec[i32]:
    var output: Vec[i32] = []
    for n in input:
        if *n > 0:
            output.push(*n)
    return output
```

This visits every input once and allocates only for the selected results. Reserving the full input length may reduce growth but wastes memory on a sparse result.

## Text and parsing

`String.from(view)` copies UTF-8 into owned storage. `String.new()` starts empty. `push(ch)` appends a scalar and `push_str(text)` appends a view. `push_display(value)` appends the default display of a value. Native scalar values require no temporary String. A user-defined Display implementation still runs its `display` method. Any append can grow the buffer. `as_str()` borrows without copying. `String.from_utf8(bytes)` consumes a byte vector and returns a result that preserves the bytes on failure. A successful conversion can reuse the allocation.

| View operation | Meaning |
| --- | --- |
| `len()` | Byte count in constant time |
| `bytes()` | Shared byte slice, no validation needed |
| `chars()` | Forward iterator over Unicode scalars |
| `get_range(a..b)` | Validate bounds and scalar boundaries, then borrow |
| `trim()` | Remove leading and trailing ASCII whitespace by shortening the view |
| `lines()` | Split at LF, remove CR only before LF, omit final synthetic empty segment |
| `parse_u32()` | One or more ASCII decimal digits, leading zeroes allowed, no whitespace or signs |

`"".lines()` yields nothing. `"\n".lines()` yields one empty view. `"a\n\n"` yields `"a"` followed by one empty view. `trim` removes space, tab, line feed, form feed, vertical tab and carriage return. `parse_u32` returns `Result[u32, ParseIntError]` with distinguishable empty, invalid digit and overflow causes.

## Collections and ownership

`alloc.collections.HashMap[K, V]` requires compatible `Eq` and `Hash` implementations. Equal keys must hash equally. Lookup borrows a key, `insert` returns an optional old value and `remove` transfers the old value. Iteration order is unspecified. Expected lookup cost is constant for a well-distributed workload. Worst-case lookup may be linear. Do not rely on iteration order for output or reproducible builds.

`TreeMap[K, V]` requires a total `Ord` and visits keys in sorted order with logarithmic lookup and update goals. `Deque[T]` supports amortized constant-time operations at both ends. Collections must not expose mutable keys that could invalidate their ordering or hash invariants.

`Box[T]` has one owner. `Rc[T]` permits local shared ownership. `Arc[T]` supports thread-compatible shared ownership on targets with suitable atomic operations. Cloning either reference-counted handle increments a count. Weak handles do not keep values alive and must be upgraded to `Option` before access. Count overflow must never wrap into early destruction.

## Streams and files

A reader fills a caller-provided mutable byte slice and returns `Result[usize, io.Error]`. A successful zero-byte read with a nonempty buffer signals end of stream for ordinary files. A writer may accept a prefix. `write_all` loops over partial writes, reporting an error on zero progress. `flush` reports deferred write errors. Finishing a buffered writer must explicitly flush when failure matters.

```tep
import std.fs
import std.io

fn main() -> Result[(), io.Error]:
    let text = fs.read_text("notes.txt")?
    var output = io.stdout()
    output.write_all(text.bytes())?
    output.flush()?
    return Ok(())
```

`fs.read_text` opens, reads and validates a whole file. `fs.read_bytes` preserves arbitrary bytes. File APIs accept portable text paths or explicit platform path objects through separate entry points. Native paths and process arguments may be unrepresentable as UTF-8. Preserve native values until conversion is requested. `io.Error` exposes a portable category, optional host code, operation and relevant path where available. It implements `Display`.

`print` and `eprint` borrow one displayable value, write it to the corresponding stream and append a newline. Borrowing is implicit for these two prelude calls. They do not promise atomic output between threads. Failure panics. `f"..."` instead constructs an owned string. A `core.fmt` writer can avoid an intermediate heap buffer.

## Library acceptance rules

Every stable API documents ownership, lifetime relationships, allocation, complexity, errors, panics and platform availability. A collection also documents ordering and invalidation. An unsafe primitive includes a caller contract and an example of a safe wrapper. A blocking API identifies what wakes it. An iterator test must cover empty, one-element and partially consumed inputs. The first release can shrink its supported module list only through a documented scope decision.

## Experimental library additions

[Outcome methods](../../library/core/outcomes.tep) are generic tep code.
Option and Result both implement `map`, `and_then`, `unwrap_or_else` and
`as_ref`. Option also implements `filter`, `as_mut`, `replace` and `take`.
Result adds `map_err`. Only the selected branch invokes its callback.
The zero-argument Option fallback takes a function pointer. Capturing
fallbacks for that method are deferred. Try the
[functional example](../../examples/functional.tep).

[Buffer growth](../../examples/growth.tep) uses `reserve` and `try_reserve`
with an additional element count. A failed `try_push` returns the item
in `Err((AllocError.AllocationFailed, item))`. Capacity overflow and failed
allocation preserve the previous contents. Insert accepts indices from zero
through the current length. Clear destroys elements in increasing order and
retains capacity. The current `contains(&item)` supports primitive equality.
Reference-bearing elements have stricter mutation rules. `swap` and `replace`
require exclusive references. The free function `take` installs an empty
Option, Vec or String. These operations reject reference-bearing replacements.

[Text matching](../../examples/text.tep) uses UTF-8 boundaries and exact
case-sensitive comparison. `split` eagerly allocates a vector of shared views
and includes empty parts. An empty delimiter separates Unicode scalars and
adds empty outer parts. `replace` joins the parts into an owned String. This
implementation allocates the split vector as temporary storage. Matching
can take time proportional to the product of text and pattern byte counts.
See [text queries](../../library/core/text.tep) and
[allocating operations](../../library/core/strings.tep).
