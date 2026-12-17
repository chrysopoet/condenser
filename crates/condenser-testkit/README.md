# condenser-testkit

The tests' side of the condensing port, `Condenser` ([ADR xwv3](../../docs/adr/2026-12-17-163029-xwv3-the-condensing-strategy-is-a-port-with-a-reference-implement.md)). For tests only; never shipped.

- **Depends on:** [the core](../condenser/README.md), and `proptest`.
- **Must not depend on:** the command, or the consumer test.

## Contents

| Item | What it is |
|---|---|
| `Reference` | The simplest correct strategy: output that fits the budget comes back whole; otherwise every failure line is kept and each run of other lines becomes one marker. No rule, no context. |
| `condense_contract(&strategy)` | Everything a strategy must do; panics on the first case it fails. |
| `counts_add_up`, `keeps_every_failure`, `returns_exact_output_unchanged` | The parts of the contract, one by one. |
| `output()`, `line()`, `format()` | The `proptest` generators the contract uses: lines like real output, of every format. |

The contract runs with a fixed seed, so every run sees the same cases.

```rust
use condenser::Rules;
use condenser_testkit::{condense_contract, Reference};

condense_contract(&Rules);
condense_contract(&Reference);
```

A new strategy is a new implementation of `Condenser`: its crate's tests call `condense_contract` on it, and it is listed in [`docs/ports.toml`](../../docs/ports.toml).
