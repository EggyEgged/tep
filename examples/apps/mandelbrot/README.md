# mandelbrot

Parallel ASCII PPM (`P3`) Mandelbrot set renderer written in `tep` using `std.par` (`ParPool` and `par.chunks_mut`).

## Usage

```sh
tep build --manifest-path examples/apps/mandelbrot/tep.toml --frozen -o mandelbrot
./mandelbrot [--width W] [--height H] [--max-iter M] [--workers N] [--out <path>]
```

Writes the rendered `P3` image to `--out <path>` when provided, or to `stdout` otherwise.

### Flags

- `--width W` (or `--width=W`): image width in pixels (default: `64`). Must be `>= 1`.
- `--height H` (or `--height=H`): image height in pixels (default: `48`). Must be `>= 1`.
- `--max-iter M` (or `--max-iter=M`): maximum escape iterations (default: `100`). Must be `>= 1`.
- `--workers N` (or `--workers=N`): explicit worker thread count for `std.par.ParPool` (default when omitted: online CPU parallelism). Explicit `--workers 0` is rejected.
- `--out <path>` (or `--out=<path>`): write PPM output to `<path>` using `std.io.BufWriter`.
- `-h`, `--help`: print usage and exit with status `0`.

## Parallel Design

Each image row is stored as an independent `RowBuf(y, rgb)`. Inside `ParPool.install(...)`, `par.chunks_mut` partitions rows into disjoint mutable slices sized to approximately `height / (workers * 4)` (minimum `1` row per chunk). Workers compute Mandelbrot escape iterations across `[-2.0, 1.0] × [-1.2, 1.2]` and map them to a deterministic 4-band integer palette (`(0, 0, 0)` inside the set, strictly non-black outside). Because each row owns its pixel buffer and uses deterministic math, output bytes and FNV-1a 64-bit checksums are identical across worker counts.

## Output Format

```text
P3
64 48
255
r g b r g b ...
```

## Testing

```sh
tep test --manifest-path examples/apps/mandelbrot/tep.toml --frozen
```
