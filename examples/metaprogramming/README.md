# Metaprogramming and ergonomics in 0.7

Run the following from the repository root after `cargo build --locked`
and `export PATH="$PWD/target/debug:$PATH"`. For each hosted program use
`tep run examples/metaprogramming/NAME.tep`. The configuration reader takes
an optional file path after `--`. It uses the bundled [sample](config.json) by default.

| Program | What to look for |
| --- | --- |
| [json](json.tep) | Compile-time field and trait checks, generated serializers, tagged events, escaped text and round-trip equality |
| [matrix](matrix.tep) | Two-dimensional generic vectors, matrix application, conditional addition, integer rotation and floating point dot product |
| [units](units.tep) | Checked metric conversions and constant text operations |
| [config](config.tep) | Bounded file read, renamed server field, default port, optional log path, validation and error exit |
| [testing](testing.tep) | Repeated assertions, a generated function and a caller binding with the same name as a generated local |
| [analysis](analysis.tep) | Filtered nested measurements, unique values and a map of spikes |
| [buffer](buffer.tep) | Fixed generic storage, inferred lengths, layout assertion and field types |
| [evaluator](evaluator.tep) | A postfix calculator with byte ranges, whole-pattern bindings, stack shapes and checked arithmetic |
| [lookup](lookup.tep) | A compile-time table generated from enum variants |
| [wasm](wasm.tep) | A browser-compatible export that quantizes a byte through a constant palette |

```sh
tep test examples/metaprogramming/testing.tep
tep expand examples/metaprogramming/testing.tep
tep run examples/metaprogramming/config.tep -- examples/metaprogramming/config.json
tep build examples/metaprogramming/wasm.tep --target wasm32-unknown-unknown --out-dir target/demo
node examples/metaprogramming/wasm.mjs
```

[Recursive trees](tree.tep) also exercises Box and Vec ownership and cleanup.
The Node harness checks all 256 inputs. The [addition](add.tep) and
[even numbers](evens.tep) examples revisit [add](../add.tep) and
[evens](../evens.tep) with a default, a named call and a stepped range.
The originals remain part of the compatibility suite.
