# Conway’s Game of Life

Display a moving glider over 24 generations on a 12 × 12 toroidal grid.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
tep run --release --frozen
```

The display appends text frames with an 80 ms delay. It uses a fixed seed and size and requires a UTF-8 terminal.

See [implementation and tests](src/main.tep).
