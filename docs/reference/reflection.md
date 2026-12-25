# Compile-time reflection in 0.7

[Handbook](../../README.md) · [Constant execution](constants.md) · [Privacy](modules.md)

Import `core.reflect` to ask the compiler about a named type, function or
declaration. Each query yields an ordinary immutable value. A program needs
no runtime type registry. A query used in runtime code materializes only the
requested result. A query used in a constant initializer runs during checking.

```tep
import core.reflect

struct Pixel:
    red: u8
    green: u8
    blue: u8

const_assert(reflect.contains(reflect.fields(Pixel), "green"))

const fn label_bytes() -> usize:
    var total: usize = 0
    for field in reflect.fields(Pixel):
        total += field.len()
    return total

const BYTES: usize = label_bytes()

fn main():
    print(BYTES)
```

The example prints 12. [The lookup table](../../examples/metaprogramming/lookup.tep)
uses variant names to generate a fixed-size array. No field values are read.
Reflection grants no additional permission to construct a record, move a
field, take a reference or perform raw access.

## Queries

Here `T` is a type name. Use a concrete alias such as
`type PixelResult = Result[Pixel, u32]` to inspect a generic instance.
`V`, `Field` and `Interface` are identifiers. The compiler resolves names
in the caller's module. Lists have type `[&str; N]`, where `N` is known
during checking. Use ordinary indexing, `.len()` and iteration.

| Expression | Result |
| --- | --- |
| `reflect.name(T)` | Expanded type spelling as `&str` |
| `reflect.category(T)` | A string such as `"integer"`, `"struct"`, `"enum"`, `"array"` or `"reference"` |
| `reflect.fields(T)`, `reflect.field_types(T)` | Visible record field names and resolved types, in declaration order |
| `reflect.variants(T)` | Enum variants in declaration order |
| `reflect.payload_types(T, V)` | Types of the selected variant's positional payload, in order |
| `reflect.arguments(T)` | Nominal type and length arguments, excluding erased lifetimes |
| `reflect.traits(T)` | Sorted visible implemented traits, including applicable structural markers |
| `reflect.implements(T, Interface)` | Boolean obligation check, using the compiler's trait solver |
| `reflect.methods(T)` | Sorted visible implementation signatures, including receivers, trait-qualified when applicable |
| `reflect.parameters(f)`, `reflect.result(f)` | Parameter type list and return type string for a module function |
| `reflect.attributes(item)` | Declaration attributes recorded by the frontend, in order, including arguments when present |
| `reflect.size_of(T)`, `reflect.align_of(T)`, `reflect.offset_of(T, Field)` | Target layout in bytes as `usize`, with the same checks as the unqualified operations |
| `reflect.contains(names, needle)` | Exact string membership, implemented as an ordinary [constant function](../../library/core/reflect.tep) |

Only public fields and methods of other modules appear. A query for a
private offset is an error. A private component of a visible signature
appears as `<private>`. Implementation signatures describe types, without
lifetime, effect or parameter-name information. Intrinsic operations outside
impl blocks have no method entries. Type spellings may depend on local
import aliases and are unsuitable as persistent identifiers.

Use a concrete type for structural queries. Parameter, result, method and
trait queries require completed signatures, so they cannot determine
declaration layouts. Reflecting an unknown name, selecting the wrong type
category, and exceeding a query's 65,536-unit list budget are diagnostics.
There are no dynamic queries or generated field accessors in this API.
