# Source and grammar

[Handbook](../../README.md) · [Types](types.md) · [Control flow](flow.md)

This chapter defines the proposed parser surface. Productions use EBNF. Quoted symbols are terminals, square brackets mean optional, braces mean repetition and a vertical bar separates alternatives. Uppercase names denote tokens. The grammar describes syntax before contextual checks such as visibility and assignability.

## Source units

A module is one UTF-8 file. Reject malformed UTF-8 and embedded NUL bytes in the source. Ignore a single leading byte order mark. Normalize CRLF to LF and reject isolated carriage returns. Preserve byte spans in the original file for diagnostics. A final line without a newline is accepted.

- Spaces separate tokens. Tabs outside literals and comments are errors. A `#` starts a comment through the end of the physical line. A contiguous group of `##` comments immediately before an item or field documents it.
- A logical line ends at an ungrouped newline. Within `()`, `[]` and `{}` ignore newlines, comments and indentation for layout. Backslash continuation and inline suites are absent.
- Ignore blank and comment-only lines for layout. At the first token of a logical line compare its leading space count to a stack initially containing zero. An increase pushes the new count and emits `INDENT`. A decrease pops and emits one `DEDENT` per level. The new count must match a remaining level.
- Only a grammar production expecting a suite accepts an indent. Every suite contains at least one item. Use `pass` for a statement block with no work. At EOF emit any pending `NL`, close indentation levels and emit `EOF`. Never synthesize a missing closing delimiter.
- Indentation widths need only be consistent within a suite. The formatter emits four spaces. A leading indentation at file scope is invalid.

```tep
if active:
    send(
        first,
        second,
    )
finish()
```

The normalized token tail is `")" NL DEDENT NAME "(" ")" NL EOF`. No newline is emitted after `first,`.

## Words and literals

Names begin with an ASCII letter or underscore and continue with ASCII letters, digits or underscores. Case matters. A lone underscore is a discard pattern. Names beginning with two underscores are reserved to the implementation. Unicode is available in text and comments. Broader identifier support is an open design question.

```text
and as async await break case const continue dyn elif else enum extern false fn
for if impl import in let match move mut or not pass pub return
self struct test trait true type unsafe var while
```

`self` is a receiver or an expression in an instance method. `Self` and `'static` have special meaning in type contexts. Primitive names and prelude entries are resolved as names, with primitive names protected against rebinding.

| Token | Examples | Rule |
| --- | --- | --- |
| Decimal integer | `0`, `002`, `1_024` | Leading zeroes stay decimal |
| Other integer | `0xff`, `0o77`, `0b1010` | Prefix selects base, at least one digit |
| Float | `0.25`, `3e8`, `2.0e-3` | Decimal, digits on both sides of a decimal point if present |
| Character | `'A'`, `'\n'`, `'λ'` | Exactly one Unicode scalar after decoding |
| Lifetime | `'a`, `'static` | Apostrophe and identifier with no closing quote |
| Text | `"tea"` | Immutable UTF-8 literal |
| Formatted text | `f"row {i}"` | Produces an owned `String` |

A digit separator must sit between digits in the same component. A sign is a separate operator except inside an exponent. Read `1..3` as integer, range, integer. Reject numeric suffixes and adjacent identifier characters. Prefer a complete character literal over a lifetime token.

Text and characters accept `\\`, `\"`, `\'`, `\n`, `\r`, `\t`, `\0` and `\u{hex}` with one to six hexadecimal digits denoting a scalar. Triple-quoted text permits physical newlines. A leading `r` disables escape decoding for ordinary or triple-quoted text. No implicit concatenation or normalization occurs.

Formatted text uses doubled braces for literal braces. A replacement field contains an expression such as `{a + b}`, `{word.len()}` or `{square(n)}`. Fields evaluate in textual order with ordinary borrow and move rules. A lone unmatched brace is an error. A top-level colon introduces a [format specification](../systems/text.md#raw-text-multiple-lines-and-interpolation). See [format_expr.tep](../../examples/format_expr.tep).

## Files and declarations

```text
file        = { use }, { item }, EOF ;
use         = { attribute }, [ "pub" ], "import", path, [ "as", NAME ], NL ;
path        = NAME, { ".", NAME } ;
attribute   = "@", NAME, [ "(", ( NAME | STRING | INTEGER ), { ",", NAME }, ")" ], NL ;
macro       = "macro", NAME, "(", [ selector, [ "," ] ], [ fragment, { ",", fragment } ],
              ")", ( "=", template, NL | ":", NL, INDENT, template, DEDENT ) ;
fragment    = [ ".." ], NAME, ":", ( "ident" | "expr" | "type" | "literal" ) ;
invocation  = NAME, "!", "(", [ fragment_values ], ")" ;
item        = { attribute }, [ "pub" ], ( constant | alias | record | sum | function
            | interface | foreign ) | implementation | test | assertion ;
constant    = "const", NAME, ":", ty, "=", expr, NL ;
assertion   = "const_assert", "(", expr, [ ",", STRING ], ")", NL ;
alias       = "type", NAME, params?, "=", ty, NL ;
record      = ( "struct", NAME, params? | "union", NAME ), ":", NL, INDENT, field, { field }, DEDENT
            | "opaque", "struct", NAME, NL ;
field       = { attribute }, [ "pub" ], NAME, ":", ty, [ ":", INTEGER ], [ "=", expr ], NL ;
sum         = "enum", NAME, params?, ":", NL, INDENT, armdecl, { armdecl }, DEDENT ;
armdecl     = NAME, [ "(", types, ")" | "=", INTEGER ], NL ;
function    = [ "const" | "unsafe" | "async" ], signature, suite ;
signature   = "fn", NAME, params?, "(", arguments?, ")", [ "->", ty ] ;
arguments   = parameter, { ",", parameter }, [ "," ] ;
parameter   = [ ".." ], NAME, ":", ty, [ "=", expr ] | [ "&", LIFE?, [ "mut" ] ], "self" ;
interface   = "trait", NAME, params?, ":", NL, INDENT, requirement,
              { requirement }, DEDENT ;
requirement = "type", NAME, [ "=", ty ], NL | signature, ( NL | suite ) ;
implementation = "impl", params?, ty, [ "for", ty ], ":", NL, INDENT,
                 ( member, { member } | "pass", NL ), DEDENT ;
member      = [ "pub" ], ( function | constant ) | "type", NAME, "=", ty, NL ;
foreign     = [ "unsafe" ], "extern", STRING, signature, ( NL | suite ) ;
test        = "test", STRING, suite ;
params      = "[", param, { ",", param }, [ "," ], "]" ;
param       = LIFE | NAME, [ ":", bound, { "+", bound } ] | "const", NAME, ":", "usize" ;
bound       = path, typeargs? | "'static" ;
```

The file production applies after [macro expansion](macros.md). Before expansion, a file can contain module-level macro definitions, with a literal selector and comma-separated fragment values at invocations. A selector needs a comma before the first fragment. A template consists of layout-balanced tokens. See [derive lists](derive.md) for the multi-name attribute and JSON field attributes. A final rest parameter has no default.

In the productions, `X?` is also shorthand for `[ X ]`. Literal question marks appear in quotes. A receiver is allowed only as the first parameter of a method. A bare `pass` implementation body is reserved for marker traits. Attributes are a restricted prefix to declarations, one per line. The initial forms are `@repr(C)`, `@repr(u8)`, `@repr(u16)`, `@repr(u32)`, `@repr(u64)`, `@link("name")`, `@export("symbol")` and `@non_exhaustive`. The words `union` and `opaque` are contextual in declarations. The 0.5 development build adds `@packed`, `@align(N)`, `@variadic` and [configuration attributes](constants.md#configuration). For a [freestanding target](../systems/embedded.md#target-and-platform-contracts), unsafe functions can use `@section(".name")` and `@interrupt("symbol")`. Confirm the signature and symbol requirements before installing an interrupt gate. A prefix precedes `pub`. Reject duplicate, unknown or inapplicable attributes. [Layout](../systems/memory.md) and [foreign functions](../systems/c-interop.md) define their use.

```text
ty          = path, typeargs? | "&", LIFE?, [ "mut" ], ty
            | "*", ( "const" | "mut" ), ty
            | "[", ty, [ ";", ( INTEGER | path ) ], "]"
            | "(", [ ty, ",", [ types ] ], ")"
            | "fn", "(", types?, ")", "->", ty
            | "dyn", bound | "!" ;
types       = ty, { ",", ty }, [ "," ] ;
typeargs    = "[", typearg, { ",", typearg }, [ "," ], "]" ;
typearg     = LIFE | ty | INTEGER | NAME, "=", ty ;
```

The 0.7 compiler accepts `const N: usize` on module functions, records, enums and type aliases. A `const fn` may have length parameters. Other generic parameters on such functions remain unsupported. Associated constants require a non-generic inherent impl in the defining module. See [constant evaluation and configuration](constants.md) for `@cfg`, `@cfg_not` and resource limits, and [reflection](reflection.md) for declaration queries.

A binding such as `Item=u8` names an associated type in a bound. Lifetime arguments come before types. In a value expression the array separator denotes repetition. A bare slice, `str` or `dyn` interface is unsized and needs indirection in value positions.

## Statements and patterns

```text
suite       = ":", NL, INDENT, statement, { statement }, DEDENT ;
statement   = simple, NL | branch | loop | choice | "unsafe", suite ;
simple      = ( "let" | "var" ), pattern, [ ":", ty ], "=", expr
            | expr, [ assign, expr ] | "return", expr?
            | "break" | "continue" | "pass" ;
assign      = "=" | "+=" | "-=" | "*=" | "/=" | "%="
            | "&=" | "|=" | "^=" | "<<=" | ">>=" ;
condition   = expr | "let", pattern, "=", expr, [ "if", expr ] ;
branch      = "if", condition, suite, { "elif", expr, suite }, [ "else", suite ] ;
loop        = "while", condition, suite | "for", pattern, "in", expr, suite ;
choice      = "match", expr, ":", NL, INDENT, case, { case }, DEDENT ;
case        = "case", pattern, [ "if", expr ], suite ;
pattern     = atompat, { "|", atompat } ;
atompat     = NAME, "@", atompat | "[", [ seqpat, { ",", seqpat }, [ "," ] ], "]"
            | literalpat, ( ".." | "..=" ), literalpat
            | "_" | path, [ "(", ( patterns | fields ), ")" ] | literalpat
            | "(", [ pattern, ",", patterns? ], ")" ;
seqpat      = pattern | ".." ;
patterns    = pattern, { ",", pattern }, [ "," ] ;
fields      = fieldpat, { ",", fieldpat }, [ ",", ".." ], [ "," ] ;
fieldpat    = NAME, "=", pattern ;
literalpat  = [ "-" ], INTEGER | CHAR | STRING | "true" | "false" ;
```

A single unqualified lowercase name binds. A qualified path or uppercase initial identifies a constructor or a constant. Named record patterns use the additional form `Type(field=pattern, other=pattern)`, optionally ending in `..` to ignore remaining fields. The parser distinguishes labels by looking for `=`. See [patterns](data.md).

## Expressions

```text
expr        = prefix, { binary, prefix }, [ "?", "?", expr ] ;
prefix      = { "await" | "-" | "not" | "~" | "*" | "&", [ "mut" ] }, postfix ;
postfix     = primary, { ".", ( NAME | INTEGER ) | "(", actuals?, ")"
            | "[", expr, "]" | "?" | ".", "?", NAME } ;
primary     = NAME | "self" | INTEGER | FLOAT | STRING | FORMAT | CHAR
            | "true" | "false" | "(", expressions?, ")"
            | ".", NAME | collection | closure | choice | branch ;
collection  = "[", [ expr, ";", ( INTEGER | path ) | expr, clauses | entries ], "]"
            | "{", [ expr, [ ":", expr ], clauses | entries ], "}" ;
entries     = entry, { ",", entry }, [ "," ] ;
entry       = "..", expr | expr, [ ":", expr ] ;
clauses     = "for", pattern, "in", expr, { "for", pattern, "in", expr | "if", expr } ;
actuals     = actual, { ",", actual }, [ "," ] ;
actual      = [ NAME, "=" | ".." ], expr ;
expressions = expr, { ",", expr }, [ "," ] ;
closure     = [ "move" ], "|", [ NAME, { ",", NAME } ], "|", ( expr | suite ) ;
```

Use maximal munch for punctuation, with nested prefix borrows spelled `& &x`. Postfix chains group left. A closure consumes its entire expression body up to a surrounding delimiter. Parenthesize a closure to call it immediately. Labels in actuals select record fields or direct call parameters. A final `..base` updates a record. Key-value entries require braces. See [collections](comprehensions.md). A value branch requires an else clause. A single parenthesized expression is grouped unless it has a trailing comma.

| Binding from tight to loose | Operators | Grouping |
| --- | --- | --- |
| Postfix | selection, call, index, `?` | left |
| Prefix | `-  not  ~  *  &  &mut` | right |
| Product | `*  /  %` | left |
| Sum | `+  -` | left |
| Shift | `<<  >>` | left |
| Bitwise AND, XOR, OR | `&` then `^` then `\|` | left, three levels |
| Range | `..`, `..=` | single |
| Comparison | `==  !=  <  <=  >  >=` | single |
| Boolean conjunction | `and` | left |
| Boolean disjunction | `or` | left |
| Option fallback | `??` | right |

`binary` denotes the infix rows. Comparisons and ranges cannot chain at their own level. Write `a < b and b < c`. Both endpoints are required. `not a == b` groups as `(not a) == b`. Prefer `a != b`. Assignment is a statement, so `if x = y:` is a syntax error.

## Value matches and async functions

A [match expression](../../examples/match_expr.tep) evaluates its subject once. Each reachable arm supplies a final expression of a common type or diverges, for example by returning from the function. Guard and exhaustiveness rules are the same as for statement matches.

`async fn f() -> T` declares the type produced on completion. The call returns a move-only future. The prefix `await` is valid in an async body and consumes its operand. Calls and member selection in `await worker.join()` belong to the operand. A trailing `?` propagates an error **after** awaiting. Use `(await f()).method()` for a method on the completed value. Async extern functions, unsafe async functions and async trait requirements are unsupported. See [async programming](../systems/async.md).

## Recovery examples

| Input | First diagnostic | Resume at |
| --- | --- | --- |
| `fn f()` followed by an indented line | Missing colon | Start of suite |
| Dedent to a new column | Inconsistent indentation | Nearest smaller enclosing level |
| `[x, y)` | Mismatched delimiter with opening span | Recovered close or statement boundary |
| `case Some(x)` outside a match | Unexpected case | Next sibling statement |
| `let x = 1__2` | Misplaced separator | End of numeric token |

Recovery produces a partial tree for editor use. A recovered tree containing errors can never produce an executable.
