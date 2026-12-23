# Interactive calculator

Evaluate decimal expressions with unary signs, parentheses, multiplication, division, addition and subtraction.

Follow the [workspace setup](../README.md), then run these commands from
this package directory.

```sh
tep test --frozen
tep build --release --frozen
printf '3.5 * (2 + 4)\nquit\n' | tep run --frozen
```

The result is 21. Type quit or send EOF to finish. Syntax errors and division by zero go to stderr. Nesting is bounded and arithmetic uses f64.

See [implementation and tests](src/main.tep).
