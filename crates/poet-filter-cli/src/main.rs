//! The `poet-filter` command: reads the output of a command on standard input and prints it
//! condensed. It parses arguments, calls the `poet_filter` library and prints the answer, following
//! the command-line rules of the principles: results on standard output, errors on standard error,
//! `--json` for scripts.

mod error;
mod schema;

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use poet_filter::{condense_reader, detect, Condensed, Format, Options, DEFAULT_BUDGET};
use serde_json::{json, Value as Json};

use error::CliError;

/// The exit code when standard output is closed before everything was written.
const EXIT_OUTPUT_CLOSED: u8 = 141;

/// The environment variable of the budget, read when `--budget` is not given.
const BUDGET_VARIABLE: &str = "POET_FILTER_BUDGET";

/// The root help ends with this: what the product is for, and how to start. A test checks that each
/// command in it is a real command, so it cannot go stale unseen.
const START_HERE: &str =
    "Start here: pipe a command's output through poet-filter, and name the command so its rules apply.
Errors, failing tests and their context are always kept; each run of dropped lines becomes one
marker that says which lines went.

  cargo test 2>&1 | poet-filter filter --command \"cargo test\"   cargo's rules, then the budget
  grep -rn TODO . | poet-filter filter --format grep           each file name written once
  make 2>&1 | poet-filter filter --budget 8000                 general rules, then the budget

`poet-filter schema` prints the input, the JSON of every --json output, and every error code.";

#[derive(Parser)]
#[command(
    name = "poet-filter",
    version,
    about = "Condenses a command's output for a reader with little room, such as an AI model, keeping every error",
    after_help = START_HERE
)]
struct Cli {
    /// Print the result, or the error, as JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read a command's output on standard input and print it condensed: the rules of its format,
    /// then the budget. Input is bytes; bytes that are not UTF-8 are replaced. Form: `poet-filter
    /// schema`.
    Filter {
        /// The format whose rules apply: cargo, cargo-test, go, go-test, runner, grep, file, exact (never cut) or
        /// plain (only the budget). Default: detected from --command, else plain.
        #[arg(long, value_name = "NAME")]
        format: Option<String>,
        /// The command line that printed the input, as it was typed, to detect the format. The last
        /// stage of a pipeline decides.
        #[arg(long, value_name = "LINE", conflicts_with = "format")]
        command: Option<String>,
        /// The most characters of lines kept apart from failures and markers. Default: POET_FILTER_BUDGET,
        /// else 4000.
        #[arg(long, value_name = "CHARS")]
        budget: Option<usize>,
        /// Where the whole output is kept, such as a file written by `tee`. Each marker names it.
        /// poet-filter does not write it.
        #[arg(long, value_name = "PATH")]
        full_output: Option<String>,
        /// Explain clipping, markers, failure context, overrun and input decoding.
        #[arg(long)]
        report: bool,
    },
    /// Print the JSON Schema of the input, of every --json output, and of the errors with every
    /// code. Always JSON.
    Schema,
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return parse_failure(error, wants_json(std::env::args_os())),
    };
    match run(cli.command, cli.json) {
        Ok(text) => write_out(&text),
        Err(error) => {
            report(&error, cli.json);
            ExitCode::from(error.exit_code())
        }
    }
}

/// What the command prints on standard output.
fn run(command: Command, as_json: bool) -> Result<String, CliError> {
    match command {
        Command::Schema => Ok(if as_json {
            json_text(&schema::document())
        } else {
            pretty_json_text(&schema::document())
        }),
        Command::Filter {
            format,
            command,
            budget,
            full_output,
            report,
        } => {
            let format = match (format, command) {
                (Some(name), _) => Format::from_name(&name).ok_or(CliError::UnknownFormat(name))?,
                (None, Some(line)) => detect(&line),
                (None, None) => Format::Plain,
            };
            let (budget, source) = resolve_budget(budget)?;
            let mut options = Options::new(format).with_budget(budget);
            if let Some(path) = full_output {
                options = options.with_full_output(path);
            }
            let result = condense_reader(io::stdin().lock(), &options).map_err(CliError::Input)?;
            if !report {
                return Ok(if as_json {
                    json_text(&filtered(&result.output))
                } else {
                    result.output.text
                });
            }
            let state = if format == Format::Exact {
                "exact"
            } else if result.charged <= result.budget {
                "fits"
            } else if result.protected > 0 {
                "over_with_failures"
            } else {
                "over"
            };
            let details = json!({"budget":result.budget,"source":source,"charged":result.charged,"protected_lines":result.protected,
                "marker_cost":result.marker_cost,"clipped_lines":result.clipped,"lossy":result.lossy,"state":state,"full_output":options.full_output});
            if as_json {
                Ok(json_text(
                    &json!({"result":filtered(&result.output),"report":details}),
                ))
            } else {
                Ok(format!("[poet-filter: {state}, {} chars of {} ({source}), {} protected lines, {} marker chars, clipped lines {:?}, lossy {}]\n{}",result.charged,result.budget,result.protected,result.marker_cost,result.clipped,result.lossy,result.output.text))
            }
        }
    }
}

/// Resolves the character budget and its source (`"flag"`, `"environment"`, or `"default"`).
fn resolve_budget(flag: Option<usize>) -> Result<(usize, &'static str), CliError> {
    if let Some(budget) = flag {
        return Ok((budget, "flag"));
    }
    match std::env::var(BUDGET_VARIABLE) {
        Ok(value) => value
            .trim()
            .parse()
            .map(|budget| (budget, "environment"))
            .map_err(|_| CliError::InvalidSetting {
                variable: BUDGET_VARIABLE,
                value,
            }),
        Err(std::env::VarError::NotPresent) => Ok((DEFAULT_BUDGET, "default")),
        Err(std::env::VarError::NotUnicode(value)) => Err(CliError::InvalidSetting {
            variable: BUDGET_VARIABLE,
            value: value.to_string_lossy().into_owned(),
        }),
    }
}

/// The `--json` output of `filter`; its schema is `outputs.filter`.
fn filtered(condensed: &Condensed) -> Json {
    json!({
        "format": condensed.format.name(),
        "lines_in": condensed.lines_in,
        "lines_out": condensed.lines_out,
        "dropped_by_rules": condensed.dropped_by_rules,
        "dropped_by_budget": condensed.dropped_by_budget,
        "text": condensed.text,
    })
}

/// A compact JSON document on its own line.
fn json_text(value: &Json) -> String {
    let mut text = serde_json::to_string(value).expect("a JSON value always serialises");
    text.push('\n');
    text
}

/// A pretty-printed JSON document for human-readable `schema` output.
fn pretty_json_text(value: &Json) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("a JSON value always serialises");
    text.push('\n');
    text
}

/// Writes the result. A closed output, as when piped into `head`, is exit code 141, not a crash.
fn write_out(text: &str) -> ExitCode {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::from(EXIT_OUTPUT_CLOSED)
        }
        Err(error) => {
            let _ = writeln!(
                io::stderr(),
                "poet-filter: could not write the result: {error}"
            );
            ExitCode::from(1)
        }
    }
}

/// An error on standard error: one line, as text or as JSON.
fn report(error: &CliError, as_json: bool) {
    let line = if as_json {
        json!({ "error": { "code": error.code(), "message": error.to_string() } }).to_string()
    } else {
        format!("poet-filter: {error}")
    };
    let _ = writeln!(io::stderr(), "{line}");
}

/// Whether `--json` appears before `--` on the command line. Read from the arguments, not from
/// clap, so a usage error is reported as JSON even when clap cannot make sense of the rest.
fn wants_json(args: impl Iterator<Item = OsString>) -> bool {
    args.skip(1)
        .take_while(|arg| arg != "--")
        .any(|arg| arg == "--json")
}

/// Help and the version go to standard output with exit code 0. A usage error is reported like any
/// other error: one line, exit code 2.
fn parse_failure(error: clap::Error, as_json: bool) -> ExitCode {
    use clap::error::ErrorKind;
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => write_out(&error.to_string()),
        kind => {
            let rendered = error.to_string();
            let first = rendered
                .lines()
                .next()
                .unwrap_or("")
                .trim_start_matches("error:")
                .trim();
            let message = if kind == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                || first.is_empty()
            {
                "a command is needed; see --help".to_string()
            } else {
                format!("{first}; see --help")
            };
            let error = CliError::Usage(message);
            report(&error, as_json);
            ExitCode::from(error.exit_code())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_text_is_compact_single_line() {
        let value = json!({"format": "cargo", "lines_in": 10, "lines_out": 2});
        let compact = json_text(&value);
        assert_eq!(compact.lines().count(), 1);
        assert!(compact.len() < pretty_json_text(&value).len());
    }
}
