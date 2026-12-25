# parstats

Parallel numeric column statistics tool written in `tep` using `std.par` (`ParPool`, `.par_iter()`, `par.join`, and `par.sort_by`).

## Usage

```sh
tep build --manifest-path examples/apps/parstats/tep.toml --frozen -o parstats
./parstats [--column N] [--workers N] [--delimiter comma|tab] [--skip-header] [file]
```

Reads from `[file]` when supplied, or from `stdin` when omitted.

### Flags

- `--column N` (or `--column=N`): zero-based column index (default: `0`).
- `--workers N` (or `--workers=N`): worker threads in `std.par.ParPool` (default: `0`, meaning online CPU parallelism).
- `--delimiter comma|tab` (or `--delimiter=...`): field delimiter (`comma` uses `std.csv.parse` with quoted field support; `tab` parses LF/CRLF TSV). Default: `comma`.
- `--skip-header`: skip the first row before parsing numeric values.
- `-h`, `--help`: print usage and exit with status `0`.

## Parallel Design

All computations execute inside a configured `ParPool.install(...)` region:

1. `par.join` concurrently evaluates `sum` (`.par_iter().sum()`) and `(min, max)` (nested `par.join` of `.par_iter().min()` and `.par_iter().max()`).
2. A second `par.join` concurrently computes population variance sum-of-squares (`.par_iter().map(...).sum()`) and sorts a working copy via `par.sort_by` for `median` and nearest-rank `p95` (`ceil(0.95 * n) - 1`).

Population variance (`sum((x - mean)^2) / count`) and population standard deviation (`sqrt(variance)`) are reported. Non-finite values (`NaN`, `inf`, `-inf`), malformed numbers, empty datasets, out-of-range columns, and missing files exit with status `1` and an error on `stderr`.

## Output

```text
count=5
sum=15
mean=3
variance=2
stddev=1.4142135623730951
min=1
max=5
median=3
p95=5
workers=4
```

## Testing

```sh
tep test --manifest-path examples/apps/parstats/tep.toml --frozen
```
