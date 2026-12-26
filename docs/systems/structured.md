# JSON and CSV

Both experimental std modules run in tep and use allocation. Their parsers
borrow the input for the call and return owned data. Malformed syntax produces
a Result error. Allocation failure in infallible container methods can panic.

## std.json

`json.parse(text: &str) -> Result[json.Value, json.Error]` accepts null,
booleans, strings, finite decimal numbers, arrays and objects. The parser
checks numeric grammar and verifies that the result fits in finite f64.
Decimals without exponents and at most 308 bytes need no conversion to
prove the range. Valid Unicode surrogate pairs
are combined. Invalid escapes, unpaired surrogates, unescaped control bytes
and trailing input fail. Error fields are message, line and column. Positions
start at one, count Unicode scalars and advance lines on LF. Limits are 4 MiB
of input, 100,000 nodes including member names, and depth 64 with root depth
zero. The [formatter](../../examples/apps/jsonfmt) buffers input before parsing.

Use `json.append_quoted(&mut out, text)` to append one quoted string
to an existing `String`. It escapes control bytes as `\u00xx`, just like
`json.string`. The 4 MiB output limit includes the existing prefix.
On error discard the buffer. A partial value can already be present.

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

When the formatted text is the only result needed, use
`json.reformat(text: &str, pretty: bool) -> Result[String, json.Error]`.
It validates the same grammar and limits, then returns the equivalent of
`json.parse(text)?.format(pretty)`. It borrows the input, edits whitespace
while scanning and allocates the output without a node index. The caller
receives no partial output on error.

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
JSON document bounds apply. Integer scalars and flat vectors of integers
have direct paths. If conversion fails, decoding returns to the complete
parser, so a later syntax error still takes priority over a schema error.
Ordinary custom serializers and deserializers keep their existing methods.
The optional `Serialize.compact_json` and `Serialize.append_json_integer`
hooks must reproduce `serialize` exactly. The latter may decline untouched,
or append a valid integer of at most 20 bytes. The optional
`Deserialize.try_decode_json` hook must be free of side effects and must
decline any input it cannot validate completely. It may be called for
individual tokens before their containing array is validated.
General decoding builds owned subtrees, so repeated nesting can copy data
and the limits do not bound peak heap usage. Use the streaming writer
below to avoid building an entire output tree.
Arbitrary map codecs remain open.

## Streaming output with std.codec

Use `json.stream` to write a document as UTF-8 chunks. The event encoder
retains the container stack and the current scalar. A custom sink can
forward each chunk to a file or socket and stop on an error. The bundled
`String` sink collects the output, which is convenient for testing.

```tep
import std.codec
import std.json

fn main():
    var out = String.new()
    let values: Vec[i32] = [3, 5, 8]
    assert(json.stream(&values, &mut out))
    print(out)
```

This prints `[3,5,8]`. For a producer that generates values one at a time,
create a `json.Writer`, supply events, and check `finish()` after the last
event. This example emits a complete JSON object.

```tep
import std.codec
import std.json

fn main():
    var out = String.new()
    var writer = json.Writer.new(&mut out)
    assert(writer.write_event(codec.Event.BeginObject))
    assert(writer.write_event(codec.Event.Key(String.from("ok"))))
    assert(writer.write_event(codec.Event.Boolean(true)))
    assert(writer.write_event(codec.Event.EndObject))
    assert(writer.finish())
    print(out)
```

- Implement `codec.Sink.write_chunk(&mut self, text: &str) -> bool` to
  accept all of a chunk. Return false on failure. Store any detailed
  I/O error in the sink.
- Implement `codec.Encode.emit_events(&self, encoder: &mut dyn codec.Encoder)
  -> bool` on a producer. Return false as soon as an event fails. Bundled
  producers cover bool, String, 8 through 64-bit signed and unsigned
  integers, f64 and Vec of encodable items.
- An encoder implements `write_event(&mut self, event: codec.Event) -> bool`.
  Events include Null, Boolean, Signed, Unsigned, Number, Text, BeginArray,
  EndArray, BeginObject, Key and EndObject. An object alternates keys and
  values. Text and key events own their strings. A custom encoder can
  consume the same events in another format.
- The JSON writer rejects nonfinite numbers, malformed event sequences,
  extra roots and values deeper than 64. A failure is permanent for that
  writer. `finish()` consumes it and checks for one complete document.
  Streaming can leave partial bytes at the destination. On failure discard
  them, or use a temporary file and rename on success. Size limits belong
  in the sink. Large individual strings still allocate escaped text.
- For existing `@derive(Serialize)` records, use
  `json.stream_array(&items, &mut sink)`. This returns `Result[(), json.Error]`
  and serializes one item at a time using the original per-item bounds.
  The overall array can exceed the parser's document limits. This path
  keeps the original `Serialize` interface separate from `codec.Encode`.

The [streaming fixture](../../tests/runtime/stream_codec.tep) implements
a record producer, a second encoder that counts events and a byte-limited
sink. Chunked JSON parsing and automatic derives for the event protocol
remain open.

## std.csv

`csv.parse(text: &str) -> Result[Vec[Vec[String]], String]` parses a whole
rectangular table. Commas separate fields. Quoting permits embedded newlines,
commas and doubled double quotes. LF and CRLF terminate records. A final
terminator is optional. Malformed quotes, bare CR record endings and inconsistent
widths produce errors. Empty input gives no rows. There is no automatic header
conversion. `csv.write(rows: &Vec[Vec[String]]) -> String` quotes every field
and uses CRLF endings. Supply rectangular, nonzero-width rows for round trips.
Parsing and writing require linear time and space in input or output length.

For a summary or transformation, implement `csv.Visitor` and call
`csv.visit(text, &mut visitor)`. A successful call returns the number of
records. Each `field(&mut self, column: usize, text: &str)` receives a
zero-based column index and a decoded slice valid only during that call.
The optional `start_row(&mut self, width: usize)` receives a capacity hint
before each record. Zero means no hint. Fields arrive in source order,
including fields in a row that later fails validation. Discard partial
results on error. [csvstats](../../examples/apps/csvstats) shows how to
retain a single accumulator per column.

For chunks that are individually valid UTF-8, create `csv.Decoder.new()`,
call `decoder.feed(chunk, &mut visitor)?` for each chunk, then call
`decoder.finish(&mut visitor)` to validate the final record and get the
row count. A quoted newline, CRLF, or doubled quote may cross chunk
boundaries. Reuse the same visitor throughout. The decoder stages only
unfinished records and uses scratch space for doubled quotes. After an
error, discard both decoder and partial result. An unclosed quoted field
can extend to EOF, so bound the input when processing untrusted data.
See the [chunk tests](../../tests/runtime/borrowed_codecs.tep) for examples.

## Borrowed words

`io.Words.new(text)` produces an iterator of borrowed slices matching
`text.split_whitespace()` with ASCII separators. After exhausting the
iterator, `line_count()` reports the number of lines using the same LF,
CRLF and final-line rules as `text.lines()`. The
[word frequency example](../../examples/apps/wordfreq) combines this with
ASCII-folded map lookup to avoid allocating a key for each occurrence.
