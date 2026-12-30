+++
id = "chrysopoet/condenser/zpkg"
area = "quality"

[[claim]]
id = "c1"
text = "Nextest and Go fixtures retain every labelled failure and source location while removing repeated passing output."
check = "test crates/condenser/tests/fixtures.rs::labelled_diagnostics_survive_even_a_zero_budget_in_both_paths"
+++
# Preserve actionable failures across test runner formats

## Context

The work on “Rules and fixtures for more test runners and build tools” needs a clear condition for completion.

## Current State

Judge format rules against labelled transcripts with a shared set of required facts.

## Consequences

Nextest and Go fixtures retain every labelled failure and source location while removing repeated passing output.
