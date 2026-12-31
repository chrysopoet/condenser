# Chrysopoet Filter (`poet-filter`)

<p align="center"><img src="docs/emblem.svg" alt="Chrysopoet Filter" width="84"></p>

Pipe filter and Rust library that cuts command output to what a reader with little room needs, such as an AI coding agent: drops known noise, keeps every failure, and fits the rest in a budget.

Part of the [chrysopoet](https://github.com/chrysopoet) family. Track: Start here (standalone CLI & Rust library).

Stage: public.

## Why Chrysopoet Filter

- **Failures are never cut.** Errors, warnings, failing tests, panics and tracebacks are kept with their surrounding lines, whatever the budget.
- **Exact rules, no guessing.** A line is dropped only by a rule that knows its format, or by the budget; unknown lines are kept or counted in a marker.
- **Every cut is named.** Each run of dropped lines becomes one marker naming how many and which lines went, and where the full output lives.
- **Output chosen line by line stays whole.** `sed -n`, `head`, `tail` and `cat` print what the reader asked for, so it is never cut.

### How it works

[The core](crates/poet-filter/README.md) detects the format from the command line, applies format rules (Cargo status lines, Go downloads, passing tests, repeated grep file names), then fits what remains into a character budget of head, tail and protected failure blocks. It reads no files and runs no commands; [the CLI](crates/poet-filter-cli/README.md) streams standard input line by line ([measured memory](docs/stream.md)).

Library callers can also use `poet_filter::evidence::project` for bounded, locator-backed diagnostic views resolved through `Locator::resolve`, or `poet_filter::pages::Listing` for paginated listings and nested diagnostics that preserve parent indexes and expire on stream revision changes.

## Quick start

### Install

Homebrew (macOS and Linux):

```sh
brew install chrysopoet/tap/poet          # unified `poet` CLI (`poet filter`)
brew install chrysopoet/tap/poet-filter   # standalone `poet-filter` CLI
```

Or from source with Rust 1.89+:

```sh
git clone https://github.com/chrysopoet/filter
cd filter
cargo install --locked --path crates/poet-filter-cli
```

### Use

A long log with one error in the middle keeps its head, its tail and the error, with a marker for each run of dropped lines:

```sh
seq 1 600 | sed 's/^/step /; 300s/.*/error: step 300 failed/' > build.log
poet-filter filter --budget 1000 --full-output build.log < build.log
```

Pipe a known command through `poet filter` (or standalone `poet-filter filter`) so its rules apply:

```sh
cargo test 2>&1 | poet filter --command "cargo test"
go test ./... 2>&1 | poet-filter filter --command "go test ./..."
```

Pass `--budget` (or `POET_FILTER_BUDGET`, default 4000 Unicode scalars) and `--report --json` for budget source, protected lines, clipped lines and decoding diagnostics.

## Explore further

- **Go further:** runnable workflows in [chrysopoet/examples](https://github.com/chrysopoet/examples), hardware-isolated agent sandboxing in [chrysopoet/sandbox](https://github.com/chrysopoet/sandbox), and repeatable evaluations in [chrysopoet/eval](https://github.com/chrysopoet/eval).
- **Commands and formats:** `poet-filter --help` lists commands, `poet-filter schema` prints the JSON Schema of inputs, outputs and error codes, and `cargo doc --open` documents `poet_filter`.
- **Decisions:** design records live in [`docs/adr/`](docs/adr/).
- **Crates:** [core](crates/poet-filter/README.md), [CLI](crates/poet-filter-cli/README.md), [consumer tests](crates/poet-filter-consumer/README.md), [testkit](crates/poet-filter-testkit/README.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
