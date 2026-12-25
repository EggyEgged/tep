# JSON and CSV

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
Editing a Value in place remains unsupported.

## Derived JSON codecs

Import `std.json` and put `@derive(Serialize, Deserialize)` on a local type.
The [event log](../../examples/metaprogramming/json.tep) checks the schema
with compile-time reflection and round-trips a vector of enum variants.
The [configuration reader](../../examples/metaprogramming/config.tep)
limits input size, checks field types and validates application invariants.

```tep
import std.json

@derive(Serialize, Deserialize)
struct Server:
    @rename("host")
    hostname: String
    port: u16 = 8080
    log: Option[String]
    @ignore
    connections: usize

fn main():
    let input = "{\"host\":\"localhost\"}"
    let config: Server = json.decode(input).expect("valid server")
    print(json.encode(&config).expect("small document"))
```

The output is `{"host":"localhost","port":8080,"log":null}`.
The configuration owns all decoded strings independently of the input.

- `json.encode(&value) -> Result[String, json.Error]` borrows its argument
  and returns compact JSON. `json.decode(text) -> Result[T, json.Error]`
  parses one whole document. Supply the expected type at a binding or
  return site. `json.from_value(&doc)` decodes an existing subtree.
- A struct is an object with keys in field order. `@rename("key")` affects
  both directions. Duplicate schema keys are rejected. Input lookup uses
  the last occurrence of a key and ignores unrelated keys. A missing field
  uses its declared literal default or None for an Option. Otherwise it is an
  error. Explicit JSON null does not select a default. `@ignore` omits a
  field in both directions and initializes it from its declared value or
  the [default rules](../reference/derive.md#contracts).
- An enum is a single-member object. Its key is the variant name and its
  value an array of exactly the declared arity, including `[]` for a unit
  variant. For example `{"Pair":[3,4]}` contains two payload values.
- The bundled implementations cover owned String, bool, finite f64,
  signed and unsigned integers through 64 bits, isize, usize, Vec and
  Option, recursively. Narrow integer conversions are checked. Vec uses a
  JSON array. None uses null. Encoding Some with a payload that would
  itself encode to null returns an error to prevent information loss.
- Implement `json.Serialize` with
  `fn serialize(&self) -> Result[json.Value, json.Error]` or
  `json.Deserialize` with
  `fn deserialize(doc: &json.Value) -> Result[Self, json.Error]`
  to handle a custom representation. The existing Value builders and
  accessors work with these interfaces. Implement a given trait once.

Use `match` for untrusted input. Syntax errors retain line and column.
Schema errors use line and column 1 relative to the decoded subtree, with
member and index context in the message. `json.invalid(message)` creates
a schema error and `json.context(key, error)` adds context. The existing
JSON document bounds apply. This implementation builds owned subtrees,
so repeated nesting can copy data and the limits do not bound peak heap
usage. Streaming codecs, arbitrary maps and format-independent visitors
remain future work.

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
