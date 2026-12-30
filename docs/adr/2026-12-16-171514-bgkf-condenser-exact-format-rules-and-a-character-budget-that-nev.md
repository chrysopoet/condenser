+++
id = "chrysopoet/condenser/bgkf"
area = "product"

[[claim]]
id = "c1"
text = "Every hand-labelled failure line in real output of failing builds, tests and tools survives a budget smaller than one failure block"
check = "test crates/condenser/tests/fixtures.rs::every_labelled_failure_line_survives_a_small_budget"

[[claim]]
id = "c2"
text = "For generated output of every format and budget, every failure line is kept"
check = "test crates/condenser/tests/properties.rs::every_failure_line_is_kept"

[[claim]]
id = "c3"
text = "For generated output of every format and budget, condensing never panics and the counts add up"
check = "test crates/condenser/tests/properties.rs::never_panics_and_counts_add_up"

[[claim]]
id = "c4"
text = "Exact output, and plain output within the budget, are returned unchanged"
check = "test crates/condenser/tests/properties.rs::exact_and_small_plain_output_are_unchanged"

[[claim]]
id = "c5"
text = "The rules cut a real failing test run to its failures"
check = "test crates/condenser/tests/fixtures.rs::the_rules_cut_a_failing_test_run_to_its_failures"

[[claim]]
id = "c6"
text = "Grouped search results give back every line"
check = "test crates/condenser/tests/fixtures.rs::grouped_search_results_give_back_every_line"

[[claim]]
id = "c7"
text = "Each command line has its format, read from its last pipeline stage"
check = "test crates/condenser/tests/detect.rs::each_command_line_has_its_format"

[[claim]]
id = "c8"
text = "The schema lists every output and error code, and matches its snapshot"
check = "test crates/condenser-cli/tests/cli.rs::the_schema_lists_every_output_and_error_code_and_matches_its_snapshot"

[[claim]]
id = "c9"
text = "The budget comes from the flag, then the environment, then the default"
check = "test crates/condenser-cli/tests/cli.rs::the_budget_comes_from_the_flag_then_the_environment"

[[claim]]
id = "c10"
text = "Another program condenses output it ran, through the library alone, and finds every failure"
check = "test crates/condenser-consumer/tests/consumer.rs::a_program_condenses_what_it_ran_and_finds_every_failure"

[[claim]]
id = "c11"
text = "Each crate depends only on its allowed crates"
check = "test crates/condenser-cli/tests/architecture.rs::every_condenser_crate_depends_only_on_its_allowed_crates"

[[claim]]
id = "c12"
text = "Among the progress lines of cargo test -q, a line with any character other than a dot, a space or a count is kept"
check = "test crates/condenser/tests/properties.rs::a_progress_like_line_with_another_character_is_kept"

[[claim]]
id = "c13"
text = "The rules cut a real failing go test run, plain and under -v, to its failing tests and packages"
check = "test crates/condenser/tests/fixtures.rs::the_rules_cut_a_failing_go_test_run_to_its_failures"
+++
# condenser: exact format rules and a character budget that never drops a failure

## Context

A build, a test run or a search can print thousands of lines. A reader with little room, such as an AI model whose every input token costs time and money, needs the failures and the shape of the output, not every line. Today a program in that place either passes the whole output on, or cuts it at a fixed length, which loses whatever comes after the cut, and a build's errors often come last.

**The field, checked on 2026-12-16 from documentation and published tests (nothing was run):**

- **Command proxies** rewrite each shell command into a filtered form, with one filter per known command: removal, grouping, truncation and deduplication, and the full output saved to a log when they cut. They are the closest alternative. Their published savings are their own counts; the one independent paired test found a small ceiling, and one run that cost more than no filter.
- **Agent harnesses** cut a tool's output at a fixed length. The cut keeps no failure that falls past it.
- **Running the command elsewhere and returning a summary,** or **a proxy that compresses tool results in the request path,** change how the caller runs tools or talks to its model; neither is a filter another program can call.
- **Summarising the output with a model** costs tokens to save tokens, and its result varies from run to run.

What none of them states is a rule that a failure survives: a filter either knows a command or it truncates. condenser is built for that advantage: **a failure is never dropped, whatever the output and the budget,** shown by tests on real failing output and on generated output. Its saving for a given caller is that caller's measurement.

## Current State

### What it is

condenser is a library with a small command. It takes a command's output, the format of that output and a budget, and returns a shorter text and counts. It runs nothing and reads no file: the caller runs the command, keeps the whole output if it wants, and names where. It ships a command because a script or a person pipes output through it (`cmd | condenser filter`); the command keeps no data, so there is nothing of its own on the machine to see or remove.

### Formats

The format comes from the command line (`detect`), from its last pipeline stage, or is named. Each format's rules are exact: they match the structure of a line in that tool's output, never its wording, and a line no rule knows is kept.

| Format | Rules |
|---|---|
| `cargo` | colour and cursor codes removed first; drop cargo's indented status lines (`Compiling`, `Finished`, `Downloaded`, and the other status words); a target's warning count `warning: `x` (lib) generated N warnings`, with its optional `(run `cargo fix` ...)` or `(N duplicates)` note; `warning: build failed, waiting for other jobs to finish...`; the hints `For more information about this error, try `rustc --explain EXXXX`.` (also `about an error`), `Some errors have detailed explanations: EXXXX, EYYYY.` (each code is one E and digits), and the lint link `= help: for further information visit https://rust-lang.github.io/...`; the note `run with `RUST_BACKTRACE=1` ...` after a panic, and repeated blank lines. A count of errors and the `error: could not compile` line are kept |
| `cargo-test` | as `cargo`, and drop tests that passed or were ignored, `running N tests`, the summary of a binary that passed (`test result: ok. ...`), the summary of a binary with no tests, the progress lines of `cargo test -q` made only of dots (optionally ending in a count such as `16/31`; a line with any other character is kept), nextest's `Starting N tests` and timed `PASS` lines, and the note `run with `RUST_BACKTRACE=1` ...` after a panic; a `test result: FAILED` line is kept |
| `go` | drop the go command's module fetch lines: `go: downloading` and `go: extracting` with one module and one version, and `go: finding module for package P`; `go: found ...`, which says what was added, is kept; repeated blank lines |
| `go-test` | as `go`, and drop the verdicts `--- PASS:` and `--- SKIP:` at any depth, a test binary's `PASS`, a package that passed (`ok  ` and a tab), a package with no tests (`?   ` and a tab, ending `[no test files]`, and its `-cover` line). Under `-v`, a test's output starts at its `=== RUN`, `=== PAUSE`, `=== CONT` or `=== NAME` line and runs to the next such line, verdict, `PASS`, `FAIL` or package summary; it is dropped when the test passed or was skipped in the same package (a package's output ends at its summary line) and none of its lines is a failure, and a header with nothing under it is dropped. A failing test's output and every `FAIL` line are kept |
| `runner` | For pytest, Node test, Jest and Vitest, remove verbose pytest passes with a progress percentage and numbered TAP passes without directives. Protect failure frames, assertion details and diff lines even across blank lines. |
| `grep` | colour and cursor codes removed (every format except `exact` does this first); write a file name once above two or more of its matches in a row, except a failure line, which has the same shape as a match (`main.go:9:44: undefined: x`) and stays whole; drops nothing |
| `exact` | none, and no budget: `sed -n`, `head`, `tail`, `cat` print what the reader chose |
| `plain` | any output, with rules that know nothing of its meaning: the terminal colour and cursor codes are removed (ECMA-48 `ESC [` control sequences, `ESC ]`, `ESC P`, `ESC X`, `ESC ^` and `ESC _` strings ending at a bell or `ESC \`, and short escapes such as `ESC 7` and `ESC ( B`; CAN and SUB cancel a sequence and are kept), a line identical to the one before it is dropped, and blank lines after a blank line (or at the start) are dropped; then the budget. Each rule reads only the text's structure |

Indented Nextest failures and panic locations keep their context. TypeScript error codes and compiler diagnostics with numeric source positions receive failure protection even in plain output. The fixtures cover uncolored output in both batch and streaming mode.

A format that drops lines says how many, and of what kind, in its first line.

### The budget

- **A budget in characters,** 4000 by default (about a thousand tokens), from `--budget`, then `CONDENSER_BUDGET`, then the default. Output within it is unchanged.
- **Failures are kept first.** A failure is a line in a known shape: a compiler diagnostic (for Go, `path.go:LINE:COLUMN: message` at the start of a line), a test runner's verdict (also a failing Go subtest, indented), a panic (and Go's `goroutine N [running]:`), Go's `fatal error:`, the race detector's `WARNING: DATA RACE` and each access it reports, a traceback and its exception, a shell's error. Each is kept with up to 30 lines on each side, not past a blank line, so a diagnostic keeps its source excerpt and a failing test its output. These lines are kept even when they alone pass the budget.
- **Then the head and the tail,** half of the budget each.
- **Every other run of lines becomes one marker** that counts the lines and gives their line numbers, and names the file of the full output when the caller gives one. A run no longer than its marker is kept. A first or last line longer than its half is cut inside the line, unless it is kept as a failure.

### Interface and crates

- **Library:** `detect(command) -> Format`, `condense(output, &Options) -> Condensed`, `is_failure(line)`. `Options` holds the format, the budget and the name of the full output; `Condensed` holds the text and the lines in, out, dropped by the rules and dropped by the budget.
- **Command:** `condenser filter` (`--command LINE` or `--format NAME`, `--budget`, `--full-output PATH`) and `condenser schema`, both with `--json` (schema always prints JSON). It uses the exit codes every product uses (0, 1, 2, 130, 141) and none of its own.
- **Crates:** `condenser` (the core, no dependencies), `condenser-cli` (the command, which nothing depends on) and `condenser-consumer` (tests only, through the library). The core has no port: it reads and writes nothing, so it has no outside world to adapt to.

### Systems, tests, stage and publishing

The core is plain string handling, the same on every system; the command reads standard input and writes standard output. Behaviour is verified on macOS; Linux is checked in a container, and Windows only under Wine. Every test runs in the CI group and in every local group: no test needs a model, the network or a long run. No stage is recorded yet; the owner records it. Publishing needs the criteria every product meets: the systems supported, an interface that has stopped changing, and a repository checked for secrets and internal paths. Another product uses condenser through a path dependency while both are developed side by side, and through a git tag once it is stable.

## Consequences

- A caller that pipes a long output through condenser keeps every failure and the head and tail, and knows from each marker what was dropped and where to read it.
- A failure in a shape condenser does not know can be dropped by the budget when it is far from the head, the tail and every known failure. Each new shape is a rule with a test and a fixture.
- When failures and their blocks pass the budget, the output passes it too: losing a failure costs more than the extra characters.
- The saving depends on the caller's output. A reader of mostly short outputs saves little, since output within the budget is unchanged.
- Formats beyond these seven, such as other test runners, `go test -json` and diffs, are later work, each with its own fixtures.

## Alternatives considered

- **Truncation at a fixed length.** Simple, and loses every failure past the cut. Kept as the budget's last step only, after failures are taken out.
- **Rules alone, with no budget.** Covers only the commands with rules; any other long output passes whole.
- **A budget alone, with no rules.** Spends the budget on lines a rule knows to be noise, such as passing tests.
- **Summarising with a model.** Costs tokens, varies between runs, and can drop or invent a failure.
- **Rules for diffs.** Every line of a diff can matter to its reader; dropping context lines loses what a patch needs. Left to the budget.
- **condenser writing the full output itself.** Makes a filter keep data on the machine. The caller already has the output, and `tee` writes it; condenser only names the file.
- **Running the command itself, as a proxy does.** Puts process handling, signals and the shell inside the filter, and ties it to one way of calling tools. A filter of text works for any caller.
- **A library alone.** The main use is a pipe in a shell, where a command is the interface.
