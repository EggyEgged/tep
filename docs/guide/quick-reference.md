# tep quick reference

[Handbook](../../README.md) · [First program](first-program.md) · [Full grammar](../reference/grammar.md)

This page uses the proposed hosted edition 1 syntax. Each row is a separate fragment. Four spaces introduce a block. The first two lines of a program can be this short.

```tep
fn main():
    print("hello")
```

## Everyday forms

| Write | To |
| --- | --- |
| `# note` or `## API description` | Comment or document the next declaration |
| `let n = 3` | Infer an immutable local |
| `var n: u64 = 3` | Choose a type and allow reassignment |
| `const LIMIT: usize = 64` | Define a compile-time value |
| `let (x, y) = pair` | Split a tuple |
| `let rgb: [u8; 3] = [0, 128, 255]` | Store a fixed array inline |
| `var queue: Vec[String] = []` | Start an empty growable list |
| `let title = "index"` | Borrow static UTF-8 text |
| `let title = String.from("index")` | Make an owned copy of text |
| `let line = f"count {n}"` | Format into owned text |
| `import std.fs` | Bind a module as `fs` |
| `pub import package.parser.Token` | Export a local type through the package root |

## Short forms in 0.7

| Write | Meaning |
| --- | --- |
| `greet("Alex", greeting="Welcome")` | Supply a named argument after a positional one |
| `User(name, age)` | Initialize fields from same-named locals |
| `User(age=26, ..old)` | Take the remaining fields from the base |
| `user.?age ?? 0` | Map an optional field and compute a fallback only when absent |
| `[n * n for n in 1..=10 if n % 2 == 0]` | Collect the squares of even numbers through ten |
| `[0, ..items]` | Prepend a value while consuming an iterable |
| `[0; N]` | Repeat a value in a fixed array |
| `[first, .., last]` | Match a sequence with at least two elements |
| `case n @ 1..=10:` | Bind the value when it falls in the inclusive interval |
| `f"{n:08x}"` | Pad an integer to eight hexadecimal digits |
| `@derive(Clone, Eq)` | Request structural implementations |
| `reflect.fields(User)` | Inspect visible field names with core.reflect |
| `check_all!(one, two)` | Invoke a file-local macro |

See [calls](../reference/flow.md), [collections](../reference/comprehensions.md),
[patterns](../reference/data.md), [macros](../reference/macros.md)
and [reflection](../reference/reflection.md) for ownership and visibility rules.

## Read a signature

```tep
pub fn lookup['a](names: &'a [String], index: usize) -> Option[&'a str]:
    let name = names.get(index)?
    return Some(name.as_str())
```

Read from left to right. The public function borrows a sequence of strings, takes an index by value and may return a view into that sequence. `'a` connects the view to the input. It can be omitted here because there is only one borrowed input. `?` returns `None` immediately for an invalid index.

| Parameter | Call with | What the caller keeps |
| --- | --- | --- |
| `name: String` | `save(name)` | Ownership transferred |
| `name: &str` | `inspect(&name)` | Owner, subject to any returned loan |
| `name: &mut String` | `edit(&mut name)` | Owner after exclusive use ends |
| `count: u32` | `repeat(count)` | An independent integer value |
| `values: &[u8]` | `scan(&buffer)` | Array or vector storage |
| `item: &dyn Measure` | `report(&item)` | Owner, with runtime dispatch for trait calls |

## Choose control flow

```tep
fn sum_below(values: &[i32], limit: i32) -> i64:
    var total: i64 = 0
    for value in values:
        if *value >= limit:
            continue
        total += i64.from(*value)
    return total
```

| Form | Behavior |
| --- | --- |
| `if ready and not busy:` | Both operands must be boolean |
| `elif retry:` then `else:` | Check alternatives in order |
| `while remaining > 0:` | Test before each iteration |
| `for i in 0..n:` | Include zero and exclude `n` |
| `for x in items:` | Consume an owned vector |
| `for x in &items:` | Borrow each element |
| `for x in &mut items:` | Borrow each element exclusively |
| `break`, `continue`, `return` | Leave loop, advance loop, leave function |
| `pass` | Empty statement block |

## Choose an outcome

```tep
fn explain(value: Option[i32]):
    match value:
        case Some(n) if n < 0:
            print("negative")
        case Some(n):
            print(n)
        case None:
            print("missing")
```

Use `Option[T]` for absence and `Result[T, E]` for a reason. A guarded case needs a fallback. `_` ignores a payload. Matching `&value` borrows the fields. Matching `value` takes ownership unless the subject is copyable.

| Need | Start with |
| --- | --- |
| Fallible index | `items.get(i)` |
| Checked index with a known invariant | `items[i]` |
| Borrow part of a sequence | `&items[start..end]` |
| Independent owned copy | `value.clone()` |
| Possible overflow | `a.checked_add(b)` |
| Known modular arithmetic | `a.wrapping_add(b)` |
| Widening or checked narrowing | `i64.from(n)` or `u8.try_from(n)` |
| Propagate the same error type | `let text = fs.read_text(path)?` |
| Convert an error first | `read().map_err(\|e\| LoadError.Read(e))?` |

## Find the next page

For an unexpected move, see [ownership](../reference/ownership.md). For a missing match arm, see [coverage](../reference/data.md). For a type mismatch, see [inference and conversion](../reference/types.md). To define a reusable interface, see [traits](../reference/traits.md). For a build or packaging question, see [commands](../tools/cli.md) and [manifests](../tools/packages.md).
