# File search

Search a file or directory recursively and print matching lines with their paths and one-based line numbers.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
tep run --frozen -- -i tep src
```

The optional -i flag folds ASCII case. Matches are literal. Traversal skips symlinks and stops past depth 64. Errors below the root are reported and the search continues. Directory ordering is platform dependent.

See [implementation and tests](src/main.tep).
