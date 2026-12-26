# JSON formatter

Validate a UTF-8 document from stdin or a single file. Default output uses indentation.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
printf '{"values":[1,true,null]}\n' | tep run --frozen -- --compact
```

File invocation accepts an optional --compact before the path. Errors include line and Unicode scalar column. The parser accepts at most 4 MiB, 100,000 nodes and depth 64. The input is buffered before parsing.

The formatter edits whitespace while validating. It retains the input and output text, preserves number and escape spelling, and avoids allocating a document tree.

See [implementation and tests](src/main.tep).
