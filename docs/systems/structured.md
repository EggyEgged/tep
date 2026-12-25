# JSON and CSV in 0.3.0-dev.2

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
and decoded strings. `get(key: &str)`, `at(index: usize)` return optional raw JSON slices, while
`get_value(key)` and `at_value(index)` return owned `Value` subtrees.
`len()`, `keys() -> Vec[&str]`, `get_str(key)` return container size, member
names, and decoded string views. Type predicates include `is_null`, `is_bool`,
`is_number`, `is_string`, `is_array`, and `is_object`; typed accessors include
`as_str`, `as_bool`, `as_f64`, `as_i64`, and `as_u64`. The last duplicate key
wins on lookup. All duplicate members and their order survive formatting.
`format(pretty: bool) -> String` produces compact or two-space indented JSON
while preserving scalar spellings, including number precision.

Builders include `json.null()`, `json.boolean(value)`, `json.int(value)`,
`json.number(value)`, `json.string(text)`, `json.escape_string(text)`,
`json.array(items)`, and `json.object(entries)`. They build text, escape names
and strings, and validate a fresh document under the same size and depth
limits. Repeated nested construction can copy large subtrees multiple times.
Record serialization and editable documents are pending.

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
