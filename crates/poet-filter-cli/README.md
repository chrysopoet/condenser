# poet-filter-cli

The `poet-filter` command. It reads a command's output on standard input, calls [the core](../poet-filter/README.md) and prints the result. It holds no rule of its own.

- **Depends on:** `poet-filter`, `clap`, `serde_json`.
- **Must not be depended on** by any crate.

## Commands

| Command | Does |
|---|---|
| `poet-filter filter` | Condenses standard input. `--command LINE` detects the format, or `--format NAME` names it; `--budget CHARS`; `--full-output PATH` names where the caller keeps the whole output (poet-filter does not write it); `--json`. |
| `poet-filter schema` | Prints the JSON Schema of the input, of every `--json` output and of the errors. |

`poet-filter --help` and `poet-filter schema` are the reference; this table only names the commands.

## Settings

| Setting | Flag | Environment | Default |
|---|---|---|---|
| Budget, in characters | `--budget` | `POET_FILTER_BUDGET` (fallback: `CONDENSER_BUDGET`) | 4000 |

## Errors and exit codes

Exit codes follow the principles: 0 done, 1 standard input could not be read, 2 a wrong request (usage, an unknown format, an invalid setting), 141 output closed. With `--json` an error is `{"error": {"code", "message"}}` on standard error; the codes are listed by `poet-filter schema`.

## Tests

`tests/cli.rs` runs the binary and validates every `--json` output and error against the schema, which is snapshot-tested in `tests/snapshots/schema.json` (`UPDATE_SNAPSHOTS=1` rewrites it). `tests/architecture.rs` checks the dependency rule, and `tests/documentation.rs` runs the main README's example.
