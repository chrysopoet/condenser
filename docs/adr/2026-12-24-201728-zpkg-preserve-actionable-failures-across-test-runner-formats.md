# ADR chrysopoet/condenser/zpkg: Preserve actionable failures across test runner formats

## Context

The work on “Rules and fixtures for more test runners and build tools” needs a clear condition for completion.

## Decision

Judge format rules against labelled transcripts with a shared set of required facts.

## Consequences

Nextest and Go fixtures retain every labelled failure and source location while removing repeated passing output.
