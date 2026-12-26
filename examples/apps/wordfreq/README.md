# Word frequency

Print lines, words, bytes, unique words and the five most frequent words.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
tep run --frozen -- README.md
```

Words split on ASCII whitespace and fold ASCII case. Punctuation stays attached. Requires UTF-8. The table and input coexist in memory.

The word iterator counts lines in the same pass. The map folds ASCII case while looking up each borrowed word and creates an owned key only on a miss.

See [implementation and tests](src/main.tep).
