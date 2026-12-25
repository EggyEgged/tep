# Errors and panics

[Handbook](../../README.md) · [Patterns](data.md) · [Report example](../guide/report.md)

## Pick an outcome type

| Situation | Interface |
| --- | --- |
| Search may find nothing | `Option[T]` |
| A caller can act on the cause of failure | `Result[T, E]` |
| Absence and failure both matter | `Result[Option[T], E]` |
| A violated internal invariant prevents continuing | `panic(message)` |
| An operation cannot finish normally | Return type `!` |

The two prelude types behave like these declarations.

```tep
pub enum Option[T]:
    None
    Some(T)

pub enum Result[T, E]:
    Ok(T)
    Err(E)
```

A value of type `T` never gains a null state implicitly. Nested options have distinct meanings. `None` and `Some(None)` represent different states of `Option[Option[T]]`. An enum's semantic variants do not prescribe a separate tag in memory.

## Propagate without losing the reason

```tep
enum InputError:
    BadNumber
    OutsideRange(u32)

fn parse_percent(text: &str) -> Result[u32, InputError]:
    match text.trim().parse_u32():
        case Err(_):
            return Err(InputError.BadNumber)
        case Ok(n):
            if n > 100:
                return Err(InputError.OutsideRange(n))
            return Ok(n)

fn remaining(text: &str) -> Result[u32, InputError]:
    let used = parse_percent(text)?
    return Ok(100 - used)
```

`?` evaluates the operand once. On success it produces the payload. On failure it returns from the enclosing function or closure. All ordinary scope cleanup applies. The final function has the same behavior as this longer spelling.

```tep
fn remaining_long(text: &str) -> Result[u32, InputError]:
    match parse_percent(text):
        case Ok(used):
            return Ok(100 - used)
        case Err(reason):
            return Err(reason)
```

The surrounding result may have a different success type. The error type must match exactly after alias expansion. There is no automatic exception translation. Use `map_err` to wrap a cause or `match` to add context. Do not discard a useful source error at an API boundary unless the public contract calls for a smaller set of failures.

```tep
import std.fs
import std.io

enum LoadError:
    Read(io.Error)
    Value(InputError)

fn load(path: &str) -> Result[u32, LoadError]:
    let text = fs.read_text(path).map_err(|e| LoadError.Read(e))?
    return parse_percent(&text).map_err(|e| LoadError.Value(e))
```

This fragment belongs in a module with `InputError` and `parse_percent`. Imports appear at the top of that file.

### Optional propagation

```tep
fn second_byte(bytes: &[u8]) -> Option[u8]:
    let item = bytes.get(1)?
    return Some(*item)
```

`?` on `Option` requires an enclosing `Option` return and propagates `None`. To use it in a result-returning function, first call `ok_or(error)` or `ok_or_else(factory)`. Converting an error to absence explicitly discards the diagnostic. `?` is invalid in unit-returning functions, in constants or directly on a raw pointer.

## Handling outcomes

- `match` makes all control paths visible. A specific error can trigger a retry while others propagate.
- `map` transforms a success and preserves the alternative. `and_then` calls a function returning another outcome and avoids an extra nesting level.
- `unwrap_or(value)` evaluates its fallback before the call. `unwrap_or_else(f)` computes the fallback only when needed. The result version passes the error to `f`.
- `expect("invariant description")` panics on failure. An explanation should describe the invariant that the surrounding code established.
- A discarded `Result` expression is a compile error. `let _ = operation()` explicitly acknowledges the loss and is linted. Ordinary unused `Option` expressions receive a warning.

## Panic boundary

Panic means a terminal failure of this program instance. Bounds violations, checked arithmetic failures, failed assertions and failed infallible allocations enter the same path. Hosted builds attempt to report the cause and source location, then abort. A freestanding image supplies its own nonreturning handler. Diagnostics themselves must have a minimal path that needs no allocation.

There is no stack unwinding, catch mechanism or guaranteed cleanup on panic. Panicking in a worker terminates the process. A C caller cannot catch a tep panic as a return code. A test runner isolates panic-sensitive cases in separate processes on hosted targets. Assertions remain active in release builds.

For an external protocol, validate input with fallible operations before using indexing or narrowing. A panic in safe code is a correctness or availability problem. Undefined behavior is a separate violation of the [unsafe contract](../systems/memory.md).

## Resource errors

A destructor cannot return a result. Give buffered and transactional resources an explicit operation such as `finish() -> Result[(), Error]`. Document whether retry is permitted after failure. Treat cleanup at scope exit as a fallback. Failing `?` executes cleanup but cannot recover an error silently lost by a destructor.

## Optional access and fallback

```tep
struct User:
    age: u32

fn age(user: Option[User]) -> u32:
    return user.?age ?? 0
```

`opt.?field` maps a field access over an Option. `opt.?method(arg)`
also skips evaluation of the arguments when the value is absent. These
forms consume the Option as a match would. A method returning an Option
produces a nested Option. The compiler never flattens it implicitly.
`opt ?? fallback` evaluates the right side only for None. Its type must
match the payload. The operator groups right and binds more loosely than
`or`. At the end of an expression `??` still propagates twice. Parenthesize
a double propagation before a binary operator to disambiguate it.

The order of punctuation matters. Existing `value?.field` propagates
failure from the enclosing function and selects a field on success.
With an expected payload type and an enclosing Result return type,
`let n: u8 = .Err(42)?` infers both type arguments when the error type
is i32. Error conversion remains explicit.
