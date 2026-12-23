# Collections in 0.3.0-dev.1

These experimental APIs require the allocation layer. Import each named type or
trait, for example `import alloc.collections.TreeMap`. The implementation is
[ordinary tep](../../library/alloc/collections.tep). The examples
[collections](../../examples/collections.tep), [ordered](../../examples/ordered.tep)
and [queues](../../examples/queues.tep) run under both backends.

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
membership. Implementations exist for i32, usize and String. The deterministic
hashes can be forced into collisions. Avoid adversarial keys.

| HashMap operation | Effect |
| --- | --- |
| `new()`, `with_capacity(n: usize)` | Empty table, optionally preallocate the bucket directory |
| `len() -> usize`, `capacity() -> usize`, `is_empty() -> bool` | Constant time. Capacity counts buckets |
| `insert(key: K, value: V) -> Option[V]` | Move in a pair, return an old value on replacement and keep the original key |
| `get(key: &K) -> Option[&V]`, `get_mut(key: &K) -> Option[&mut V]` | Borrow a stored value until its last use |
| `contains_key(key: &K) -> bool`, `remove(key: &K) -> Option[V]` | Test membership or transfer out a value and drop its key |
| `reserve(extra: usize)`, `try_reserve(extra: usize) -> Result[(), AllocError]` | Grow the directory for len + extra. Individual chains can still allocate on insert |
| `keys() -> Vec[&K]`, `values() -> Vec[&V]`, `into_entries(self) -> Vec[(K, V)]` | Allocate a snapshot of references or move all pairs into a vector |
| `clear()` | Drop entries and retain allocated buckets |

Separate chaining uses a vector per bucket. The first directory has at least
eight slots. Growth doubles until the load factor is at most one. Rehashing
allocates the directory, counts, destination indices and destination chains
before moving entries. A failed reservation leaves the old table intact.
Lookup, insert and removal average O(1) under uniform hashing and amortized
growth, with O(n) collision chains. Scanning costs O(capacity + n), and order
can change on resize or removal.

`HashSet[T]` uses unit values. `insert(item: T)`, `remove(item: &T)` and
`contains(item: &T)` return bool. It has len, is_empty, clear and
`iter() -> Vec[&T]`. Subset and superset checks borrow both operands.
Union and symmetric_difference consume both sets. Intersection and difference
consume the receiver and borrow the second set. All four return an owned set.
These operations scan at least one table and use expected constant-time
membership operations.

## Ordered tables

`Ord.less(&self, other: &Self) -> bool` must be a strict total ordering.
Two keys represent the same entry when neither is less. i32, usize and
lexicographic UTF-8 String have implementations. AVL nodes live in an arena.
Every node stores one plus the greater child height, empty height is zero,
and the child heights differ by at most one. Rotations repair these invariants
after insertion and removal. Vacant slots form a free list. Capacity follows
the maximum live size until the tree is dropped.

`TreeMap[K, V]` has new, len, is_empty, insert, get and remove with the hash
map signatures. `first_key()` and `last_key()` return `Option[&K]`.
Search and extreme-key operations cost O(log n), updates amortized O(log n)
including arena growth. `iter() -> Vec[(&K, &V)]` returns entries in order.
`range(low: &K, high: &K)` returns the same vector type over [low, high).
The implementation allocates O(log n + k) stack and result storage and takes
O(log n + k) time for k results. `TreeSet[K]` has new, len, insert, remove,
contains, first and last with the corresponding semantics. Its iter and range
produce `Vec[&K]`.

## Deque, heap and vector

`Deque[T]` keeps a run of occupied optional slots in a circular buffer.
`push_front(item: T)` and `push_back(item: T)` grow geometrically.
`pop_front()` and `pop_back()` return `Option[T]`. Both ends cost amortized
O(1). `front()`, `back()` and `get(i: usize)` return `Option[&T]`.
`get_mut(i: usize)` returns `Option[&mut T]`. These, len and is_empty cost
O(1). `reserve(extra: usize)` may relocate all elements. `iter()` allocates
a front-to-back vector of references. `clear()` drops all elements in order.

`BinaryHeap[T: Ord]` is a max heap. Each parent is at least as large as its
children. `from_vec(items: Vec[T])` heapifies in O(n) in the existing storage.
`push(item: T)` and `pop() -> Option[T]` take amortized O(log n).
`peek() -> Option[&T]`, len and is_empty are constant time. Clear drops all
items. `into_sorted_vec(self) -> Vec[T]` allocates an ascending result in
O(n log n) time.

The [vector example](../../examples/vector_ops.tep) exercises
`swap_at(a, b)` with checked indices, reverse, truncate, stable retain,
position returning an optional index, `split_off(at)` allocating a tail,
`extend(items: Vec[T])` and `append(other: &mut Vec[T])` emptying the donor.
Indices and lengths are usize. Split panics beyond len. Truncating to a
larger length does nothing. `sort_by(less)` uses a strict comparison on
two borrowed items and stable in-place insertion sort, O(n²) worst case.
