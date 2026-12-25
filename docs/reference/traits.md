# Traits and generics

[Handbook](../../README.md) · [Data](data.md) · [Modules](modules.md)

Generic definitions are checked once against their declared bounds. A function cannot assume an operation just because all current callers happen to support it. The normal native implementation specializes generic code for concrete arguments. Choosing a trait object requests indirect dispatch.

## A first trait

```tep
pub trait Measure:
    fn size(&self) -> usize

    fn empty(&self) -> bool:
        return self.size() == 0

pub struct Span:
    pub length: usize

impl Measure for Span:
    fn size(&self) -> usize:
        return self.length

pub fn bigger[T: Measure](left: T, right: T) -> T:
    if left.size() >= right.size():
        return left
    return right
```

`bigger` borrows for comparison and moves the selected value. The other value is dropped. A tie preserves the first argument. Both parameters must have the same type. Calling `bigger(Span(length=3), Span(length=5))` infers `T = Span`.

A trait declares required methods and may supply defaults. A default can use only the trait contract. An implementation supplies every required member with matching parameter types, receiver mode, generic constraints and result. Trait members inherit the trait's visibility. Do not repeat `pub` on them.

## Generic containers

```tep
pub struct Slot[T]:
    value: Option[T]

impl[T] Slot[T]:
    pub fn empty() -> Self:
        return Slot(value=None)

    pub fn take(&mut self) -> Option[T]:
        return self.value.take()

    pub fn put(&mut self, value: T) -> Option[T]:
        return self.value.replace(value)
```

```tep
var slot: Slot[String] = Slot.empty()
let previous = slot.put(String.from("one"))
let current = slot.take()
```

Here `previous` is `None` and `current` owns the original string. No cloning is required. `Slot.empty()` uses the expected type to infer its parameter. In expressions square brackets always index, so use an annotation to resolve an otherwise unconstrained constructor. Generic type arguments appear in type positions.

A generic parameter has an implicit sized requirement. Unsized inputs appear behind a supported pointer type in concrete signatures. Functions and nominal declarations support type and lifetime parameters. Module functions, records, enums and type aliases also support [constant `usize` parameters](constants.md) for fixed array lengths. Type aliases can constrain type parameters with `Copy`, `Send` and `Sync`. Each instantiated array has a concrete length. Generic arithmetic on lengths, specialization and higher-kinded types are deferred.

## Associated types

```tep
trait Source:
    type Item
    fn read(&mut self) -> Option[Self.Item]

fn next_byte[S: Source[Item=u8]](source: &mut S) -> Option[u8]:
    return source.read()
```

An implementation selects a single `Item` for each trait and implementing type combination. Inside a generic function write `S.Item` when exactly one visible bound supplies that member. Reject ambiguous projections. A named equality such as `Item=u8` constrains the projection. Positional arguments to the trait come before equalities.

The library's `Iterator` has an associated `Item` and `next(&mut self) -> Option[Self.Item]`. `IntoIterator` additionally associates an iterator type whose `Item` must match the declared item. The compiler validates that library relationship when checking a `for` statement.

## Resolution and coherence

- Define inherent methods only in the package defining the receiver type. Associated functions are selected through the type, for example `Span.make(...)` if that function exists.
- For `receiver.method(...)`, inspect the receiver and then built-in reference and `Box` dereferences. At each level prefer an applicable inherent method, then visible trait methods. Stop at the first level with candidates. Never insert a clone or move out of a borrowed owner.
- A `self` receiver consumes the value. `&self` and `&mut self` request implicit loans. An inaccessible or conflicting method produces an error with candidate locations. Use `Measure.size(&span)` to choose the trait explicitly.
- Trait implementations are visible through package metadata even if the method name needs a trait import. A package must own the trait or the outer nominal implementing type. An alias does not confer ownership.
- Reject two implementations if their heads may unify for any permitted substitution. The initial checker is conservative and does not use absence of another trait implementation to prove disjointness. No specialization or negative user implementations.
- Bound solving uses finite obligations, a recursion limit with a readable chain and cycle detection. Ordinary recursive obligations cannot prove themselves. Structurally derived thread markers have a separate rule.

A wrapper such as `struct LocalTime` containing a foreign time value gives a package its own type on which to implement another package's trait without creating a conflict for every other user of that value.

## Static or dynamic?

```tep
fn report_size(value: &dyn Measure):
    print(value.size())

fn main():
    let span = Span(length=8)
    report_size(&span)
```

The borrowed trait object carries access to the original value and a table of operations. Coercing a reference needs no heap allocation. An owned `Box[dyn Measure]` uses owned storage. The object cannot outlive any captured borrow. The dispatch table layout is private to the compiler.

A dynamically usable trait must have callable methods with a borrowed receiver, no method-level type parameters and no use of bare `Self` outside the receiver. Fix all associated types in the object type. An implementation may have other inherent functions, which remain inaccessible through the object.

| Choose | When | Cost to measure |
| --- | --- | --- |
| `T: Measure` | Concrete types known at each call | Specializations, build time and code size |
| `&dyn Measure` | Heterogeneous borrowed values | Indirect calls and missed inlining |
| An enum | Small closed family of alternatives | Largest payload, tag and branches |
| `fn(A) -> B` | Callback needs no environment | Indirect call |

## Compiler-recognized contracts

`Copy` and `Drop` are mutually exclusive. The prelude also supplies `Display` for references to displayable values, forwarding to the referent. A user requests a structurally valid copy implementation with `impl Copy for Point:` followed by an indented `pass`. Empty marker implementations are the only implementation suites allowing `pass`. `Clone`, `Display`, `Debug`, `Eq`, `Ord` and `Hash` are library traits.

### Operators

Primitive arithmetic, overflow, shifts and floating point comparisons retain
their built-in semantics. For nominal owners the compiler selects an
explicit implementation from the [prelude](../../library/core/prelude.tep).
An inherent method with the same name does not enable an operator.

| Operator | Contract |
| --- | --- |
| `+`, `-`, `*`, `/`, `%` | Add, Sub, Mul, Div, Rem |
| Unary `-`, `~` | Neg, BitNot |
| `&`, `|`, `^`, `<<`, `>>` | BitAnd, BitOr, BitXor, Shl, Shr |
| Compound assignment | The corresponding Assign trait, e.g. AddAssign.add_assign |
| `==`, `!=` | Eq.equals |
| `<`, `>`, `<=`, `>=` | Ord.less with possible reversal and negation |
| `v[i]` | Index.index or IndexMut.index_mut, borrowing the receiver with a usize index |

Arithmetic consumes its operands. The right operand has type Self except
for shifts, which take u32. `type Output = Self` supplies the default
associated type. Compound assignment takes an exclusive receiver and
returns unit. Comparisons borrow both operands in written order, even
when reversing the comparison. Index implementations return a reference
to their associated Output and must enforce their own bounds. Reading
through the reference never implicitly clones the element. See the
[generic vector example](../../examples/metaprogramming/matrix.tep) and
[derivable contracts](derive.md).

## Thread safety markers

`Send` permits ownership transfer and `Sync` permits sharing by reference.
The compiler derives these traits from fields, variant payloads and closure
captures. A manual implementation is an error. A separate `'static` bound
excludes values borrowing short-lived data. See the [transfer rules](../systems/concurrency.md#transfer-and-sharing-rules)
for the library types with special behavior.

## Experimental implementation

[Pair](../../examples/impl.tep) supports generic inherent methods and a trait
implementation. An implementation can match repeated parameters,
concrete arguments and [constant lengths](constants.md#constant-parameters).
Overlapping heads
for one trait and nominal owner produce E0502. A method supplied by two
visible traits produces E0503 at the ambiguous call. Use `Width.width(&pair)`
to select one implementation. Multiple ordinary bounds use `+`.

[Source](../../examples/associated.tep) illustrates `Self.Item`, `S.Item` and
a named equality. A missing or incompatible associated type produces E0501.
The compiler checks unused generic bodies and default methods before emitting
specializations. In 0.7, positional trait parameters name associated type slots.
A receiver has a single coherent choice for those slots. An implementation
cannot overload the trait on another set of arguments. A local trait can
add an extension method to a primitive. Ordinary generic bounds restrict
when a uniform implementation is applicable.

```tep
trait Scale[T]:
    fn scale(&self, value: T) -> T

impl Scale[i32] for i32:
    fn scale(&self, value: i32) -> i32:
        return *self * value

fn apply[S: Scale[i32]](s: S) -> i32:
    return s.scale(7)
```

Trait parameters must be unconstrained type names. Parameterized traits
cannot supply default method bodies. A generic method requirement can use
`Copy`, `Display`, `Send`, `Sync` or `'static` bounds. For example,
`fn pair[T: Copy](&self, x: T) -> (T, T)` can duplicate its input.
Use the same method parameter names and set of bounds in the implementation.
Order is immaterial. Calls through another generic parameter still check
the method's bounds. Methods with type parameters require static dispatch.
Other generic method bounds, borrowed associated types and overlapping
specializations remain outside the supported subset.

[Shape](../../examples/dispatch.tep) demonstrates two tables for the same
interface. The supported objects are shared or exclusive references to
non-generic nominal implementations. Each method needs a borrowed receiver,
owned arguments and an owned result. Associated types and other uses of
`Self` disqualify the interface. E0504 points to the incompatible member.
The compiler also accepts [owned trait objects](../../examples/box_dyn.tep) for supported object-safe traits.

The experimental bundled collections module supplies `Eq`, `Hash` and `Ord`
implementations for selected scalar and string keys. Bounds use the existing
`K: Eq + Hash` syntax. Integer implementations use a canonical scalar owner
name for method selection and the same static specialization as records.
The compiler reserves built-in trait implementations on primitive receivers for library sources. User-defined records can implement the imported traits.


In 0.3.0-dev.1 a uniform implementation can permute distinct receiver
parameters. The checker maps bounds to receiver slots before specialization.
An implementation of an imported trait requires a local receiver or a local
trait in the package graph. Callable bounds put the result type last.
For example, `FnOnce[T]` has zero inputs and returns T, and
`Fn[&T, &T, bool]` is a binary predicate. Capturing closures can supply a
lazy Option fallback as shown in [stored.tep](../../examples/stored.tep).
