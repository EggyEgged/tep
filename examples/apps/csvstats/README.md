# CSV statistics

Summarize rectangular UTF-8 CSV input including quoted fields and embedded newlines.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
printf 'label,value\na,1.25\nb,-3.25\n' > sample.csv
tep run --frozen -- sample.csv
```

The first row counts as data. Each column reports count, sum, minimum, maximum and mean over finite decimal cells only. There is no header inference. Arithmetic uses f64 and aggregate overflow can produce infinity.

See [implementation and tests](src/main.tep).
