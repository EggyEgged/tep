# Records, enums and patterns

[Handbook](../../README.md) · [Ownership](ownership.md) · [Traits](traits.md)

## Records

```tep
pub struct Point:
    pub x: i32
    pub y: i32

impl Point:
    pub fn origin() -> Self:
        return Point(x=0, y=0)

    pub fn shift(&mut self, dx: i32, dy: i32):
        self.x += dx
        self.y += dy

    pub fn on_axis(&self) -> bool:
        return self.x == 0 or self.y == 0
```

Construct a record by naming its fields in any order. A bare name such as
`x` in `Point(x, y=3)` means `x=x`. Explicit fields evaluate once in
written order. A final `..base` supplies remaining fields from an existing
plain record of the same type. This consumes a noncopyable base, moving
the needed fields and cleaning up overridden fields. Types with custom
destructors and overlapping representations do not support updates.
Without an update, omitted fields need declared defaults. Defaults run
after explicit fields in declaration order. A duplicate, missing required
field or inaccessible field is an error. Within an implementation `Self` names the implementing type. Use `Point.origin()` to call a function without a receiver.

```tep
var p = Point.origin()
p.shift(3, 0)
print(p.on_axis())
```

A mutable binding permits changing accessible fields. A shared reference permits reads. Field selection follows references automatically. A type can protect invariants by keeping at least one field private and exposing a validated constructor. Record identity is nominal. Matching the fields of another record does not make the two types interchangeable.

The [explicit layout rules](../systems/layout.md) cover packed records, minimum alignment, single-word bitfields and unions. A union constructor selects exactly one member. Accessing a union member requires an unsafe block. An `opaque struct Handle` declaration introduces an incomplete [C tag](../systems/c-interop.md#opaque-handles-and-variadic-imports) usable only behind a raw pointer.

## Enums

```tep
enum Message:
    Quit
    Move(i32, i32)
    Label(String)
    Failed(u32, String)

fn describe(message: &Message) -> &str:
    match message:
        case Message.Quit:
            return "quit"
        case Message.Move(dx, dy) if *dx == 0 and *dy == 0:
            return "stationary"
        case Message.Move(_, _):
            return "moved"
        case Message.Label(text):
            return text
        case Message.Failed(_, reason):
            return reason
```

Exactly one variant is active. A payload belongs to that variant and is initialized and destroyed with it. Use a struct payload when fields need names. Variants are qualified by their enum except the four prelude constructors `Some`, `None`, `Ok` and `Err`. A payload-free variant has no parentheses.

The function matches a shared reference. Its payload bindings borrow fields. `text` and `reason` are `&String` and can be returned as `&str` tied to `message`. The other arms use static text, which can be shortened to the same lifetime.

### Explicit discriminants

```tep
@repr(u16)
enum Code:
    Ready = 200
    Created
    Missing = 404
```

When the expected type identifies an enum, a leading dot selects a
variant from that type. For example, `let color: Color = .Blue` and
`return .Rgb(1, 2, 3)` in a function returning Color use that enum.
Qualify the constructor with its enum when the context is ambiguous.

A fieldless enum with `@repr(u8)`, `@repr(u16)`, `@repr(u32)` or `@repr(u64)` may give a variant an unsigned integer literal. Omitting the first value gives zero. Each subsequent implicit value is one greater than the previous value. Duplicate or out-of-range values are errors. `Code.Created.discriminant()` yields the `u16` value 201. Patterns still name the variant. External integer data must be validated before mapping it to a variant.

## Pattern rules

| Pattern | Meaning |
| --- | --- |
| `_` | Accept anything without binding or taking a field |
| `name` | Bind the selected value in the current binding mode |
| `0`, `'a'`, `"yes"`, `false` | Compare to a compatible literal |
| `(a, b)` | Destructure a tuple of exactly two fields |
| `0..13`, `'a'..='z'` | Half-open or inclusive literal interval |
| `n @ 1..=9` | Bind the matching value to `n` |
| `[x, y]` | Match exactly two elements |
| `[first, .., last]` | Match at least two elements and ignore the middle |
| `Point(x=n, y=0)` | Bind the horizontal coordinate when the vertical one is zero |
| `Point(x=n, ..)` | Ignore all unspecified fields |
| `Some(Ok(n))` | Require both constructors and bind the nested payload |
| `Mode.Read \| Mode.Write` | Accept either alternative |

A bare binding must start with a lowercase letter or underscore. Uppercase identifiers in patterns resolve to constructors or constants. Alternative patterns must introduce the same names with identical types and binding modes. Each case has its own lexical scope. No fallthrough occurs. Floating-point literal patterns and arbitrary equality functions are unsupported.

A record pattern must name every field unless it ends in `..`. Inaccessible fields require `..` and cannot be named. A binding in `let`, `var` or `for` must be irrefutable.

```tep
let pair = (10, 20)
let (left, right) = pair
let Point(x=x, ..) = Point.origin()
```

**Rejected**

```tep
let Some(value) = maybe_value
```

Here `maybe_value: Option[i32]` could be `None`. A match must specify what to do in that case.

## Sequences and conditional binding

```tep
fn ends(xs: &[i32]) -> i32:
    return match xs:
        case []:
            0
        case [one]:
            *one
        case [first, .., last]:
            *first + *last

fn main():
    var stack = [1, 2, 3]
    if let [x, ..] = &stack if *x > 0:
        print(*x)
    while let Some(n) = stack.pop():
        print(n)
```

A sequence pattern checks the length before examining any elements. It
works with fixed arrays, vectors and borrowed slices. Use at most one
anonymous `..` and at most 32 explicit elements. The checker distinguishes
all lengths where a prefix can overlap a suffix. A known array length rules
out impossible shapes. Use `let [x, ..] = array` for an irrefutable shape.
A binding from an owned indexed element requires a copyable element.
Borrow the sequence to inspect noncopyable elements. The usual conservative
index aliasing rules still apply to exclusive access.

`name @ pattern` binds the entire matched value. Simultaneous whole and
part bindings need a shared borrow or a copyable value. A match guard
sees the tentative bindings before any payload move.

`if let` tries a refutable pattern once. Its optional `else` handles
failure. `while let` evaluates its subject afresh on every iteration and
stops on failure. An optional trailing `if` guard is part of the test in
both forms. An owned subject is consumed even on a failed guard.
The [postfix evaluator](../../examples/metaprogramming/evaluator.tep)
combines guarded control flow, integer patterns and stack validation.

Tuple assignment uses distinct mutable local names. In
`(a, (b, c)) = (c, (a, b))` the complete right side is evaluated before
writing the destinations from left to right. The normal move and cleanup
rules apply. Field and index destinations are unsupported in this form.

## Binding modes and guards

A match evaluates the subject once. Selecting a case tests its shape and literals before evaluating its optional guard. A false guard continues with the next case. A guard may inspect tentative bindings but cannot consume or mutate them or invalidate the subject. Side effects on unrelated values are observable and are not rolled back.

- Matching a value creates an owned subject. A noncopyable source is consumed even if the winning pattern only inspects a tag. Commit payload moves only after the guard succeeds. Drop ignored owned fields at the end of the case.
- Matching `&value` transparently inspects the referent. A binding at a field is a shared reference even when the field is copyable. Literal tests inspect the underlying value.
- Matching `&mut value` grants exclusive references to disjoint selected fields after guard success. Guards see read-only access. Applying this rule through any shared layer gives shared access.
- A wildcard on an owned subject does not create a binding. It also does not restore ownership of that subject to the caller.

```tep
fn increment(slot: &mut Option[u32]):
    match slot:
        case Some(n):
            *n += 1
        case None:
            pass
```

## Coverage and evolution

The compiler checks coverage by decomposing constructor alternatives and their fields. For `bool` there are two cases. For tuples and records there is one constructor with several components. For an enum check every visible variant, recursively. A range pattern partitions the integer or character domain at its endpoints. This lets the checker prove coverage without enumerating every value. Character intervals use Unicode scalar order and skip surrogates. Without range patterns use an unguarded catch-all for integers and characters. Text always needs a catch-all.

Guarded cases never establish coverage. A prior unguarded case that covers a later pattern makes it unreachable and is an error. Diagnostics must show at least one concrete missing shape, for example `Some(Err(_))`. Ordering matters for overlapping cases.

A public enum marked `@non_exhaustive` requires an unguarded catch-all outside its defining package, even when the current list is fully covered. This permits future variants. Adding a variant to an ordinary public enum is a breaking change. Neither kind of enum promises a particular in-memory tag unless the [representation rules](../systems/memory.md) expressly provide one.
