# poet-filter (core)

The library that condenses a command's output: the format of each command line, the rules of each format, which lines are failures, and the budget.

- **Depends on:** nothing. It reads no file, runs no program and keeps no state.
- **Must not depend on:** the command, or any other crate of this repository.

## Interface

| Item | What it does |
|---|---|
| `detect(command)` | The `Format` of what a shell command line prints. The last stage of the last pipeline decides. |
| `Format` | `cargo`, `cargo-test`, `go`, `go-test`, `runner`, `grep`, `exact`, `file`, `plain`; `name()`, `about()`, `from_name()`, `ALL`. |
| `condense(output, &Options)` | The rules of the format, then the budget. Returns `Condensed`. |
| `Options` | The format, the budget in characters (`DEFAULT_BUDGET`, 4000), where the caller keeps the full output, and the file's line number of the output's first line (`with_first_line`, 1 by default). |
| `Condensed` | The text, and the lines in, out, dropped by the rules and dropped by the budget. |
| `is_failure(line)` | Whether a line reports a failure; the budget never drops one. |
| `Condenser` | The port of the condensing strategy (ADR condensing-port): `condense(output, &Options)`. Every tuning value stays inside an implementation. |
| `Rules` | poet-filter's strategy, the rules then the budget; `condense` is this. |

## Algorithm ports

| Port | Implementations | Reference implementation | Contract |
|---|---|---|---|
| `Condenser` | `Rules` | `Reference`, in [poet-filter-testkit](../poet-filter-testkit/README.md) | `condense_contract`, in poet-filter-testkit |

The ports are listed in [`docs/ports.toml`](../../docs/ports.toml).

```rust
use poet_filter::{condense, detect, Options};

let output = "   Compiling app v0.1.0\ntest a ... ok\ntest b ... FAILED\n";
let condensed = condense(output, &Options::new(detect("cargo test")));
assert!(condensed.text.contains("test b ... FAILED"));
assert!(!condensed.text.contains("test a ... ok"));
```

## Rules

| Format | Detected from | Drops |
|---|---|---|
| `cargo` | `cargo build`, `check`, `clippy`, `run`, `doc`, `install` | cargo's status lines (`Compiling`, `Finished`, …), warning counts, the rustc and lint hints, the backtrace note, repeated blank lines |
| `cargo-test` | `cargo test`, `cargo nextest` | as `cargo`, and tests that passed or were ignored, passing summaries, `running N tests`, the summary of a binary with no tests |
| `go` | `go build`, `vet`, `run`, `install`, `generate`, `get`, `mod` | module download lines (`go: downloading M V`, `go: finding module for package P`), repeated blank lines |
| `go-test` | `go test` | as `go`, and the verdicts `--- PASS:` and `--- SKIP:`, a binary's `PASS`, packages that passed (`ok  `) or have no tests (`?   `); under `-v`, the output of each test that passed or was skipped (its `=== RUN` line and the lines under it, unless one is a failure) and `===` lines with nothing under them |
| `runner` | `pytest`, `py.test`, `python -m pytest`, `node --test`, `jest`, `vitest` | verbose pytest passing lines and undirected numbered TAP passes, repeated blank lines; protects runner failure frames and diffs across blank lines |
| `grep` | `grep`, `rg`, `git grep` | colour and cursor codes (removed in every format but `exact` and `file`); nothing else: a file name over two or more matching lines in a row is written once above them, unless a line is a failure |
| `exact` | `sed -n`, `head`, `tail`, `cat`, `nl`, `wc` | nothing, and the budget does not apply |
| `file` | not detected; given by the caller for a file a tool read | nothing: lines and colour codes are kept, and the budget keeps the head and tail, with a marker that names the file's lines |
| `plain` | anything else | colour and cursor codes (removed), a line repeated right after itself, blank lines after a blank line |

A format that drops lines starts its output with one line that says how many and of what kind.

## The budget

Output that fits the budget is returned as it is (lines end with `\n`). Otherwise the head and the tail take half of the budget each, every failure line is kept with up to 30 lines on each side that are not past a blank line, and each other run of lines becomes one marker, `[poet-filter: N lines dropped from lines A-B of the output]`, which names the file of the full output when the caller gives one. A run shorter than its marker is kept. A first or last line longer than its half is cut inside the line, unless it is a failure or next to one.

## Tests

`tests/fixtures/` holds real output of failing builds, tests and tools, with a hand-labelled `.failures` file each; `tests/fixtures.rs` checks that every labelled line survives a small budget. `tests/properties.rs` checks, for generated output, that nothing panics and no failure line is lost, through the parts of the port's contract; `tests/contract.rs` runs the whole contract on `Rules`.
