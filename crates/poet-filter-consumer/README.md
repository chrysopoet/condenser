# poet-filter-consumer

A stand-in for another product that depends on poet-filter. It has no code; its tests use [the core](../poet-filter/README.md) as such a product would, through the library alone and never through the command, so a rule that only the command knows shows up here as a test that cannot be written.

- **Depends on:** nothing. Its dev-dependency is `poet-filter`.

## What the tests show

- A program that runs a command itself condenses its output with the command line it ran, and finds every failure in the result.
- It keeps the whole output where it wants, names that place in the options, and every marker points there.
- It reads the counts to decide whether the reader needs the full output.
