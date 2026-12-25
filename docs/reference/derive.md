# Deriving implementations

[Handbook](../../README.md) · [Traits](traits.md) · [Ownership](ownership.md) · [JSON](../systems/structured.md)

In the 0.7 experimental compiler, put a single `@derive` list immediately
before a struct or enum. Each entry expands into an ordinary implementation
in the declaring module. This gives the implementation access to private
fields while callers remain subject to the original visibility rules.

```tep
@derive(Clone, Debug, Eq, Hash, Display)
struct User:
    name: String
    age: u32

fn main():
    let first = User(name=String.from("Ana"), age=31)
    let second = first.clone()
    assert(first.equals(&second))
    assert(first.hash() == second.hash())
    print(first)
```

This prints `User(name=Ana, age=31)`. Assignment still moves a User.
The explicit clone copies the owned string into independent storage.

## Contracts

| Entry | Generated operation |
| --- | --- |
| `Copy` | Opt into implicit bitwise copies, subject to the compiler's field and destructor checks. |
| `Clone` | `clone(&self) -> Self` reconstructs the record or active variant from clones of its components. |
| `Eq` | `equals(&self, other: &Self) -> bool` checks the same variant and equal fields, stopping at the first difference. |
| `Ord` | `less(&self, other: &Self) -> bool` compares variants in declaration order, then fields lexicographically using their `Ord` implementations. |
| `Hash` | `hash(&self) -> usize` combines the variant index and field hashes in declaration order using wrapping arithmetic. |
| `Default` | `default() -> Self` constructs a record or the first enum variant. Explicit field initializers take precedence. |
| `Debug` | `debug(&self) -> String` displays field names and values using the fields' Debug implementations. |
| `Display` | `display(&self) -> String` uses display formatting for the fields. `print`, `eprint` and formatted strings call this implementation. |
| `Serialize`, `Deserialize` | Import `std.json` for [checked JSON conversion](../systems/structured.md#derived-json-codecs). |

Generic records and enums receive a bound on **each** type parameter
for the derived trait. This is conservative, including for ignored fields.
For instance, deriving Eq for `Pair[T]` generates `impl[T: Eq] Eq for Pair[T]`.
An incompatible field fails during ordinary method resolution. A concrete
instantiation must meet the resulting bounds. A handwritten implementation
can supply a different algorithm. Overlapping explicit and generated
implementations are rejected. The usual ban on copying owners and types
with custom destruction applies to derived Copy.

Integer, boolean and character comparisons work in core. Floating point
values lack a total ordering and Eq. The scalar Hash implementations cover
integers. String, Vec and Option support structural operations when their
components allow them. Hash values are target-sized, unsuitable as durable
IDs. Defaults use zero, false, the zero scalar, empty strings or vectors,
None, or the nested type's default operation. Debug and Display allocate
and produce readable text, with no escaping guarantee. Use JSON for
machine-readable output. Both Debug and Display expose private fields,
including fields ignored for JSON, so consider an explicit implementation
for sensitive data.

## Limits

There is no user-defined derive interpreter, runtime type registry or access
to the compiler host. Derivation rejects opaque records, unions, lifetime
parameters and constant parameters. Packed and bit fields must still permit
each generated access. Type aliases, arrays, tuples and references can lack
a required trait or constructor. The compiler limits a single declaration to
1,024 fields or variant and payload positions and budgets 1 MiB of generated
source per module. Diagnostics point to the attribute or offending field.
API pages list generated signatures. The same checked implementations
execute in the interpreter and in native builds.
