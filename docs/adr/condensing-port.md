+++
id = "chrysopoet/filter/condensing-port"
area = "design"
needs = ["chrysopoet/filter/format-and-budget"]

[[claim]]
id = "c1"
text = "poet-filter's strategy passes the contract of the condensing port"
check = "test crates/poet-filter/tests/contract.rs::the_rules_pass_the_contract"

[[claim]]
id = "c2"
text = "The reference implementation passes the same contract"
check = "test crates/poet-filter-testkit/tests/contract.rs::the_reference_passes_the_contract"

[[claim]]
id = "c3"
text = "The contract catches a strategy that loses a failure line"
check = "test crates/poet-filter-testkit/tests/contract.rs::the_contract_catches_a_strategy_that_loses_a_failure"

[[claim]]
id = "c4"
text = "The reference keeps every failure line and marks each run of other lines when the output does not fit"
check = "test crates/poet-filter-testkit/tests/contract.rs::the_reference_keeps_failures_and_marks_the_rest"

[[claim]]
id = "c5"
text = "No crate that ships depends on the testkit, and the testkit depends only on the core"
check = "test crates/poet-filter-cli/tests/architecture.rs::every_poet_filter_crate_depends_only_on_its_allowed_crates"
+++
# Condensing Strategy Port and Reference Contract

## Current State

The condensing algorithm sits behind a single port trait in the core crate (`crates/poet-filter/src/port.rs`):

```rust
pub trait Condenser {
    fn condense(&self, output: &str, options: &Options) -> Condensed;
}
```

- **Callers ask for outcomes, not knobs:** `Options` carries only format, character budget, and optional full-output path. Algorithm-specific parameters (failure context window, head/tail split) stay private to each implementation.
- **`Rules` is the shipping strategy:** Implements the format rules and failure-preserving budget defined in [format-and-budget](format-and-budget.md). The top-level `condense` function delegates to `Rules`.
- **`Reference` lives in `poet-filter-testkit` (unshipped):** Returns output unchanged if it fits the budget; otherwise retains every failure line with zero extra context and replaces each other run with a marker. It acts as an obviously correct baseline.
- **`condense_contract` in `poet-filter-testkit`:** Shared property-test contract (deterministic fixed seed) asserting panic freedom, line-count accounting, failure preservation, and exact-input passthrough across generated formats and budgets. Both `Rules` and `Reference` run it from their respective test suites.
- **Registry:** Declared in `docs/ports.toml` with `chooses = false` while `Rules` is the sole shipping strategy.

## Rationale & Trade-offs

- **Whole-result port over per-stage ports:** Separating rules and budgeting into distinct traits would expose internal pipeline structure before any second stage implementation exists; readers care about whole-output guarantees (failures kept, accurate counts).
- **No tuning knobs on the trait:** Putting context-window or head-share parameters in the port signature would couple callers to one strategy's design.
- **Testkit isolation:** Keeping `Reference` and the generator in `poet-filter-testkit` ensures no shipped crate gains test dependencies (`proptest`), verified by architecture tests.
- **Generated contract inputs, fixture-based evaluation:** The contract relies on generated outputs so it needs no external files, while hand-labelled fixtures remain the evaluation dataset when comparing future candidate strategies.

## Verification

- `crates/poet-filter/tests/contract.rs` verifies `Rules` against `condense_contract`.
- `crates/poet-filter-testkit/tests/contract.rs` verifies `Reference`, proves the contract rejects a failure-dropping implementation, and checks reference marker behaviour.
- `crates/poet-filter-cli/tests/architecture.rs` enforces that no shipped crate depends on `poet-filter-testkit` and that `poet-filter-testkit` depends only on `poet-filter`.
