# Ownership and borrowing

[Handbook](../../README.md) · [Data types](data.md) · [Raw memory](../systems/memory.md)

Safe tep tracks who is responsible for a value and which paths can access it. The intended model has no required garbage collector or reference counter. A heap allocation is one possible resource. Files, locks and device handles obey the same lifetime rules.

## Places, values and moves

A *place* denotes storage, such as a local, field, dereferenced reference or indexed element. Reading a place by value copies it if its type implements `Copy`. Otherwise the read moves the value, making the source unavailable until it is initialized again. Passing an argument, returning a value and placing a value into a container use this same rule.

```tep
let first = String.from("north")
let second = first
print(&second)
```

**Rejected continuation**

```tep
print(&first)
```

The heap bytes need not move physically. Ownership of the string has moved. Use `let second = &first` for another view, or `let second = first.clone()` for independent storage.

### Copy and clone

Integers, floats, characters, booleans, unit, shared references, raw pointers and function pointers are copyable. A tuple or array is copyable when every component is. Exclusive references, strings with owned storage, vectors, boxes and external handles are not copyable. Records and enums require explicit opt-in, subject to structural validation. A type with custom destruction cannot implement `Copy`.

`Copy` has no user code. `Clone.clone(&self) -> Self` is explicit and may allocate or share a reference-counted resource. Its concrete documentation must explain which. Assignment never calls `clone` automatically.

### Partial moves and control flow

```tep
struct Job:
    name: String
    priority: u8

fn take_name(job: Job) -> String:
    let title = job.name
    print(job.priority)
    return title
```

The untouched field is still readable. The whole `job` cannot be passed to another function after moving `job.name`. A mutable record becomes whole again after all missing fields are restored. Moving a field out of a type with a custom destructor is forbidden. Use a replacement operation to keep the parent valid.

A place is readable at a join only if initialized on every reachable incoming edge. Check loops to a fixed point, including `continue` edges. A path that returned contributes no state to later statements. A moved mutable local may be completely reassigned. An immutable local may never be initialized twice. Moving through a borrowed reference or out of an indexed collection is rejected. Use `take` on an option, `remove` on a vector or `mem.replace` with a replacement.

## Loans

| Access through an overlapping path | During shared loan | During exclusive loan |
| --- | --- | --- |
| Read or borrow shared | Allowed | Only through the exclusive reference or a valid reborrow |
| Write or borrow exclusively | Forbidden | Only through the exclusive reference or its exclusive reborrow |
| Move or destroy the owner | Forbidden | Forbidden |

`&place` borrows a live initialized place. `&mut place` requires write access. A mutable binding grants write access to its owned storage. An exclusive parameter `out: &mut T` grants access to `*out` even when `out` cannot be rebound.

The compiler calculates live ranges from possible future uses, including use by a destructor. A reference cannot outlive its origin even if the physical address would remain unchanged. Ending a loan requires no runtime instruction.

```tep
var names = [String.from("Ada")]
let first = &names[0]
print(first)
names.push(String.from("Lin"))
```

This works because the view is last used before the push. Moving `print(first)` below `push` is **rejected**. The push might relocate the elements. Spare capacity does not relax the rule.

### Disjoint places

Different direct fields of a record are disjoint. A field overlaps the whole record. In the first checker all indices into a sequence conservatively overlap, even two different constants. Use a library operation that proves the split once.

```tep
fn clear_ends(data: &mut [u8]):
    if data.len() < 2:
        return
    let (left, right) = data.split_at_mut(1)
    left[0] = 0
    right[right.len() - 1] = 0
```

`split_at_mut(n)` checks `n <= len` and produces disjoint views of the prefix and suffix. Neither view may be used to resize the original allocation. A second borrow through the original owner must wait for both views to expire.

### Reborrowing

```tep
fn add_one(value: &mut i32):
    *value += 1

fn add_two(value: &mut i32):
    add_one(value)
    add_one(value)
```

Passing an exclusive reference to an expected exclusive parameter inserts a fresh shorter borrow of its referent. The parent is suspended while the child is active. A shared reborrow permits reads but suspends writes. Binding `let other = value` with no expected reference type moves the exclusive reference itself.

## Lifetimes in signatures

Lifetime names describe relationships checked at compile time. They do not extend the lifetime of any object or prescribe how long a caller must keep an unused reference.

```tep
fn choose['a](left: &'a str, right: &'a str, use_left: bool) -> &'a str:
    if use_left:
        return left
    return right
```

Both inputs must be valid for the chosen region. The result can be used only within their overlap. If the signature connects the result to just one input, returning the other is an error even if a particular caller keeps both alive.

### Elision rules

1. Each omitted lifetime in an input reference introduces a distinct parameter.
2. An omitted result lifetime in a method with a borrowed receiver is tied to that receiver.
3. Otherwise, exactly one input lifetime supplies all omitted output lifetimes. With no input lifetime, omitted outputs require `'static`.
4. More than one candidate without a receiver requires an explicit relationship. Borrowed fields in a named type always declare their lifetime explicitly.

```tep
struct Token['src]:
    text: &'src str
    offset: usize

fn start['src](text: &'src str) -> Token['src]:
    return Token(text=text, offset=0)
```

`'static` means a reference may be used throughout program execution. String literals qualify. An owned type satisfying a static requirement can still be dropped early. It simply contains no shorter external borrow.

**Rejected**

```tep
fn dangling() -> &str:
    let local = String.from("temporary")
    return &local
```

Return `String` by value or borrow storage supplied by the caller. Local reference annotations cannot make this program sound.

Shared references may shorten their lifetime and preserve safe subtyping of their referent. Exclusive references may shorten their loan but are invariant in their referent type. This prevents storing a short-lived view into a slot whose owner expects a longer lifetime. Begin with invariant user-defined generic parameters until the compiler can prove a safer, more flexible rule.

## Destruction

When a value owning resources ceases to be live by scope rules, its destructor runs exactly once on ordinary control-flow paths unless the value was transferred or intentionally leaked. Ending a borrow early does not move the owner's destruction earlier.

| Event | Cleanup |
| --- | --- |
| End of a statement | Unretained temporaries in reverse creation order |
| End of a block | Initialized locals in reverse declaration order |
| `return` or failing `?` | Secure outgoing value, then leave crossed scopes from inside out |
| `break` or `continue` | Destroy locals from the exited iteration and crossed scopes |
| Assignment | Drop the previous initialized value immediately before installation |
| Record or tuple destruction | Run custom destructor, then remaining fields in declaration order |
| Array or vector destruction | Initialized elements in increasing index order, then owned storage |
| Enum destruction | Only the active payload, in declaration order |

Temporaries borrowed directly in a local initializer such as `let view = &String.from("ok")` live to the end of that binding's block. This extension applies only to a direct borrow of the temporary in the initializer, never through a call. A reference returned by `identity(&String.from("x"))` cannot be kept past that statement. Prefer naming the owner.

```tep
impl Drop for Session:
    fn drop(&mut self):
        self.release()
```

Here `Session.release` must be infallible. Calling `drop` as a method is forbidden. `drop(value)` is a prelude function that consumes and destroys a value early. A destructor may observe borrowed fields, so their referents must remain valid until it runs. Use an explicit `close` returning `Result` for a resource whose final write can fail.

Panic aborts, process termination, leaked storage and reference cycles can skip cleanup. Safe abstractions must remain memory-safe if destruction never occurs. They cannot rely solely on a destructor to revoke access held by another execution context. See [scoped threads](../systems/concurrency.md) for a relevant example.

## Experimental implementation

[Splitting a vector](../../examples/split.tep) works for exclusive slices,
vectors and fixed arrays. The pivot may equal zero or the length. Larger
indices panic. The returned pair has two independent permissions. The
ordinary indexing rule still treats all indices as potentially overlapping.

[Two input lifetimes](../../examples/regions.tep) and
[swapping borrowed fields](../../examples/borrowed_generics.tep) demonstrate
the supported projection rules. Direct reference fields can have different
named lifetimes. Reading a field from an owned aggregate projects its stored
origins. A shared reference loaded indirectly can live at most as long as
the outer loan. The checker tracks which direct field paths remain live and unions
the sets at control-flow joins. Using an entire record, an indirect access,
an indexed container or a destructor can keep multiple sibling loans live.
[Nested lifetime records](../../examples/nested_regions.tep) show how
names on a nested field map back to the containing record. A borrowed
reference reached via a shared reference cannot outlive that outer loan.
A shared outer reference prevents writing through an inner exclusive
reference even when both references have static lifetime. Reborrowing
an exclusive static input suspends conflicting accesses through that input.
Other nested exclusive dereferences remain restricted.

Consuming an owned vector moves each noncopyable element once. The
cursor advances before executing the loop body. Early exit drops the
unconsumed suffix in increasing index order, then frees the original
allocation. See the [cleanup example](../../examples/cursor.tep).

A local vector may hold references through literals and direct pushes.
These loans conservatively accumulate until the owner stops being used.
The implementation rejects reference insertion through an external vector,
reference-bearing replacement through indirection, generic exclusive reference
arguments, and several nested lifetime combinations. See the
[open safety work](../../PROGRESS.md#remaining-limitations) before
relying on this experimental checker.

## Threads and suspension

Moving a closure transfers its captured values, including the obligations of
any references it contains. An owned worker requires transferable captures
and a transferable result with no short-lived borrows. A [scoped worker](../systems/concurrency.md)
can borrow from outside its scope. Its handle preserves those loans and
joins on drop. For a helper taking `&thread.Scope` and directly returning
`thread.ScopedJoinHandle[T]`, fully elided input lifetimes are tied together.
This keeps all borrowed inputs live until the handle is joined or destroyed.
Explicit lifetime declarations retain the usual signature rules.

Calling an async function stores its arguments before the first poll.
A future that borrows an owner keeps the loan live while the future can
still use it, even if the eventual result is an integer. Await or drop the
future before destroying that owner. A borrowed result can extend the loan
further. The [async guide](../systems/async.md) explains frame stability,
spawn restrictions and cancellation.

## Generic destruction in 0.7

```tep
struct Tracked[T]:
    value: T
    tag: i32

impl[T] Drop for Tracked[T]:
    fn drop(&mut self):
        print(self.tag)
```

The destructor must cover every instance with the receiver's type
parameters in order and no extra bounds. Each concrete owner uses its
specialized destructor before automatic field cleanup. Partial moves and
record updates on a type with a destructor remain forbidden. Lifetime
parameters and borrowed generic arguments to such destructors are outside
this subset. Generic Copy is separate and requires copyable fields and a
Copy bound on every parameter. See [derivation](derive.md).
