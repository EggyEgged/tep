# Learning tep by building a weather station

[Handbook](../../README.md) · [Quick reference](quick-reference.md) · [Moving from another language](migration.md)

The station accepts a temperature, prints a reading, and eventually shares
its conversion code with another application. Each chapter adds a reason
to learn one language feature. The examples use whole degrees. A small
integer is convenient for a classroom exercise, but it loses fractional
readings. Keep that constraint visible when you design your own API.

## 1. Start with a working program

Follow the [installation guide](../tools/install.md) and run `tep doctor`.
Use a Linux x86-64 host for the complete course. For the first four
chapters you can also paste individual programs into `tep playground --open`
after installing the playground component.

```sh
tep new station
cd station
tep run
tep test
```

A package has a manifest named `tep.toml`. A program starts at `main`
in `src/main.tep`. Replace that file with each complete example below.
Run `tep fmt`, then `tep check` to catch problems early. Run `tep run`
to build and execute your program. Keep the project directory for later.

```tep
fn main():
    let celsius = 20
    let fahrenheit = celsius * 9 / 5 + 32
    print(f"{celsius} C / {fahrenheit} F")
```

You should see `20 C / 68 F`. Indentation tells the compiler which
statements belong to the function. `let` gives a value a name. The
compiler infers an integer type. The braces in the formatted string
insert each value. Try changing the first binding to `-40`, then to
`1`. Why does the second answer end in 33 instead of 33.8?

**Exercise** · Change the input to a quoted string. Find the first error
with [the diagnostic guide](../tools/diagnostics.md). Restore the integer
and try the smaller expressions at the `tep repl` prompt. See also
[First program](first-program.md) and [Numbers](../systems/numerics.md).

## 2. Give the arithmetic a name and test it

```tep
fn fahrenheit(celsius: i32) -> i32:
    return celsius * 9 / 5 + 32

fn main():
    for c in [-40, 0, 20, 100]:
        print(f"{c} C / {fahrenheit(c)} F")

test "where the scales meet":
    assert(fahrenheit(-40) == -40)

test "freezing":
    assert(fahrenheit(0) == 32)
```

An `i32` is a signed 32-bit integer. The arrow introduces the result
type. Each loop iteration calls the function with a new value. Test
blocks run under `tep test`, separately from `main`. Use `tep test
--filter freezing` while working on the second example.

**Exercise** · Add a test for boiling water. Change the expression to
divide by five first. Find the smallest positive input where the answers
disagree. You have found an order-of-operations regression. Turn it into
a test before restoring the formula. For external inputs, check the
sensor range before multiplying. Read [types](../reference/types.md)
and [control flow](../reference/flow.md).

## 3. Handle missing readings

A sensor can be offline. Returning zero would make a broken sensor
look like freezing weather. Use `Option` to carry the distinction.

```tep
fn first_warm(samples: &[i32]) -> Option[i32]:
    for sample in samples:
        if *sample >= 20:
            return Some(*sample)
    return None

fn main():
    let measurements = [9, 23, 21]
    match first_warm(&measurements):
        case Some(n):
            print(f"First warm reading was {n} C")
        case None:
            print("No warm readings")
```

`&measurements` lends access to the array. A slice, written `&[i32]`,
can view different lengths without copying the samples. Each `sample`
is a reference. The star reads the integer behind it. `match` covers
both possible results. Use `Result` when a caller needs a reason for
failure, such as a bad line number in a data file.

**Exercise** · Change the input to `[19, 18]`. Then remove the second
case and inspect the error. Restore it and add a threshold parameter.
Read [data and patterns](../reference/data.md) and [error handling](../reference/errors.md).

## 4. Own a label, borrow its text

```tep
struct Reading:
    label: String
    celsius: i32

fn show(item: &Reading):
    print(f"{item.label.as_str()} recorded {item.celsius} C")

fn main():
    let entry = Reading(label=String.from("Roof"), celsius=20)
    show(&entry)
    let latest = entry
    show(&latest)
```

The record owns the text storage. A shared borrow lets `show` inspect
it twice. Assigning the record to `latest` moves responsibility for
the storage. Try adding `show(&entry)` at the bottom. The old name no
longer permits access. Pass a reference when two functions only need to
read. The [warmest reading example](../../examples/readings.tep) shows
how to choose a reference from two possible inputs. Use a mutable binding and an exclusive reference for in-place edits.

**Exercise** · Make the label a parameter to a constructor. Decide who
owns the string when that function returns. Explore [ownership and
lifetimes](../reference/ownership.md), [text](../systems/text.md), and
[collections](../systems/collections.md).

## 5. Build a report from a collection

```tep
fn main():
    var samples: Vec[i32] = []
    samples.push(18)
    samples.push(24)
    samples.push(21)
    var warm = 0
    for n in &samples:
        if *n >= 20:
            warm += 1
    print(f"{warm} warm readings")
```

A vector owns a sequence that can grow. Here `var` allows pushing new
samples. Reading through a shared reference keeps the vector available
after the loop. The result is two warm readings. When adding an input
file, keep the counting function independent of the file reader. You can
test it with small arrays and handle operating system errors at the edge.

**Project** · Follow [Build a report tool](report.md) and compare it to
the [scores package](../../examples/scores). Replace the score threshold
with a temperature threshold. Report how many lines were invalid. Look
at [hosted I/O](../systems/hosted.md), [comprehensions](../reference/comprehensions.md)
and [streaming JSON](../systems/structured.md) for the next iteration.

## 6. Share the conversion function

From the parent directory run `tep new temperatures --lib`. Put the
conversion function in `temperatures/src/lib.tep`, prefix its definition
with `pub`, and move its tests beside it. In `station` run
`tep add temperatures --path ../temperatures`. Import `temperatures` at
the top of the program and call `temperatures.fahrenheit(20)`.
Run `tep tree`, then `tep run --frozen`. Commit the manifest and lockfile
together when you want collaborators to build the same graph.

Add a documentation comment on lines starting with `##`. Embed a
fenced tep example as in the [working library](../../examples/ecosystem/temperatures/src/lib.tep).
Run `tep test --doc` in that library and browse `tep doc --serve --open`.
When two sensors provide the same operation in different ways, consider
a [trait](../reference/traits.md). Keep the functions concrete while
there is only one implementation.

**Project** · Make a local registry using the [package guide](../tools/packages.md).
Add a second library that formats a reading and consumes the first one.
Compare your graph with [the completed station](../../examples/ecosystem/README.md).
Try `tep vendor` and rebuild offline. Keep tokens out of the project.

## 7. Debug a bad result

Use the [editor guide](../tools/editor.md) to open the project. Set a
breakpoint on the return line in the conversion function. Run the station
through **tep: Start Debugging**. Inspect the input in Variables. Step out
and examine the caller. At a terminal use `tep debug` and GDB's
`break lib.tep:LINE`, `run`, `info args`, `next` and `bt`. Substitute
the actual line number. [Debugging](../tools/debugger.md) covers symbols
and the difference between the source and optimized machine code.

**Exercise** · Introduce the division bug from chapter 2. Check whether
the input or the computation is wrong before editing. Add cases for a
negative input and the boundary. Use `tep test --watch` and save the fix.
Read about [fixtures, snapshots, coverage and benchmarks](../tools/ecosystem.md).

## 8. Work concurrently

```tep
import std.thread

fn main():
    let sample = 20
    let worker = thread.spawn(move || sample * 9 / 5 + 32).expect("spawn")
    print(worker.join())
```

`move` transfers captures into the closure. The worker can outlive the
call to `spawn`. `join` waits for the answer, 68. For an integer
conversion the overhead dominates. Use threads to divide substantial
independent work. For waiting on many I/O operations consider a future.

```tep
import std.task

async fn reading() -> i32:
    return 20

async fn main():
    let token = task.CancellationToken.new()
    let result = await task.cancellable(token.child(), reading())
    print(result.expect("reading"))
```

An async function returns work that can be polled. `await` suspends the
caller while that work is pending. Cancellation here drops the outstanding
future. It cannot undo a write that has already reached a file.

**Project** · Start with `tep new weather_api --template rest`. Change
the status response to show a fixed reading. Add the shared library.
What should a client see when the reading is unavailable? Follow
[threads](../systems/concurrency.md), [async](../systems/async.md) and
[networking](../systems/networking.md). Use the [cancellation test](../../tests/concurrency/cancellable.tep)
to see why cleanup matters.

## 9. Plan for a fixed budget

```tep
import std.memory

fn main():
    let block = memory.ByteVec.new(2, 1).expect("storage")
    var queue = memory.ByteDeque.from_storage(block)
    assert(queue.push_back(20))
    assert(queue.push_back(21))
    assert(not queue.push_back(22))
    print(queue.pop_front().expect("first"))
```

The queue takes ownership of a block with room for two bytes. Inserting
a third fails explicitly. Here the block is allocated once. Decide whether
to discard the newest reading or evict the oldest. A byte cannot hold
negative temperatures directly. Define the units and range before designing
a packet. Read about [memory](../systems/memory.md), [allocators](../systems/allocators.md),
and [layout](../systems/layout.md).

**Project** · Export the conversion through `tep new thermometer --template
native`. Adapt the generated C header and call it from C following the
[interoperability guide](../systems/c-interop.md). Use a fixed-width type
at the boundary. For a device, start with the [embedded guide](../systems/embedded.md).
A core-only image needs static storage or an explicit allocator. Check the
[target guide](../tools/cross-compilation.md) before selecting a runtime.

## 10. Move checks to compile time

```tep
const fn to_f(c: i32) -> i32:
    return c * 9 / 5 + 32

const FREEZING: i32 = to_f(0)

fn main():
    print(FREEZING)
```

A constant function can compute an answer while the compiler checks the
program. Keep the inputs small and deterministic. When the repetition
is in the syntax itself, a macro can help. Inspect
`tep expand examples/metaprogramming/testing.tep` from the repository
root. Compare the template's argument with the generated expression.
Passing a call twice can perform the work twice.

**Exercise** · Use the [two-file macro tutorial](../reference/macros.md)
to share a check between modules. Make an argument the wrong type and
locate the call and definition in the diagnostic. Explore [constants](../reference/constants.md),
[reflection](../reference/reflection.md), and [derive](../reference/derive.md)
before adding custom code generation.

## Final project

Deliver the station to another local directory. Include a README with
units and error behavior. Check a clean build, a failed input, a passing
test, a documentation example and a frozen build using vendored sources.
Measure startup with `tep bench`. Record the command, profile, sample count
and machine. Add a browser display using the [WebAssembly guide](../systems/webassembly.md).
Keep the browser interface independent of host file paths. Use the
[delivery walkthrough](../tools/ecosystem.md#reproduce-a-local-delivery)
to compare your result against the automated demonstration.
