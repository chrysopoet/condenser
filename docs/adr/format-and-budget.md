+++
id = "chrysopoet/filter/format-and-budget"
area = "product"

[[claim]]
id = "c1"
text = "Every hand-labelled failure line in real output of failing builds, tests and tools survives a budget smaller than one failure block"
check = "test crates/poet-filter/tests/fixtures.rs::every_labelled_failure_line_survives_a_small_budget"

[[claim]]
id = "c2"
text = "For generated output of every format and budget, every failure line is kept"
check = "test crates/poet-filter/tests/properties.rs::every_failure_line_is_kept"

[[claim]]
id = "c3"
text = "For generated output of every format and budget, condensing never panics and the counts add up"
check = "test crates/poet-filter/tests/properties.rs::never_panics_and_counts_add_up"

[[claim]]
id = "c4"
text = "Exact output, and plain output within the budget, are returned unchanged"
check = "test crates/poet-filter/tests/properties.rs::exact_and_small_plain_output_are_unchanged"

[[claim]]
id = "c5"
text = "The rules cut a real failing test run to its failures"
check = "test crates/poet-filter/tests/fixtures.rs::the_rules_cut_a_failing_test_run_to_its_failures"

[[claim]]
id = "c6"
text = "Grouped search results give back every line"
check = "test crates/poet-filter/tests/fixtures.rs::grouped_search_results_give_back_every_line"

[[claim]]
id = "c7"
text = "Each command line has its format, read from its last pipeline stage"
check = "test crates/poet-filter/tests/detect.rs::each_command_line_has_its_format"

[[claim]]
id = "c8"
text = "The schema lists every output and error code, and matches its snapshot"
check = "test crates/poet-filter-cli/tests/cli.rs::the_schema_lists_every_output_and_error_code_and_matches_its_snapshot"

[[claim]]
id = "c9"
text = "The budget comes from the flag, then the environment, then the default"
check = "test crates/poet-filter-cli/tests/cli.rs::the_budget_comes_from_the_flag_then_the_environment"

[[claim]]
id = "c10"
text = "Another program condenses output it ran, through the library alone, and finds every failure"
check = "test crates/poet-filter-consumer/tests/consumer.rs::a_program_condenses_what_it_ran_and_finds_every_failure"

[[claim]]
id = "c11"
text = "Each crate depends only on its allowed crates"
check = "test crates/poet-filter-cli/tests/architecture.rs::every_poet_filter_crate_depends_only_on_its_allowed_crates"

[[claim]]
id = "c12"
text = "Among the progress lines of cargo test -q, a line with any character other than a dot, a space or a count is kept"
check = "test crates/poet-filter/tests/properties.rs::a_progress_like_line_with_another_character_is_kept"

[[claim]]
id = "c13"
text = "The rules cut a real failing go test run, plain and under -v, to its failing tests and packages"
check = "test crates/poet-filter/tests/fixtures.rs::the_rules_cut_a_failing_go_test_run_to_its_failures"

[[claim]]
id = "c14"
text = "Nextest and Go fixtures retain every labelled failure and source location while removing repeated passing output."
check = "test crates/poet-filter/tests/fixtures.rs::labelled_diagnostics_survive_even_a_zero_budget_in_both_paths"

[[claim]]
id = "c15"
text = "Byte-oriented branchless/SWAR scanning preserves exact byte-for-byte condensed output and Unicode scalar budgets across all labelled fixtures, CRLF line endings, multi-byte UTF-8, and ECMA-48 escape edge cases."
check = "test crates/poet-filter/tests/scan_parity.rs::byte_scanner_matches_reference_across_fixtures_crlf_and_utf8"
+++
# Exact Format Rules and Failure-Preserving Character Budget

## Current State

`poet-filter` is a text-filtering library and pipe command (`poet-filter filter`, `poet-filter schema`). It takes a command's output, a format (detected from the last pipeline stage or named explicitly), and a character budget, and returns shorter output with line counts. It executes nothing and reads no files; callers retain full output separately and may pass `--full-output PATH` so omission markers name it.

### Formats

Every format except `exact` and `file` strips terminal colour and cursor escape sequences first. Rules match structural line shapes only; unknown lines are preserved. A format that drops lines summarizes the count and kind on its first line.

| Format | Rules |
|---|---|
| `cargo` | Drop indented status lines (`Compiling`, `Finished`, `Downloaded`, etc.), per-target warning count summaries, `warning: build failed, waiting for other jobs to finish...`, `rustc --explain` hints, lint doc links, `RUST_BACKTRACE=1` notes, and repeated blank lines. Keep error counts and `error: could not compile`. |
| `cargo-test` | All `cargo` rules plus passing/ignored tests, `running N tests`, passing or empty binary summaries, dot-only `cargo test -q` progress lines (keeping any line containing another character), and nextest `Starting N tests` / timed `PASS` lines. Keep `test result: FAILED`. |
| `go` | Drop `go: downloading`, `go: extracting`, and `go: finding module for package` lines, and repeated blank lines. Keep `go: found ...`. |
| `go-test` | All `go` rules plus `--- PASS:`, `--- SKIP:`, passing binary `PASS`, passing/empty package summaries, and `-v` blocks for passing/skipped tests that contain no failure lines. Keep failing test blocks and all `FAIL` lines. |
| `runner` | For pytest, Node test, Jest, and Vitest, drop verbose passing progress lines and undirected numbered TAP passes; protect failure frames, assertion details, and diff lines across blank lines. |
| `grep` | Group consecutive matches under a single file heading, leaving failure-shaped lines whole; drop nothing. |
| `exact` | No filtering and no budget (`sed -n`, `head`, `tail`, `cat`). |
| `file` | Caller-selected file content (not auto-detected); keeps lines and escape codes unchanged and applies only the character budget, numbering markers from `first_line`. |
| `plain` | Strip ECMA-48 control/string/short escapes (keeping CAN/SUB cancellations), collapse consecutive duplicate and blank lines, then apply the budget. |

Indented nextest failures, panic locations, TypeScript error codes, and compiler diagnostics with numeric source positions receive failure protection even in `plain` mode, in both batch and streaming paths.

### Character Budget and Failure Protection

- **Budget resolution:** `--budget` flag, then `POET_FILTER_BUDGET`, then 4000 Unicode scalar values. Output within budget is returned unchanged.
- **Protected failure blocks:** Known failure shapes (compiler diagnostics, test verdicts and failing subtests, panics, Go goroutine/fatal/race-detector lines, tracebacks and exceptions, shell errors) are always kept with up to 30 surrounding non-blank lines on each side, even when failures alone exceed the budget.
- **Head, tail, and markers:** Remaining budget splits evenly between head and tail. Every dropped run longer than its marker becomes a single marker reporting the line count, original line range, and optional `--full-output` path.

### Crates and Interface

- `poet-filter`: zero-dependency core exposing `detect`, `condense`, `condense_reader`, `is_failure`, `Options`, `Condensed`, `Report`, `Condenser`, `Rules`, and structured `evidence` / `pages` views.
- `poet-filter-cli`: pipe command (`filter`, `schema`) using standard exit codes (`0`, `1`, `2`, `141`).
- `poet-filter-consumer`: integration tests exercising the library surface.

## Rationale & Trade-offs

- **Deterministic structure over fixed truncation or heuristic summarization:** Fixed-length truncation drops errors at the tail of build logs; heuristic or probabilistic summarization varies across runs and can drop or distort failures. Structural rules plus failure-first budgeting guarantee every recognized failure survives any budget.
- **No process execution or file writes:** Keeping `poet-filter` a pure text filter avoids owning shells, signals, or on-disk log state; callers pipe output and manage retention directly.
- **Trade-off on unrecognized failures and budget overrun:** An unknown failure shape outside head/tail context can be elided until a rule and fixture are added, and dense failures intentionally exceed the character budget because dropping a failure is worse than extra characters.
- **Diffs left to budget:** Dropping diff context lines breaks patch comprehension, so diffs use budget-only fitting rather than format-specific removal.

## Verification

- Hand-labelled real failing transcripts (Cargo, Nextest, Go, grep, runner formats) are tested in `crates/poet-filter/tests/fixtures.rs` across batch and streaming paths, including sub-block and zero budgets.
- Byte-oriented SWAR/branchless scanning parity across all fixtures, CRLF inputs, multi-byte UTF-8, and ECMA-48 edge cases is verified in `crates/poet-filter/tests/scan_parity.rs`.
- Property tests in `crates/poet-filter/tests/properties.rs` verify panic freedom, line-count conservation, exact/small-input passthrough, and failure preservation across generated inputs.
- CLI schema snapshots, budget precedence, command detection, library consumption, and crate dependency boundaries are enforced by `crates/poet-filter-cli/tests/`, `crates/poet-filter/tests/detect.rs`, and `crates/poet-filter-consumer/tests/consumer.rs`.
