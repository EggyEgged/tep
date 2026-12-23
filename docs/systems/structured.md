# JSON and CSV in 0.3.0-dev.1

Both experimental std modules run in tep and use allocation. Their parsers
borrow the input for the call and return owned data. Malformed syntax produces
a Result error. Allocation failure in infallible container methods can panic.

## std.json

`json.parse(text: &str) -> Result[json.Value, json.Error]` accepts null,
booleans, strings, finite decimal numbers, arrays and objects. The parser
checks numeric grammar before f64 conversion. Valid Unicode surrogate pairs
are combined. Invalid escapes, unpaired surrogates, unescaped control bytes
and trailing input fail. Error fields are message, line and column. Positions
start at one, count Unicode scalars and advance lines on LF. Limits are 4 MiB
of input, 100,000 nodes including member names, and depth 64 with root depth
zero. The [formatter](../../examples/apps/jsonfmt) buffers input before parsing.

A Value owns the original spelling and a preorder index with subtree ends
and decoded strings. `get(key: &str)` and `at(index: usize)` return optional
raw JSON slices. `get_str(key)` returns a decoded string view only for string
members. The last duplicate key wins on lookup. All duplicate members and
their order survive formatting. `is_null()` returns bool. `as_str()`,
`as_bool()` and `as_f64()` yield optional decoded text, bool and f64.
Borrowed results expire with the document. Lookup scans direct children.
`format(pretty: bool) -> String` produces compact or two-space indented JSON
while preserving scalar spellings, including number precision.

`json.string(text: &str)`, `json.array(items: &[json.Value])` and
`json.object(entries: &[(String, json.Value)])` return the same Result as
parse. They build text, escape names and strings, then validate a fresh
document. The constructors copy data and enforce the same final size and
depth limits. Repeated nested construction can copy large subtrees multiple
times. Record serialization and editable documents are pending.

## std.csv

`csv.parse(text: &str) -> Result[Vec[Vec[String]], String]` parses a whole
rectangular table. Commas separate fields. Quoting permits embedded newlines,
commas and doubled double quotes. LF and CRLF terminate records. A final
terminator is optional. Malformed quotes, bare CR record endings and inconsistent
widths produce errors. Empty input gives no rows. There is no automatic header
conversion. `csv.write(rows: &Vec[Vec[String]]) -> String` quotes every field
and uses CRLF endings. Supply rectangular, nonzero-width rows for round trips.
Parsing and writing require linear time and space in input or output length.
See [csvstats](../../examples/apps/csvstats) for column summaries and tests.
