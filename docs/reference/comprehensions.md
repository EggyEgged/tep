# Building collections in 0.7

[Handbook](../../README.md) · [Patterns](data.md) · [Collection APIs](../systems/collections.md)

## Lists and loops

```tep
let squares = [x * x for x in 1..=10]
let evens = [x for x in 0..100 if x % 2 == 0]
let triangle = [(i, j) for i in 1..4 for j in 0..i]
let joined = [0, ..squares, ..evens]
```

A list comprehension builds a single owned `Vec`. Each `for` opens a
nested loop with the same ownership and pattern rules as a statement.
Evaluate its source on entering that loop. An inner source is evaluated
again for each enclosing item that reaches it. Each `if` is a boolean
test at its written position. The element expression runs exactly once
per successful combination. In `triangle` the first three pairs are
`(1, 0)`, `(2, 0)` and `(2, 1)`.

Iterate `values` to consume a vector or `&values` to borrow its items.
The same choice applies after the spread prefix `..`. A spread appends
the items yielded by its source at that point in the literal. A vector
of references still borrows its source. The compiler checks moves into the
result and rejects borrows of locals that would expire before the result.
A failed `?` exits the enclosing function or closure, dropping the partial
result, current bindings and remaining iterator state.

Ranges used for iteration accept `start..end` and `start..=end`. The
second form includes the end when reached. Use `(start..=end).step_by(n)`
for a positive stride of the same integer type. Evaluate start, end and
stride once in that order. A nonpositive stride fails an assertion,
even on an empty range. Descending ranges are empty. Advancing beyond the
maximum integer ends iteration. These forms require no range allocation.

## Maps and sets

```tep
import alloc.collections.HashMap
import alloc.collections.HashSet

fn main():
    let ages = {"Alice": 25, "Bob": 30}
    let codes = {10, 20, 20}
    let odd = {i for i in 1..10 if i % 2 == 1}
    let table = {i: i * i for i in 1..=5}
    let extended = {0: 0, ..table.into_entries()}
    assert(ages.len() == 2)
    assert(codes.len() == 2)
    assert(odd.len() == 5)
    assert(extended.len() == 6)
```

Use the imports shown above with their standard names. A colon separates
the key from its value. A set lists only elements. Empty braces mean an
empty map and need a type constraint. For an empty set use
`let empty: HashSet[i32] = HashSet.new()`. A spread in a map iterates
pairs. In a set it iterates elements. Braces containing only spreads
build a map. A comprehension has a single element or key-value expression
and cannot use spread in that position.

Keys and set elements require `Eq + Hash`. As a convenience a direct
string literal in either position constructs an owned `String`, allocating
for its contents. Other expressions retain their ordinary types. Existing
strings move into the table. Evaluate each key before its value, from left
to right across entries. Ordinary `insert` rules determine duplicates.
The last value for a key wins. Replaced values are dropped immediately.
Hash table iteration order is unspecified.

## Fixed arrays

```tep
const N: usize = 8

fn main():
    let data: [u8; N] = [42; N]
    let [first, .., last] = data
    assert(first == last)
```

`[value; N]` produces a fixed array and evaluates `value` once, including
when the length is zero. An element used multiple times must implement
`Copy`. A concrete length of one moves the value once. The runtime
lowering currently caps repetition at 65,536 entries because each aggregate
operand appears in the intermediate representation. Ordinary list literals
retain their existing vector or contextual fixed-array meaning.
Comprehensions and spread construct growable collections and need allocation.

See the complete [sensor analysis](../../examples/metaprogramming/analysis.tep).
