# Functions and control flow

[Handbook](../../README.md) · [Grammar](grammar.md) · [Ownership](ownership.md)

## Functions

```tep
fn between(value: i32, low: i32, high: i32) -> bool:
    return low <= value and value < high

fn announce(value: i32):
    if between(value, 0, 10):
        print("single digit")
```

Bindings for parameters are immutable. To mutate a by-value argument locally, move it into a `var`. To change the caller's value, take `&mut T`. Distinct functions in one namespace need distinct names.

```tep
fn greet(name: &str, greeting: &str = "Hello"):
    print(f"{greeting}, {name}!")

fn total(..values: i32) -> i32:
    var sum = 0
    for value in values:
        sum += value
    return sum

fn main():
    greet("Alex")
    greet("Alex", greeting="Welcome")
    print(total(12, 20, 10))
```

Direct tep calls accept positional arguments followed by named arguments.
A name selects one non-receiver parameter. Missing required arguments,
duplicate assignments and unknown names are errors. A final `..values: T`
packs any remaining positional values into an owned `Vec[T]`. This needs
allocation support and keeps the C variadic ABI separate. A function
pointer sees the complete signature including the Vec. Defaults and
parameter names are properties of the declaration, absent from the pointer.

Required parameters precede defaults. A default is a closed literal, signed
number, tuple or list of such values. Defaults are checked even when unused.
The same restriction applies to record defaults. Each omitted value is
constructed afresh in declaration order after all explicit arguments.
A caller can supply the second parameter first without changing evaluation
order. The compiler only reorders the final operands passed to the callee.
Trait requirements, const functions and foreign declarations exclude
defaults and typed rest parameters. Intrinsics and indirect calls use
positional arguments.

A function that omits its return type returns `()`. A bare `return` or falling off the end is valid there. Every reachable path of a value-returning function must return a compatible value or diverge. There is no implicit return of a final statement. A `while true` with no reachable `break` is treated as diverging. Recursive calls are ordinary calls with no guaranteed tail call optimization.

### Evaluation order

1. Evaluate the callee or receiver once.
2. Evaluate call arguments from left to right. Record fields follow the written order. Each move, borrow and failure takes effect immediately.
3. Invoke the selected function. On normal return, receive its result and end temporaries according to the [cleanup rules](ownership.md).
4. Binary operands evaluate left to right. `and` skips its right side if the left is false. `or` skips it if the left is true. Both return booleans.

For assignment evaluate the destination place, including bounds checks, once before the right side. Reserve it for the write. The right side may read the old value but cannot move it, hold a conflicting loan through the write or invalidate the destination. On success drop the old value if still initialized and install the new value. For `+=` and its relatives read the numeric value before evaluating the right side. A failing `?` on the right leaves the old value initialized until cleanup.

Method receivers acquire their loan before the arguments. The first draft deliberately rejects `v.push(v.len())` on `Vec[usize]`. Write `let n = v.len()` first. This avoids a second borrowing rule during method calls.

## Branches and loops

```tep
fn count_small(values: &[i32]) -> usize:
    var count: usize = 0
    for n in values:
        if *n < 0:
            continue
        if *n >= 100:
            break
        count += 1
    return count
```

This counts nonnegative values before the first value of 100 or more. `continue` advances the nearest loop. `break` leaves it. Both run ordinary scope cleanup. A `while` reevaluates its boolean condition before every iteration. An `if` or `if let` used as an expression requires an `else`. Each branch ends in a value of the common result type or diverges. Only the selected branch executes. Loops are statements. See [conditional patterns](data.md#sequences-and-conditional-binding).

```tep
fn category(age: u32) -> &str:
    return if age >= 18:
        "Adult"
    else:
        "Minor"
```

```tep
fn digit_count(value: u32) -> u32:
    var remaining = value
    var digits: u32 = 1
    while remaining >= 10:
        remaining /= 10
        digits += 1
    return digits
```

See [comprehensions](comprehensions.md) for inclusive ranges and positive steps. Ranges `start..end` require matching integer types. They advance by one while the current value is smaller than the exclusive end. Reversed ranges are empty. Iterating to the maximum representable endpoint must never increment beyond that endpoint.

## Iteration protocol

A `for` evaluates its source once, calls `IntoIterator.into_iter` on it and stores the resulting iterator in a hidden mutable local. Each iteration calls `next`, matches `Some(item)` or `None` and binds the irrefutable pattern. The first `None` ends the loop. Hidden names cannot collide with user names. Leaving the loop drops the iterator and any unconsumed elements it owns.

| Source | Item | State after the loop |
| --- | --- | --- |
| `0..n` for `n: usize` | `usize` | Bounds already evaluated |
| `values` for `Vec[T]` | `T` | Vector consumed |
| `&values` | `&T` | Vector still owned by caller |
| `&mut values` | `&mut T` | Changes persist |
| `text.chars()` | `char` | Text shared during traversal |
| `text.lines()` | `&str` | Views remain tied to the source |

An iterator returning mutable references must prove that simultaneously live results are disjoint. A borrowed collection cannot resize during traversal. A reference yielded by a normal iterator cannot borrow a temporary stack slot in `next`.

## Function pointers and closures

```tep
fn twice(x: i32) -> i32:
    return x * 2

fn apply(f: fn(i32) -> i32, x: i32) -> i32:
    return f(x)

fn main():
    print(apply(twice, 9))
    print(apply(|n| n + 1, 9))
```

Expected output is 18 followed by 10. The contextual pointer type supplies the closure parameter. A capturing closure has a unique compiler-generated type and contains its captured environment. Use a generic callable bound when captures are needed.

```tep
fn evaluate[F: Fn[i32, i32]](f: F, x: i32) -> i32:
    return f(x)

fn offset_by(base: i32) -> i32:
    return evaluate(|x| base + x, 4)
```

The initial callable interfaces `Fn[A, R]`, `FnMut[A, R]` and `FnOnce[A, R]` describe one argument and a result. A tuple can package multiple inputs. The literal syntax permits zero or multiple parameters in a matching function-pointer context. The thread library also recognizes a zero-argument callable with captures. A colon introduces a multiline closure. Its final expression supplies the result.

```tep
fn identity[T](x: T) -> T:
    return x

fn main():
    let id: fn(i32) -> i32 = identity
    let triple: fn(i32) -> i32 = |n|:
        let twice = n + n
        twice + n
    print(id(triple(3)))
```

- Reading a captured local normally takes a shared loan. Mutating it through a method requires an exclusive loan. Consuming it captures by value. Capture the whole binding in this draft.
- `move |x| ...` takes ownership of captures when the closure is created. A copied scalar becomes a snapshot. Moving a reference preserves its lifetime.
- The body determines call capability. Reading permits repeated shared calls, mutation requires a mutable callable and consuming a captured noncopyable value permits one call. Moving the environment into a closure does not itself restrict call count.
- Invocation never implicitly boxes the environment. A captured reference cannot escape its referent. The closure drops its remaining captures in first-use order.

## Entry point

A hosted executable defines one root `fn main()` with no parameters. Allowed results are unit, `i32`, or `Result[(), E]` where `E` implements `Display`. Unit and `Ok(())` indicate success. An integer supplies the program's requested status subject to host representation. An unhandled `Err` is printed to standard error and requests status 1. Arguments are accessed through `std.env`. Library targets require no entry point. See [freestanding startup](../systems/embedded.md) for targets without a host.

### Experimental iterator contracts

The prelude declares `Iterator` with `type Item` and
`next(&mut self) -> Option[Self.Item]`. A type that implements it can be
used directly as a loop source. An `IntoIterator` implementation supplies
`Item`, `Iter` and `into_iter(self) -> Self.Iter`. At a loop site the two
item types must agree. A source is evaluated once and moved into the loop.
Breaking drops its remaining state.

For the experimental fused subset, an immediate chain starting with
`into_iter()`, `iter()` or `iter_mut()` on a vector or array selects owned,
shared or exclusive traversal. The compiler constructs callbacks once, then
runs each stage in written order on demand. `filter` and `find` borrow the item
for a predicate. `map`, `any` and `all` pass the item by value. `fold` takes
an initial accumulator and a binary callback. `enumerate` pairs a zero-based
`usize` index with each item. `take` and `skip` take a `usize`. Only a terminal
operation or a loop drives a chain. An owned vector chain can also be stored locally as described below.

A custom source can also drive a chain through `into_iter()`. The
[counter example](../../examples/iterator.tep) takes just two values before
summing. The [sequence example](../../examples/chains.tep) uses both
borrowed traversal modes. [Zip and chain](../../examples/paired.tep) accept
two owned sequences of copyable items or two shared sequences as the first adapter. Zip stops at
the shorter length. Chain traverses the left sequence first. [Reductions](../../examples/reductions.tep) also demonstrates
filter_map, take_while, inspect, for_each, product, min, max, position and
reduce. Empty min, max, position and reduce results are None. Product
starts at one. A position counts items reaching that stage.

### Callable implementation limits

A [function value](../../examples/functions.tep) is a pointer to a safe,
tep function. A concrete pointer context can select a specialization of
a generic function with owned inputs and output. Imported functions and
functions requiring static inputs are excluded. [Expression closures](../../examples/closures.tep) use
contextual argument types where available. Some bodies need an explicit
function-pointer context or a named helper to resolve a method's receiver.
A [mutable capture](../../examples/capture.tep) requires a mutable binding
for repeated calls. Move captures that are only read permit repeated calls.
A noncapturing closure or a non-generic named function can return a
shared reference through a function pointer. The pointer type uses elided
lifetimes. All borrowed inputs must be direct shared references, and the
referents of the inputs and result cannot contain further references.

```tep
fn main():
    let pick: fn(bool, &i32, &i32) -> &i32 = |left, a, b|:
        if left:
            return a
        return b
    let x = 12
    let y = 34
    print(*pick(false, &x, &y))
```

This prints 34. Each indirect call retains the loans of **all** shared
inputs until the result's last use. A caller cannot mutate either candidate
while the result is live, even when a constant argument selects one.
A borrow of an owned parameter or local cannot escape the call. Borrowed
results from capturing closures and generic callable bounds, exclusive
results and some multi-level reborrows remain unsupported.

### Local lazy adapters (0.3 development)

An inferred immutable local may own a vector pipeline. Binding the pipeline
moves the input and evaluates each callback expression and count once,
left to right. Callback bodies run only when a loop or terminal consumes the
pipeline. Extending a stored pipeline moves it. Internally the binding owns
a private aggregate of its source and stage arguments, checked and dropped
like ordinary locals. The type is not nameable or usable across a function
boundary. The compiler lowers consumption to the same loop as an immediate
chain. For noncopyable vector elements a hidden cursor advances before each
callback. Early exit drops the unconsumed suffix in ascending order.

A zero-argument callable bound uses the result type alone, as in
`F: FnOnce[T]`. Calling it consumes a by-value capture when required.

The hosted entry point also accepts `fn main() -> Result[(), io.Error]`
with `import std.io`. This ordinary Result propagates through `?` and runs
normal local cleanup. The native entry wrapper exits with zero on success
and prints the OS error to standard error and returns one on failure. The
hosted operations themselves are outside the interpreter.
