+++
id = "chrysopoet/condenser/xwv3"
area = "design"
needs = ["chrysopoet/condenser/bgkf"]

[[claim]]
id = "c1"
text = "condenser's strategy passes the contract of the condensing port"
check = "test crates/condenser/tests/contract.rs::the_rules_pass_the_contract"

[[claim]]
id = "c2"
text = "The reference implementation passes the same contract"
check = "test crates/condenser-testkit/tests/contract.rs::the_reference_passes_the_contract"

[[claim]]
id = "c3"
text = "The contract catches a strategy that loses a failure line"
check = "test crates/condenser-testkit/tests/contract.rs::the_contract_catches_a_strategy_that_loses_a_failure"

[[claim]]
id = "c4"
text = "The reference keeps every failure line and marks each run of other lines when the output does not fit"
check = "test crates/condenser-testkit/tests/contract.rs::the_reference_keeps_failures_and_marks_the_rest"

[[claim]]
id = "c5"
text = "No crate that ships depends on the testkit, and the testkit depends only on the core"
check = "test crates/condenser-cli/tests/architecture.rs::every_condenser_crate_depends_only_on_its_allowed_crates"
+++
# The condensing strategy is a port, with a reference implementation that judges it

## Context

How condenser cuts an output is an algorithm that measurement may replace: which lines the rules drop, how the budget splits between head and tail, how much context a failure keeps. Until now it was one function, `condense`, with nothing that another way of condensing could implement, and nothing that said what any way of condensing must keep. The properties that do say it (every failure line is kept, the counts add up, exact output is unchanged) were written against `condense` alone.

A second way already exists in measurement: a plain cap on each result is measured beside condenser's savings in the project's records. And an evaluation can judge one: the fixtures of ADR bgkf, real failing output with its failure lines labelled by hand.

## Current State

The condensing strategy is a port in the core crate:

```rust
pub trait Condenser {
    fn condense(&self, output: &str, options: &Options) -> Condensed;
}
```

- **It says what is wanted, not how.** `Options` is the request: the format of the output, the budget in characters, and where the caller keeps the whole output. Every tuning value of a strategy (the context a failure keeps, the split of the budget) stays inside its implementation.
- **`Rules` is condenser's strategy,** the format rules then the budget of ADR bgkf. The function `condense` is `Rules`, so no caller changes.
- **`Reference` is the reference implementation,** in a new crate `condenser-testkit`, never shipped: output that fits the budget comes back whole; otherwise every failure line is kept and each run of other lines becomes one marker. It keeps no context and applies no rule, so it is plainly right and plainly worse.
- **The contract is `condense_contract`,** in `condenser-testkit`: for generated output of every format and budget, nothing panics and the counts add up, every failure line is kept, and exact output comes back unchanged. Each part is its own public function, so a test can name one. Both implementations run it, from their own crate's tests. The generator of output is the testkit's, shared with the core's own properties.
- **The port is listed in `docs/ports.toml`,** so the repository's records check finds its trait, its contract and the tests that run it. It does not choose between implementations yet: only `Rules` ships, so it names no evaluation. A pinned evaluation that compares strategies on the labelled fixtures is in the plan.

## Consequences

- A new strategy, such as one that a measurement shows keeps fewer lines for the same failures, is a new implementation of `Condenser` that passes `condense_contract`; no caller changes.
- The properties that ADR bgkf claims now run through the contract's functions, so they hold for every implementation, not only for `Rules`.
- The testkit adds one crate and one dependency of tests only (`proptest`, already a dev-dependency of the core). Nothing that ships gains a dependency.
- The contract runs with a fixed seed, so a run gives the same cases every time.

## Alternatives considered

- **Keep the one function.** Simplest, but a second strategy would then edit `condense` and its callers, and nothing would check that it keeps what a reader needs.
- **A port per stage (rules, budget).** Each stage could be replaced alone, but no second implementation of either exists, and the contract a reader cares about (failures kept, counts right) is on the whole result. A stage port is added when a second stage exists.
- **Tuning values on the port** (`condense(output, budget, context, head_share)`). Ties every caller to one algorithm's knobs, which the architecture principle refuses.
- **The fixtures as the reference's test.** They are kept as the core's own test (ADR bgkf) and are the dataset of the planned evaluation; the contract stays on generated output so that it needs no file.
