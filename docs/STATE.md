# State: src

Stage: public.

## Architecture
- `chrysopoet/condenser/condensing-port` [design]: Condensing Strategy Port and Reference Contract — The condensing algorithm sits behind a single port trait in the core crate (`crates/condenser/src/port.rs`):
- `chrysopoet/condenser/format-and-budget` [product]: Exact Format Rules and Failure-Preserving Character Budget — `condenser` is a text-filtering library and pipe command (`condenser filter`, `condenser schema`). It takes a command's output, a format (detected from the last pipeline stage o...

