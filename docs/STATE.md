# State: src

Stage: public.

## Architecture
- `chrysopoet/filter/condensing-port` [design]: Condensing Strategy Port and Reference Contract — The condensing algorithm sits behind a single port trait in the core crate (`crates/poet-filter/src/port.rs`):
- `chrysopoet/filter/format-and-budget` [product]: Exact Format Rules and Failure-Preserving Character Budget — `poet-filter` is a text-filtering library and pipe command (`poet-filter filter`, `poet-filter schema`). It takes a command's output, a format (detected from the last pipeline s...

## Plan
- Blocked: chrysopoet/filter/simd-scan-autovec-audit

