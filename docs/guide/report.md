# Build a report tool

[Handbook](../../README.md) · [First program](first-program.md) · [Error handling](../reference/errors.md)

The program reads `scores.txt` in the working directory. Each nonblank line must contain an unsigned decimal integer from 0 through 100. The report counts accepted scores and scores of at least 60. A malformed line stops the report and gives a one-based line number. An empty file produces two zeroes.

We can test the calculation without opening a file by splitting the package into a library, a small launcher and a test file.

```text
scores/
    tep.toml
    scores.txt
    src/
        lib.tep
        main.tep
    tests/
        report.tep
```

## 1. Describe the package

```toml
[package]
name = "scores"
version = "0.1.0"
edition = "1"
```

The tool discovers both roots. The library is available as `scores` to the launcher and integration tests. Nothing needs to be downloaded.

## 2. Put the calculation in `src/lib.tep`

```tep
pub struct Report:
    pub count: usize
    pub passing: usize

pub enum Problem:
    Invalid(usize)
    TooLarge(usize)

pub fn summarize(input: &str) -> Result[Report, Problem]:
    var report = Report(count=0, passing=0)
    var number: usize = 0

    for raw in input.lines():
        number += 1
        let line = raw.trim()
        if line.is_empty():
            continue

        match line.parse_u32():
            case Ok(score):
                if score > 100:
                    return Err(Problem.TooLarge(number))
                report.count += 1
                if score >= 60:
                    report.passing += 1
            case Err(_):
                return Err(Problem.Invalid(number))

    return Ok(report)
```

The loop counts physical lines before skipping blanks. `parse_u32` rejects signs, separators, nondigits and values outside `u32`. That means `4294967296` is `Invalid` while `101` is `TooLarge`. The problem type keeps those outcomes distinct. Counts cannot exceed the number of lines, which fits in the input's byte length for nonempty input.

The calculation holds views into the source only while scanning. No returned field borrows the source. An error discards the partial report. A future version that needs all errors should return a collection of problems and explicitly define whether partial counts are useful.

## 3. Add `src/main.tep`

```tep
import std.fs
import scores

fn main() -> i32:
    match fs.read_text("scores.txt"):
        case Err(error):
            eprint(error)
            return 1
        case Ok(text):
            match scores.summarize(&text):
                case Ok(report):
                    print(f"{report.passing} of {report.count} passed")
                    return 0
                case Err(scores.Problem.Invalid(line)):
                    eprint(f"line {line} needs an unsigned integer")
                    return 2
                case Err(scores.Problem.TooLarge(line)):
                    eprint(f"line {line} exceeds 100")
                    return 2
```

The launcher owns the file contents in the `Ok(text)` arm. `&text` supplies a temporary text view. Leaving the arm releases that storage. File errors and invalid input both go to the diagnostic stream. The successful report is the only ordinary output. The convenience printers panic if writing fails. Use [fallible I/O](../systems/library.md) if broken pipes need a separate exit code.

## 4. Specify examples in `tests/report.tep`

```tep
import scores

test "the threshold is inclusive":
    match scores.summarize(" 59\n60\r\n100\n"):
        case Ok(report):
            assert(report.count == 3)
            assert(report.passing == 2)
        case Err(_):
            panic("valid scores rejected")

test "blank lines count toward locations":
    match scores.summarize("40\n\nwrong"):
        case Err(scores.Problem.Invalid(3)):
            pass
        case _:
            panic("expected invalid input on line three")

test "zero scores are valid":
    match scores.summarize(""):
        case Ok(report):
            assert(report.count == 0 and report.passing == 0)
        case Err(_):
            panic("empty input rejected")

test "a score above 100 is a domain error":
    match scores.summarize("101"):
        case Err(scores.Problem.TooLarge(1)):
            pass
        case _:
            panic("expected range error")
```

The wildcard is intentional in negative assertions. Any other outcome fails the test. Production code matches each error variant so that adding a variant prompts a review of the messages.

## 5. Predict the run

Put these lines in `scores.txt`.

```text
88

59
60
```

```console
$ tep check
$ tep test
4 passed, 0 failed
$ tep run
2 of 3 passed
```

Replace `59` with `105`. The expected diagnostic is `line 3 exceeds 100` and the exit code is 2. Remove the file and the expected exit code is 1. The operating system supplies the details of the file error.

## What changes for a large file?

`read_text` holds the entire file plus a small fixed amount of reporting state. The calculation scans the bytes once. To bound memory, extract a function taking `&mut Report`, a line number and a line view. Feed it complete UTF-8 lines from a buffered reader with an explicit maximum line length. Specify what happens when that limit is exceeded. Do not return a view into the reader's reusable buffer.

## Variations worth testing

| Input | Expected result |
| --- | --- |
| `"0\n100"` | One pass out of two |
| `"  \r\n"` | Zero out of zero |
| `"+1"` or `"-0"` | Invalid line 1 |
| `"060"` | One pass out of one |
| `"1_0"` | Invalid line 1 |
| Invalid UTF-8 file | Launcher reports a file error before parsing |

The next [migration guide](migration.md) develops the same separation of a pure core and an outer adapter for native codebases.
