# Values and types

[Explicit layout](../systems/layout.md) specifies storage attributes and
[vector operations](../systems/hardware.md) specify arithmetic and mask
semantics on fixed arrays. The [byte transfer rules](../systems/allocators.md)
cover raw pointers, byte order and unaligned integer loads and stores.

[Handbook](../../README.md) · [Grammar](grammar.md) · [Memory](../systems/memory.md)

A binding has one static type. Each integer type exposes `MIN` and `MAX` constants, including `usize.MAX` for target-sized length calculations. The compiler may infer that type from its initializer and uses. No operation silently changes the type of a stored value. The target determines pointer width and natural alignment. In 0.7 the
selected [target description](../project/platforms.md) controls `usize`,
`isize`, pointer offsets, integer conversions and [layout](../systems/layout.md)
during checking, interpretation and LLVM lowering. A 32-bit compilation
rejects `4294967296` as a `usize` literal even on a 64-bit host. Fixed-width
integers keep their declared width.

## Built-in types

| Type | Values and use |
| --- | --- |
| `bool` | `true` or `false`, required by conditional control flow |
| `i8 i16 i32 i64 i128` | Signed two's-complement integers of the indicated bit width |
| `u8 u16 u32 u64 u128` | Unsigned integers from zero through 2<sup>width</sup> − 1 |
| `isize usize` | Signed and unsigned pointer-width integers, `usize` for lengths and offsets |
| `f32 f64` | Binary floating-point values with signed zero, infinities and NaNs |
| `char` | One Unicode scalar, excluding surrogate code points |
| `()` | Unit, one possible value and no payload |
| `!` | Never, no values, for functions that cannot return normally |
| `(A, B)` | Ordered product, fields `.0` and `.1` |
| `[T; N]` | Inline fixed-length array, length part of the type |
| `[T]` | Contiguous unsized sequence, normally seen through `&[T]` |
| `str` | Unsized valid UTF-8 bytes, normally seen through `&str` |
| `&T`, `&mut T` | Shared and exclusive references |
| `*const T`, `*mut T` | Raw pointers, including possible null pointers |
| `fn(A) -> B` | Pointer to a safe function with the native calling convention |

`Vec[T]`, `String`, `Box[T]`, `Option[T]` and `Result[T, E]` are library types with ordinary ownership. A `type` alias gives an existing type another spelling. A one-field struct creates a distinct type.

```tep
type Bytes = Vec[u8]

struct Port:
    number: u16

const HEADER: usize = 8
```

Constants require a declared type. The [constant evaluator](constants.md) supports primitive literals, named constants, tuples, plain records, fixed arrays, arithmetic, comparisons, boolean operators, layout queries and bounded calls to effect-free `const fn` bodies. Cycles, invalid operations and integer overflow are compile-time errors. Constants denote values and have no guaranteed address identity.

## Inference

1. Create fresh type variables for unannotated locals, literal element types and generic arguments at each call.
2. Propagate constraints from annotations, calls, return positions, constructors and operators. A variable may have several uses, all of which must agree.
3. Resolve methods and trait obligations when receiver types are known. Disallow guessing a receiver by searching for a method with a familiar name.
4. Default unconstrained integers to `i32` and floats to `f64`. A literal must fit. Check a leading minus with the literal before testing a signed minimum.
5. Reject remaining ambiguous types at the smallest useful binding. Show a possible annotation. A failed default never silently chooses a wider type.

```tep
let samples = [1, 2, 3]             # Vec[i32] absent other constraints
let flags: [u8; 3] = [1, 0, 1]     # fixed array
var pending: Vec[Port] = []
pending.push(Port(number=443))
let pair = (true, 42)
let single = (42,)
```

Function parameters, record fields and constants require explicit types. Missing return annotations mean unit. An unannotated empty list with no constraining use fails to type check. The inferred type of one function never depends on which downstream packages happen to use it.

### Allowed coercions

At a typed binding, argument, assignment or return site the following adjustments are permitted when lifetimes allow them.

- Shorten a reference's lifetime. Reborrow an exclusive reference as a shorter exclusive or shared reference.
- Borrowed array or vector to matching borrowed slice, preserving or weakening access. Borrowed `String` to `&str`. No mutable byte access to a string.
- Reference to a concrete implementor to a reference to a compatible `dyn` trait.
- Safe function item or noncapturing closure to its matching function pointer.
- A diverging expression of type `!` fits any expected result.

A value never implicitly becomes a borrow in an ordinary argument. Method receivers and formatting have narrowly defined borrowing rules. There are no implicit numeric conversions, deep copies or conversions from optional values to booleans.

## Arithmetic contract

Binary arithmetic requires matching numeric types. Unsigned negation is invalid. Signed and unsigned addition, subtraction and multiplication, signed negation and signed division overflow panic in **all** profiles. Division and remainder by zero panic on integers. Both `MIN / -1` and `MIN % -1` panic on signed integers. Integer division truncates toward zero. The remainder has the sign of the dividend when nonzero.

Integer bit operations act on fixed-width representations. The shift count has type `u32` and must be less than the left operand's bit width. Left shift discards high bits, unsigned right shift inserts zeroes and signed right shift extends the sign. A count outside the permitted interval panics.

```tep
let a: u8 = 250
let b: u8 = 10
let wrapped = a.wrapping_add(b)       # 4
let capped = a.saturating_add(b)      # 255
let checked = a.checked_add(b)        # None
```

The library provides checked, wrapping and saturating forms of add, subtract and multiply. Checked division yields `None` on zero or overflow. An optimizer may eliminate a check when it proves the error path unreachable.

For floating point use binary32 and binary64 with round-to-nearest ties-to-even for basic operations. Preserve observable signed zero and NaN comparisons. A NaN compares unequal even to itself. Relational comparisons involving NaN are false. Floating division by zero follows floating-point semantics. Remainder `%` is integer-only. Fused operations require an explicit method. NaN payload identity and cross-target bit equality for transcendental functions are outside the guarantee.

### Conversion

| Operation | Contract |
| --- | --- |
| `i64.from(n)` with `n: i32` | Every source value representable |
| `u8.try_from(n)` with `n: i32` | `Result[u8, RangeError]`, reject below 0 or above 255 |
| `n.truncate_u8()` on an integer | Explicit low eight bits |
| `n.to_f64()` on an integer | Round to nearest representable value, ties to even |
| `x.trunc_i32()` on a float | Truncate toward zero, return `None` for nonfinite or out-of-range result |
| `char.from_u32(n)` | `Option[char]`, reject invalid scalars |
| `f32.from_bits(bits)` | Interpret a `u32` bit pattern, inverse of `to_bits` |

`from` and `try_from` on primitives use compiler-recognized source types. Provide an annotated source if the choice is ambiguous. `as` is reserved for import aliases. A numeric value, boolean or character can be converted to an owned String with `.to_string()`. This requires allocation. Arbitrary reinterpretation of a value's storage requires a separately audited unsafe API.

## Storage and indexing

```tep
var bytes: [u8; 4] = [10, 20, 30, 40]
let middle: &[u8] = &bytes[1..3]
print(middle.len())
bytes[0] = 0
```

Indices and slice endpoints are `usize`. Indexing an array, slice or vector produces a place. Reading a `Copy` element copies it. Borrow a noncopyable element, or use an operation such as `remove` to take ownership. The half-open slice requires `start <= end <= len`. A failed index or slice check panics. `get` and `get_range` return options instead. An empty slice at the end is valid.

A list literal in an array context must have exactly the required length. Otherwise it creates an owned vector. Elements evaluate left to right and move into the collection. Arrays of length zero are supported. There is no implicit conversion from an owned array into an allocated vector.

## Text is a sequence of scalars encoded as bytes

```tep
let word = "café"
print(word.len())                  # 5 bytes
for ch in word.chars():
    print(ch)
```

Here `é` is the single scalar U+00E9. Four scalars occupy five bytes. A visual character can contain several scalars. No text operation automatically normalizes equivalent spellings. Equality compares UTF-8 bytes. Integer indexing into text is rejected. `word.bytes()` gives a byte view. `word.get_range(0..4)` returns `None` because byte four is inside a scalar. `word.get_range(0..3)` returns `Some("caf")`.

Owned strings preserve UTF-8 after every safe mutation. Conversion of arbitrary bytes to text validates them. Lossy conversion must have an explicitly lossy name. A text value may contain embedded zero bytes, which matters at a [C interface](../systems/c-interop.md).

## Recursive owned data

A non-generic type can contain itself indirectly through `Box` or `Vec`.
Every recursive path must pass through indirection. A separate by-value
cycle still has infinite size. A leaf or empty collection gives the
structure a finite end.

```tep
enum Tree:
    Leaf(i32)
    Branch(Box[Tree], Box[Tree])
```

The [tree example](../../examples/metaprogramming/tree.tep) also stores
children in a vector. Moving a root transfers its descendants. Destruction
recursively releases the owned data. Very deep trees can exhaust the
runtime stack. Recursive owners with generic parameters or stored borrows
are rejected in this checkpoint.
