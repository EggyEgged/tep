# File-local macros

[Handbook](../../README.md) · [Grammar](grammar.md) · [Derivation](derive.md)

Use a function for a computation. Use a template when the caller needs to
supply syntax, for example the name of a declaration. Run
`tep expand examples/metaprogramming/testing.tep` to see the resulting source.

```text
macro select(true, x: expr, y: expr) = x
macro select(false, x: expr, y: expr) = y

macro check_all(..condition: expr):
    let passed = condition
    assert(passed)

macro make_check(name: ident, T: type, expected: literal):
    fn name(value: T):
        assert(value == expected)

make_check!(answer, i32, 42)

fn main():
    let passed = 7
    check_all!(passed > 0, select!(true, passed == 7, false))
    answer(passed * 6)
```

## Expansion rules

Definitions are file-local and collected before parsing ordinary items.
A macro name occupies its own namespace. Invoke with `name!(...)`. An
expression rule uses `=`. An indented rule produces statements or
declarations and its invocation occupies a whole logical line.

* Parameters are syntax fragments. The parser validates each argument
  as an expression, identifier, type or single literal token. The ordinary
  checker validates the resulting program. A fragment need not have a
  particular runtime type until a use constrains it.
* An optional leading literal selects a rule. Use distinct selectors for
  every rule of that name. Numeric selectors compare token spellings.
  A rule without a selector cannot coexist with any other rule of that name.
* A final repeated parameter in a suite accepts zero or more arguments.
  Each one expands a fresh copy of the suite in order. Earlier parameters
  are shared syntax and may be evaluated multiple times. Expansion of
  zero copies must still leave a valid enclosing suite.
* Each expression substitution and expression result is grouped. Reusing
  a fragment repeats its evaluation. To perform work once, bind the value
  to a fresh local as in `check_all`. Unused fragments produce no runtime
  evaluation. Nested invocations expand before substitution.

A template's local names are fresh for every copy. A free variable in a
template cannot read an unrelated caller local. Pass a helper name explicitly
as an `ident` fragment if it should resolve at the call site. Member names
after a dot, primitive types, discard patterns and nested macro names keep
their spelling. Bare `assert` and `drop` in templates select core operations.
A name supplied deliberately as a fragment can introduce a caller-visible
binding or declaration.

## Diagnostics and limits

Expansion errors use E0111. Argument tokens retain their source positions.
Generated syntax points to the call. Expansion errors can also label the
definition. There are at most 128 rules per name, 32 expansion levels and
8 MiB of charged template and substitution tokens per file (spelling length
plus 64 per token). These are work limits, separate from the
[constant evaluator](constants.md). No template runs host code or opens files.

This subset excludes arbitrary token trees, nested repetition operators,
macro imports, and literal `self`, `unsafe`, `extern`, import or interpolated
string tokens in a template body. Template headers and delimiters are
checked when collected. Body syntax is checked when expanded. The expanded
program passes through ordinary privacy, capability, type and ownership
checks. Inspection prints fresh, source-spellable names and omits comments.
It runs before compiler-assisted derives and target selection.
