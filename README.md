# condenser

Pipe filter. Cuts a command's output to what a reader with little room needs, such as an AI model: drops known noise, keeps every failure, and fits the rest in a budget.

Part of the [chrysopoet](https://github.com/chrysopoet) family. See runnable recipes in [chrysopoet/examples](https://github.com/chrysopoet/examples).

Stage: public.

## Why condenser

- **Failures are never cut.** Errors, warnings, failing tests, panics and tracebacks are kept with the lines around them, whatever the budget.
- **Exact rules, no guessing.** A line is dropped only by a rule that knows its format, or by the budget; a line no rule knows is kept or counted in a marker.
- **Every cut is named.** Each run of dropped lines becomes one marker that says how many and which lines, and where the whole output is kept.
- **Output chosen line by line stays whole.** `sed -n`, `head`, `tail` and `cat` print what the reader asked for, so it is never cut.

### How it works

[The core](crates/condenser/README.md) detects the format from the command line, applies that format's rules (cargo's status lines, Go's module downloads, passing tests, a file name repeated over search results), then fits what is left in a budget of characters: the head and the tail, and every failure with its block. It reads no file and runs nothing; [the command](crates/condenser-cli/README.md) reads standard input and prints the result.

### Structured evidence for library callers

`condenser::evidence::project` takes authorized, decoded diagnostics from
one ordered stream. Supply a selection predicate, a record limit and a byte
limit per field. Check excluded and omitted counts and each message's
truncation flag. Overlong locations are omitted to avoid ambiguous paths.
This optional view leaves the pipe filter unchanged.

Log only the locator. Assign distinct opaque origins and advance the
revision on every rebuild. To retrieve an original, pass the current
stream identity, its full ordered records and a live access check to
`Locator::resolve`. The caller owns the mapping and access policy.

For directory listings or nested diagnostics use `pages::Listing` with
authorized entries in original order. Give children the absolute index
of their parent. The summary counts each kind and points to the first
error even outside the first page. Expand the continuation against the
current stream, updating its revision whenever content or visibility
changes. Page size bounds records, not the length of an individual field.

## Quick start

### Install

You need Rust 1.89 or newer, with `cargo`. Its behaviour is verified on macOS. Linux is checked in a container; Windows is checked only under Wine.

```sh
git clone https://github.com/chrysopoet/condenser
cd condenser
cargo install --locked --path crates/condenser-cli    # puts `condenser` on your PATH
```

### Use

`--budget` counts Unicode scalar values, including one per normalized newline. Combining marks count separately. Failure blocks and omission markers can take the output past the budget.

Use `condenser filter --report --json` for the usual result under `result` and an explanation under `report`. The report gives the budget source, actual character count, marker cost, protected lines, clipped source line numbers and whether decoding replaced bytes. `over_with_failures` means a protected block is present in over-budget output. `exact` bypasses fitting. In text mode `--report` adds a heading.

The CLI and `condense_reader` read a line at a time. Memory includes the output, the longest lines in the context and budget windows, and any Go test package awaiting verdicts. Exact output and a stream of failures can still require memory proportional to the input. Omission ranges refer to the original input, so a range can span lines removed by earlier rules. [Measured example](docs/stream.md).

A long log with one error in the middle keeps its head, its tail and the error, with a marker for each run of dropped lines:

```sh
seq 1 600 | sed 's/^/step /; 300s/.*/error: step 300 failed/' > build.log
condenser filter --budget 1000 --full-output build.log < build.log
```

For a known command, name it so its rules apply: `go test ./... 2>&1 | condenser filter --command "go test ./..."`.

## Explore further

- **Commands and formats:** `condenser --help` lists the commands, and `condenser schema` prints the input, every format, every `--json` output and every error code. `cargo doc --open` documents the library.
- **Decisions:** the design is in [`docs/adr/`](docs/adr/).
- **Crates:** each has its own README in [`crates/`](crates/): [core](crates/condenser/README.md), [command](crates/condenser-cli/README.md), [consumer test](crates/condenser-consumer/README.md), [testkit](crates/condenser-testkit/README.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
