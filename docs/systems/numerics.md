# Math, random values and time in 0.3.0-dev.1

These experimental modules require the std layer. [numeric.tep](../../examples/numeric.tep)
runs with the interpreter and the native compiler. [The hosted fixture](../../tests/runtime/host.tep)
shows fallible clock calls in a native executable.

## std.math

Constants PI, TAU, E, NAN and INFINITY have type f64. Unary f64 functions
returning f64 include abs, floor, ceil, round, trunc, sqrt, cbrt, exp, log
(natural), log2, log10, sin, cos, tan, asin, acos, atan, sign, degrees and
radians. Binary f64 functions include min, max, pow, atan2 and hypot. Angles
use radians for trigonometry. Domain errors can yield NaN or infinity.
Libm and the interpreter may differ in last-place rounding. The functions
is_nan, is_infinite, is_finite and is_normal return bool.
`clamp(x, lo, hi)` asserts ordered bounds. `gcd(a: u64, b: u64) -> u64`
uses Euclid's algorithm. `lcm` has the same signature and checks overflow.
Neither allocates. See [math.tep](../../library/std/math.tep).

## std.random

`random.seeded(seed: u64) -> random.Random` owns SplitMix64 state. Every
draw takes a mutable receiver. `next_u64()` advances the stream, `boolean()`
uses the high bit, and `fraction() -> f64` uses 53 high bits for [0, 1).
`range(low: u64, high: u64) -> u64` samples [low, high) with rejection,
expected O(1). Empty or reversed bounds panic. `choose(items: &[T])` returns
an optional borrow from the slice. `shuffle(items: &mut Vec[T])` uses
in-place Fisher–Yates in expected O(n). Draws require no heap allocation.
This generator is for reproducible tests and simulations. Never use it
for secrets.

## std.time

`Duration.from_nanos(n: u64)`, from_micros and from_millis store a u64
nanosecond count. as_nanos, as_micros and as_millis return whole units.
`add(other: &Duration)` and sub return new durations. Overflow and underflow
panic. Native Linux `Instant.now()` and `SystemTime.now()` return the
corresponding clock value inside Result with IoError. `instant.elapsed()`
returns a fallible monotonic duration. `system.unix_seconds()` returns
whole seconds since the Unix epoch. `time.sleep(delay: &Duration)` blocks,
retrying interruptions, and returns `Result[(), IoError]`. Calendar dates,
time zones and formatting are pending.
