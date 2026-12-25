# First program

[Handbook](../../README.md) · Next · [Build a report tool](report.md)

This walkthrough describes the proposed language. See the [build instructions](../../README.md#build-and-run) and [implementation status](../../PROGRESS.md) for the current compiler subset.

## Run one file

Imagine a file called `hello.tep` containing just this function.

```tep
fn main():
    print("hello, tep")
```

```console
$ tep run hello.tep
hello, tep
```

`fn` introduces a function. The colon starts an indented block. Use four spaces per level and a new line for each statement. A program starts at `main`. A source file can contain definitions in any order, so helpers may go below the entry point.

`print` writes one value and a newline. A double-quoted literal refers to immutable UTF-8 text stored with the program. Nothing here needs a package file or imports.

## Name values

```tep
fn main():
    let price = 12
    var quantity = 2
    quantity += 1
    let total = price * quantity
    print(f"{quantity} books cost {total}")
```

Expected line · `3 books cost 36`.

Use `let` unless the value will change. `var` permits changes without changing the type. The compiler infers `i32` for these small, unconstrained integers. Both bindings are statically typed. The `f` prefix constructs an owned string from literal text and formatted values. That formatting may allocate.

Try changing `quantity` to `let`. The error should point at `+=` and suggest changing the declaration. Try assigning `"three"` to the mutable quantity. The compiler should report a type mismatch even though reassignment is permitted.

## Make a decision

```tep
fn describe(n: i32) -> &str:
    if n < 0:
        return "below"
    elif n == 0:
        return "zero"
    else:
        return "above"

fn main():
    for n in -2..3:
        print(describe(n))
```

The range includes `-2` and excludes `3`. The function prints two lines saying `below`, one saying `zero` and two saying `above`. Conditions take `bool`. There is no special false value for zero or empty text.

`&str` means a view of text. With no borrowed inputs, this signature requires a result that can live for the whole program. String literals satisfy that requirement. Returning a view of text constructed inside `describe` would fail.

## Process a list without copying it

```tep
fn total(values: &[i32]) -> i64:
    var sum: i64 = 0
    for value in values:
        sum += i64.from(*value)
    return sum

fn main():
    var scores = [12, 18, 30]
    scores.push(10)
    print(total(&scores))
    print(scores.len())
```

The two lines are `70` and `4`. The literal creates a growable `Vec[i32]`. `&scores` lends the elements as a slice for this call. The loop receives a reference to each element, and `*value` reads the small integer. `i64.from` widens it before addition. A long enough sequence can still overflow, which causes a checked panic.

The function can also read an array with a fixed size. Replace the first two lines inside `main` with `let scores: [i32; 4] = [12, 18, 30, 10]`. Everything after them works the same way.

## Give a function permission to change something

```tep
fn clamp_high(values: &mut [i32], limit: i32):
    for value in values:
        if *value > limit:
            *value = limit

fn main():
    var scores = [12, 105, 74]
    clamp_high(&mut scores, 100)
    print(scores[1])
```

The new value is `100`. `&mut` grants exclusive access. While that access is in use, another path cannot read the same elements. The permission ends after the call because no reference leaves the function.

## Represent absence

```tep
fn first_positive(values: &[i32]) -> Option[i32]:
    for value in values:
        if *value > 0:
            return Some(*value)
    return None

fn main():
    let measurements = [-4, 0, 2]
    match first_positive(&measurements):
        case Some(value):
            print(value)
        case None:
            print("no positive values")
```

The answer is `2`. Try passing an empty list with type `Vec[i32]`. The second branch handles it. Remove the second branch and the compiler should identify the missing `None` case.

## Five small exercises

| Change | Check your result |
| --- | --- |
| Print the integers 1 through 5 | `for n in 1..6:` visits five values |
| Limit the scores to 50 | The final two entries become 50 |
| Read an element at an uncertain index | Match `scores.get(i)` and dereference the `Some` payload |
| Keep two independently editable lists | Clone explicitly, then mutate one and compare lengths |
| Return the index of the first positive score | Use `0..values.len()` and return `Option[usize]` |

Continue with the [report tool](report.md) for a complete multi-function example. The [ownership chapter](../reference/ownership.md) explains why a borrowed list can be used again.

## Build a filtered list

```tep
fn readings(limit: i32 = 5) -> Vec[i32]:
    return [n * n for n in 1..=limit if n % 2 == 0]

fn main():
    let squares = readings(limit=6)
    if let [first, .., last] = &squares:
        print(f"first {*first}, last {*last}")
```

The upper bound is inclusive. The loop visits 1 through 6, keeps even
numbers and stores 4, 16 and 36 in a new vector. The pattern borrows the
first and last entries when there are at least two. You should see
`first 4, last 36`. Replace `readings(limit=6)` with `readings()` to use
the default. Now the last entry is 16. Try the
[measurement analysis](../../examples/metaprogramming/analysis.tep) next.
