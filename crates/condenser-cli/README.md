# condenser-cli

The `condenser` command. It reads a command's output on standard input, calls [the core](../condenser/README.md) and prints the result. It holds no rule of its own.

- **Depends on:** `condenser`, `clap`, `serde_json`.
- **Must not be depended on** by any crate.

## Commands

| Command | Does |
|---|---|
| `condenser filter` | Condenses standard input. `--command LINE` detects the format, or `--format NAME` names it; `--budget CHARS`; `--full-output PATH` names where the caller keeps the whole output (condenser does not write it); `--json`. |
| `condenser schema` | Prints the JSON Schema of the input, of every `--json` output and of the errors. |

`condenser --help` and `condenser schema` are the reference; this table only names the commands.

## Settings

| Setting | Flag | Environment | Default |
|---|---|---|---|
| Budget, in characters | `--budget` | `CONDENSER_BUDGET` | 4000 |

## Errors and exit codes

Exit codes follow the principles: 0 done, 1 standard input could not be read, 2 a wrong request (usage, an unknown format, an invalid setting), 141 output closed. With `--json` an error is `{"error": {"code", "message"}}` on standard error; the codes are listed by `condenser schema`.

## Tests

`tests/cli.rs` runs the binary and validates every `--json` output and error against the schema, which is snapshot-tested in `tests/snapshots/schema.json` (`UPDATE_SNAPSHOTS=1` rewrites it). `tests/architecture.rs` checks the dependency rule, and `tests/documentation.rs` runs the main README's example.
