# Collections

For fixed-capacity bytes, [std.memory.ByteVec](allocators.md) tracks
initialization and accepts ownership of a custom allocation. The hosted
allocator selection applies to these explicit storage APIs. Ordinary
collections below retain their original allocation and release paths.

## General-purpose collections

These experimental APIs require the allocation layer. Import each named
collection, for example `import alloc.collections.TreeMap`. The key traits
`Eq`, `Hash` and `Ord` come from the prelude. The implementation is
[ordinary tep](../../library/alloc/collections.tep). The examples
[collections](../../examples/collections.tep), [ordered](../../examples/ordered.tep),
[queues](../../examples/queues.tep), [map_entry](../../examples/map_entry.tep)
and [vec_algos](../../examples/vec_algos.tep) run under both backends.

Use `var table: HashMap[String, i32] = HashMap.new()` to specify the types at
construction. Constructors return empty owners. All containers own inserted
elements. Unremoved elements are dropped with their container. Returned
references borrow the container. Mutation requires exclusive access, including
operations that can relocate elements. All growth may allocate. Except for
explicitly fallible calls, allocation failure or checked size overflow panics.
Costs below exclude user code and the cost of hashing, comparing and dropping.

## Hash tables

Keys implement `Eq.equals(&self, other: &Self) -> bool` and
`Hash.hash(&self) -> usize`. Equal keys must always produce equal hashes.
Equality must be an equivalence relation. Both operations must be stable during
membership. All integer types and String have implementations, as do Vec
and Option with eligible elements. Boolean and character types lack Hash.
A record or enum can request [`@derive(Eq, Hash)`](../reference/derive.md).
The deterministic hashes can be forced into collisions. Avoid adversarial keys.

| HashMap operation | Effect |
| --- | --- |
| `new()`, `with_capacity(n: usize)` | Empty table, optionally preallocate the bucket directory |
| `len() -> usize`, `capacity() -> usize`, `is_empty() -> bool` | Constant time. Capacity counts buckets |
| `insert(key: K, value: V) -> Option[V]` | Move in a pair, return an old value on replacement and keep the original key |
| `get(key: &K) -> Option[&V]`, `get_mut(key: &K) -> Option[&mut V]` | Borrow a stored value until its last use |
| `contains_key(key: &K) -> bool`, `remove(key: &K) -> Option[V]` | Test membership or transfer out a value and drop its key |
| `reserve(extra: usize)`, `try_reserve(extra: usize) -> Result[(), AllocError]` | Grow the flat slot table for `len + extra` |
| `entry(key: K) -> Entry['a, K, V]`, `get_or_insert(key: K, default: V) -> &mut V` | In-place lookup/update/insert (`is_occupied`, `key`, `and_modify`, `or_insert`, `or_insert_with`, `remove`) |
| `iter()`, `iter_mut()`, `values_mut()`, `for_each(f)`, `for_each_mut(f)`, `retain(keep)` | Lazy `HashMapIter` for shared iteration, mutable traversal, and in-place filtering |
| `keys() -> Vec[&K]`, `values() -> Vec[&V]`, `into_entries(self) -> Vec[(K, V)]` | Allocate a snapshot of references or move all pairs into a vector |
| `clear()` | Drop entries and retain allocated slots |

`HashMap` uses a flat open-addressing table (`Vec[Slot[K, V]]`) with SplitMix64
`mix_hash`, initial capacity 8, max load factor 0.75, and backward-shift
deletion (no tombstones). Rehashing allocates a single replacement table before
moving entries, so a failed `try_reserve` leaves the old table intact. Across
4,096 keys, flat storage reduced allocation calls from 8,213 to 11. Lookup,
insert, and removal average O(1) under uniform hashing and amortized growth.
Scanning costs O(capacity + n), and order can change on resize or removal.

For `HashMap[String, V]`, `get_str(key: &str)` and `get_str_mut(key: &str)`
borrow the input directly and return the same optional references as
`get` and `get_mut`. Use `get_or_insert_ascii_lowercase(key: &str, default: V)`
to look up the ASCII-lowercase form and return `&mut V`. It allocates an
owned key only on a miss. Non-ASCII bytes are unchanged. An existing
mixed-case entry stays distinct from the lowercase entry.

```tep
import alloc.collections.HashMap

fn main():
    var counts: HashMap[String, usize] = HashMap.new()
    *counts.get_or_insert_ascii_lowercase("Tep", 0) += 1
    assert(*counts.get_str("tep").expect("stored") == 1)
```

`HashSet[T]` uses unit values. `insert(item: T)`, `remove(item: &T)` and
`contains(item: &T)` return bool. It has len, is_empty, clear and
`iter() -> Vec[&T]`. Subset and superset checks borrow both operands.
Union and symmetric_difference consume both sets. Intersection and difference
consume the receiver and borrow the second set. All four return an owned set.
These operations scan at least one table and use expected constant-time
membership operations.

## Ordered tables

`Ord.less(&self, other: &Self) -> bool` must be a strict total ordering.
Two keys represent the same entry when neither is less. Integers, booleans,
characters and lexicographic UTF-8 String have implementations. Vec compares
lexicographically and Option places None before Some. AVL nodes live in an arena.
Every node stores one plus the greater child height, empty height is zero,
and the child heights differ by at most one. Rotations repair these invariants
after insertion and removal. Vacant slots form a free list. Capacity follows
the maximum live size until the tree is dropped.

`TreeMap[K, V]` has `new`, `len`, `is_empty`, `insert`, `get`, `get_mut`,
`contains_key`, `get_or_insert`, `remove`, `clear`, `keys`, `values`,
`into_entries`, `for_each`, and `for_each_mut`. `first_key()` and `last_key()`
return `Option[&K]`.
Search and extreme-key operations cost O(log n), updates amortized O(log n)
including arena growth. `iter() -> Vec[(&K, &V)]` returns entries in order.
`range(low: &K, high: &K)` returns the same vector type over [low, high).
The implementation allocates O(log n + k) stack and result storage and takes
O(log n + k) time for k results. `TreeSet[K]` has new, len, insert, remove,
contains, first and last with the corresponding semantics. Its iter and range
produce `Vec[&K]`.

## Deque, heap and vector

`Deque[T]` keeps a run of occupied optional slots in a circular buffer.
`with_capacity(n)`, `try_reserve(extra)`, `push_front(item)`, `push_back(item)`
grow geometrically. `pop_front()` and `pop_back()` return `Option[T]`.
`front()`, `back()`, `get(i)`, `front_mut()`, `back_mut()`, `get_mut(i)` return
optional borrows. `for_each_mut`, `retain`, and `into_iter() -> DequeIntoIter[T]`
complement `iter() -> Vec[&T]` and `clear()`.

`BinaryHeap[T: Ord]` is a max heap. Each parent is at least as large as its
children. `from_vec(items: Vec[T])` heapifies in O(n) in the existing storage.
`extend(items: Vec[T])` consumes an owned batch. An empty heap adopts its
buffer. For an existing heap of size n, a batch of m ≤ n / 8 elements
uses individual pushes after reserving space, costing amortized O(m log n).
Larger batches heapify the combined buffer in O(n + m).
`push(item: T)` and `pop() -> Option[T]` take amortized O(log n).
`peek() -> Option[&T]`, len and is_empty are constant time. Clear drops all
items. `into_sorted_vec(self) -> Vec[T]` returns an ascending result in
O(n log n) time and reuses the allocation when capacity equals length.

The [vector examples](../../examples/vector_ops.tep) and
[algorithm example](../../examples/vec_algos.tep) exercise `swap_at(a, b)`,
`reverse`, `truncate`, stable `retain`, `position`, `split_off(at)`,
`drain(start, end)`, `extend(items)`, `extend_from_slice(items)`,
`append(&mut other)`, `binary_search`, `binary_search_by`, `partition_point`,
`dedup`, and `dedup_by`. The generic `sort()` / `sort_by(less)` use iterative bottom-up
stable merge sort with in-place SymMerge; `sort_unstable()` /
`sort_unstable_by(less)` use introsort (insertion sort ≤ 16 with iterative
heapsort fallback). Both avoid quadratic worst cases on reverse input.
Optimized hosted native code selects a specialized path for `sort()`,
`sort_unstable()` and `dedup()` on integers up to 64 bits. Sorting first
recognizes monotone and rotated runs. It can use counting or in-place
radix sorting on dense inputs, and guarded partitioning elsewhere. Integer
sorting requires no heap scratch. See [algorithm bounds and stack
costs](../performance/DEV5_COLLECTIONS.md). Custom comparators use the
generic algorithms.
`Vec.into_iter()` produces the nominal `VecIntoIter[T]` type.
Empty `Vec` growth in `runtime/alloc.inc` currently starts at capacity 1
(`0 -> 1 -> 2 -> 4 -> ...`).
