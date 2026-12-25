# Vectors, math, random values and time

For fixed-width numerical work, [core.simd](hardware.md) uses ordinary fixed
arrays, checked lane access, comparisons, masks, shuffles and reductions.
The [dot product](../../examples/systems/simd.tep) handles four lanes and
a scalar tail. Integer vector addition, subtraction, multiplication and sum
wrap at the lane width. Use [core.bytes](allocators.md) for byte order.

## Hosted numeric modules

These experimental modules require the std layer. [numeric.tep](../../examples/numeric.tep)
and [datetime.tep](../../examples/datetime.tep) run with both the interpreter
and the native compiler. [The hosted fixture](../../tests/runtime/host.tep)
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
Additional helpers include `fma`, `rem_euclid`, `lerp`, `approx_eq`, `isqrt`,
and `abs_diff`. None allocate. See [math.tep](../../library/std/math.tep).

## std.random

`random.seeded(seed: u64) -> random.Random` owns SplitMix64 state. On native
Linux, `random.fill_bytes(len)` and `random.from_entropy()` draw from OS
entropy. Methods include `next_u64()`, `next_u32()`, `boolean()`, `fraction()`,
`range(low, high)`, `range_i64(low, high)`, `range_f64(low, high)`, `choose`,
and in-place Fisher–Yates `shuffle`. Only the seeded generator should be used
for reproducible tests; never use `seeded` for secrets.

## std.time

`Duration` supports `from_nanos`, `from_micros`, `from_millis`, `from_secs`,
`as_nanos`, `as_micros`, `as_millis`, `as_secs`, `subsec_nanos`, `as_secs_f64`,
`add`, `sub`, `checked_add`, `checked_sub`, and `saturating_sub`. Native Linux
`Instant.now()`, `SystemTime.now()`, and `time.sleep(&delay)` remain available.

Pure-tep Gregorian calendar types implement Howard Hinnant's formulas with
strict ISO 8601 / RFC 3339 parsing and formatting (see
[datetime.tep](../../examples/datetime.tep)):

- `Timestamp` (`secs: i64`, `nanos: u32`): `now`, `from_unix`, `unix_seconds`,
  `unix_millis`, `subsec_nanos`, `add_duration`, `sub_duration`,
  `to_utc_datetime`, `to_datetime`.
- `UtcOffset`: `utc`, `from_hm`, `from_seconds`, `local_for(unix_secs)`,
  `format_iso`, `parse_iso`.
- `Date`: `is_leap_year`, `days_in_month`, `from_ymd`, `days_since_epoch`,
  `from_days_since_epoch`, `day_of_week`, `day_of_year`, `format_iso`,
  `parse_iso`.
- `Time`: `from_hms`, `from_hms_nanos`, `format_iso`, `parse_iso`.
- `DateTime`: `now_utc`, `from_timestamp`, `to_timestamp`, `to_utc`,
  `format_iso`, `parse_iso`.

Named IANA time-zone databases remain pending.
