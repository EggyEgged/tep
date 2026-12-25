# Diagnostics and style

[Handbook](../../README.md) · [Builds](cli.md) · [Ownership](../reference/ownership.md)

A good diagnostic answers three questions. What failed here? Which earlier choice caused it? What change preserves the programmer's intention? The proposed codes below form a starting catalog for tests and editor integration.

## Diagnosing generated code

Run `tep expand source.tep` to inspect [file-local macros](../reference/macros.md).
Look at the call span for generated syntax and the argument span for a
malformed fragment. A repeated parameter may duplicate a move, so give a
noncopyable value a single owner before repeating an operation.

For a [derive](../reference/derive.md), distinguish an invalid attribute
from a type error in a generated operation. The latter follows ordinary
trait resolution. For instance a field without Hash prevents a structural
Hash implementation. For a [reflection query](../reference/reflection.md),
check that the name denotes a visible declaration and that signature
resolution is complete before requesting methods. Type and evaluation
errors use E0301. An inaccessible field can produce E0210.

For a comprehension, check the iterator's item type before annotating the
result. Iterating a borrowed vector yields references. To copy integer
elements, dereference each one explicitly. Collecting references keeps
the source borrowed even after the loops finish.

## Examples

### A value was moved

```text
error[E0401] use of moved value 'name'
  --> src/main.tep:4:12
 2 |     let name = String.from("east")
 3 |     let saved = name
   |                 ---- ownership moved to 'saved'
 4 |     print(&name)
   |            ^^^^ 'name' is no longer initialized
 help: print the new owner with 'print(&saved)'
 note: if both names need independent storage, use 'name.clone()'
```

Lead with the repair that uses the existing owner. A clone can allocate, so it must never be an automatic fix.

### An active borrow would be invalidated

```text
error[E0410] cannot change 'rows' while a row is borrowed
  --> src/main.tep:5:5
 4 |     let first = &rows[0]
   |                 -------- shared borrow starts here
 5 |     rows.push(next)
   |     ^^^^^^^^^^^^^^^ the vector may relocate its elements
 6 |     print(first)
   |           ----- borrow is still needed here
 help: finish using 'first' before pushing, if the output order permits
```

Highlight the later use. Without it, the user cannot see why the loan remains active. An editor must not reorder statements that may have observable effects.

### A match is incomplete

```text
error[E0320] missing case 'None'
  --> src/main.tep:7:5
 7 |     match find_port(text):
   |     ^^^^^ this value has type Option[u16]
 8 |         case Some(port):
 9 |             print(port)
 help: add 'case None:' and decide how to handle a missing port
```

Generate a witness from actual uncovered shapes. Suggest a specific variant before a wildcard. A scaffold may include a placeholder, but cannot silently choose the application's failure policy.

## Initial catalog

| Code | Meaning | Primary evidence |
| --- | --- | --- |
| E0001 | Invalid source encoding | Invalid byte range |
| E0101 | Inconsistent indentation | Actual and expected columns |
| E0102 | Missing delimiter or colon | Opening token, insertion position |
| E0103 | Invalid expression or pattern syntax | Check interpolation specifiers, collection separators and rest positions |
| E0110 | Derivation failed | Check the requested traits, shape, rename list and field attributes |
| E0111 | Macro expansion failed | Check the selector, fragment kinds, repetition and expansion limits |
| E0201 | Unresolved name | Scope, closest visible names |
| E0210 | Inaccessible item | Definition and access path |
| E0301 | Type or constant evaluation error | Expected and actual types, or invalid operation and constant call sites |
| E0309 | Layout dependency | A cyclic or excessively deep chain of array lengths and layouts |
| E0302 | Ambiguous inference | Smallest binding needing annotation |
| E0310 | Missing return | Reachable path to end |
| E0320 | Nonexhaustive match | Missing pattern witness |
| E0321 | Unreachable case | Earlier covering pattern |
| E0330 | Discarded result | Result origin and handling choices |
| E0331 | Incompatible propagation | Operand type and enclosing return type |
| E0401 | Use after move | Move and later read |
| E0402 | Write to immutable place | Binding and attempted write |
| E0410 | Conflicting loans | Start, conflict, future use |
| E0411 | Borrow escapes owner | Origin, escape and end of storage |
| E0501 | Unsatisfied trait requirement | Shortest failed obligation chain |
| E0502 | Overlapping implementations | Both declarations and potential common type |
| E0601 | Unsafe operation outside block | Operation and required proof |
| E0610 | Invalid layout or unsupported ABI type | Declaration, parameter or nested field path |
| E0611 | Invalid platform declaration | Target, section or interrupt signature |
| E0620 | Invalid systems intrinsic | Assembly constraints, operand types or pointer permissions |
| E0621 | Invalid vector operation | Lane type, width or shuffle indices |
| E0701 | Unavailable runtime facility | Requested module and active layer |
| P0101 | Dependency conflict | Conflicting paths and ranges |
| P0102 | Locked graph would change | First incompatible request |

The first letter distinguishes source errors and package failures. Warnings use `W`. Retire codes without recycling them for unrelated meanings. Normalize diagnostics in tests by stable code, source range and structured notes. Human wording can improve without invalidating every test.

## Machine output

```json
{
  "schema": 1,
  "event": "diagnostic",
  "severity": "error",
  "code": "E0401",
  "message": "use of moved value 'name'",
  "primary": {"file": "src/main.tep", "start": 78, "end": 82},
  "labels": [],
  "fixes": []
}
```

Positions are zero-based UTF-8 byte offsets with an exclusive end in the original file. Human line and column numbers start at one. The editor adapter converts byte offsets to the negotiated editor encoding. Each fix contains a list of edits, a source revision and an applicability rating. Apply automatically only when the change is mechanically unambiguous and preserves intended behavior.

Suppress downstream type errors caused by a known parse failure. Continue analyzing unrelated modules. Bound repeated diagnostics in generated generic obligations and print the shortest cycle. Compiler failures have a separate status and should request a reduced reproduction.

## Formatter

- Four spaces per block, spaces around infix operators and one space after commas. Keep `&mut T` together. No spaces around record field labels such as `Point(x=1, y=2)`.
- Use a target line width of 96 columns. Break long argument lists inside delimiters, one element per line with a trailing comma and an aligned closing delimiter.
- Preserve comments, literal contents, documentation blocks and meaningful grouping. Never reorder expressions, declarations with associated comments or side-effecting initializers.
- Separate top-level definitions with a blank line. Group imports by library, dependency and local origin. Sorting within groups is an explicit organize-imports operation.
- Require idempotence and parse equivalence. Refuse to overwrite files containing unrecoverable syntax errors. `fmt --check` reports differences without writing.

## Naming and lint policy

Use `snake_case` for modules, functions, variables and fields, `UpperCamelCase` for types, traits and variants, and `UPPER_SNAKE_CASE` for constants. Prefer verbs for actions and clear units for values such as `timeout_ms`. Document a lifetime relationship when a returned borrow depends on more than one argument.

Default warnings include unused imports, unnecessary mutability, accidental shadowing, ignored options, explicit discarded results, detached threads, needless cloning and unreachable statements. Public library checks additionally flag undocumented unsafe requirements, missing panic documentation and public types from undeclared dependencies. Correctness errors cannot be disabled through lint configuration.

## Additional checked diagnostics

| Code | Cause | Typical repair |
| --- | --- | --- |
| E0303 | A value cannot be called or converted to a safe function pointer | Supply a matching safe function or use a callable bound |
| E0401 | A moved owner or consuming closure is used again | Borrow the capture or transfer a new owner |
| E0410 | A live loan conflicts with an access | Finish the earlier use, or use disjoint fields or a checked split |
| E0411 | A borrow cannot meet its declared lifetime | Tie the result to the correct input or return an owner |
| E0501 | A trait requirement, associated equality or specialization limit fails | Check the declared bounds and recursive type growth |
| E0502 | Two implementation heads overlap | Keep a single implementation per supported head |
| E0503 | Multiple traits provide the selected method | Use an explicit trait call |
| E0504 | A trait member needs a concrete receiver | Use a generic parameter or an object-compatible interface |
| E0801 | Checked MIR execution encountered a fault or exceeded its budget | Inspect the reported use, permission and cleanup paths |

Use `tep check file.tep --message-format json` to retain the code, primary
byte span, labels and repair text. A future-use label is one witness in the
control-flow graph. It need not identify the chronologically last use.
In 0.3.0-dev.2, `tep_frontend` also renders dynamic line-number gutters,
grouped labels, multiline spans, and closest-name suggestions, and
`tep lint --missing-docs` checks public declarations and methods across the
target file.
