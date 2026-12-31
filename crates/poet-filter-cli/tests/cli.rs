//! End-to-end tests of the `poet-filter` command: the real binary, input on standard input. Each
//! checks the exit code, standard output, and the `--json` shape, which is validated against the
//! schema the command prints.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value as Json;

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_poet-filter"));
    command
        .args(args)
        .env_remove("POET_FILTER_BUDGET")
        .env_remove("CONDENSER_BUDGET")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// Runs the command with `input` on standard input.
fn run_with(args: &[&str], input: &str, budget_variable: Option<&str>) -> Output {
    let mut command = command(args);
    if let Some(value) = budget_variable {
        command.env("POET_FILTER_BUDGET", value);
    }
    let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn run(args: &[&str], input: &str) -> Output {
    run_with(args, input, None)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn schema() -> Json {
    let output = command(&["schema"]).output().unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).expect("schema is JSON")
}

/// The problems of `value` against the schema at `pointer` in the schema document.
fn problems(pointer: &str, value: &Json) -> Vec<String> {
    let mut document = schema();
    let defs = document["$defs"].take();
    let mut one = document
        .pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no schema at {pointer}"))
        .take();
    one["$defs"] = defs;
    let validator = jsonschema::validator_for(&one).expect("a valid schema");
    validator
        .iter_errors(value)
        .map(|e| e.to_string())
        .collect()
}

fn assert_matches(output_name: &str, value: &Json) {
    let problems = problems(&format!("/outputs/{output_name}"), value);
    assert!(
        problems.is_empty(),
        "{output_name} does not match its schema: {problems:?}\n{value:#}"
    );
}

/// The JSON error of a failed command: its exit code and its error code, checked against the schema.
fn json_error(output: &Output, exit: i32, code: &str) -> Json {
    assert_eq!(output.status.code(), Some(exit), "{}", stderr(output));
    assert!(output.stdout.is_empty(), "nothing on standard output");
    let value: Json = serde_json::from_str(stderr(output).trim()).expect("a JSON error");
    assert_matches("error", &value);
    assert_eq!(value["error"]["code"], code, "{value}");
    value
}

/// A failing test run, as `cargo test` prints it.
const TEST_RUN: &str = "   Compiling app v0.1.0 (/src/app)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.27s
     Running unittests src/lib.rs (target/debug/deps/app-0123)

running 3 tests
test a ... ok
test b ... ok
test c ... FAILED

failures:

---- c stdout ----
thread 'c' panicked at src/lib.rs:9:5:
assertion failed

failures:
    c

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
";

#[test]
fn filter_applies_the_rules_of_the_command_it_is_told() {
    let output = run(&["filter", "--command", "cargo test 2>&1"], TEST_RUN);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.starts_with("[poet-filter: 7 lines dropped: "),
        "{text}"
    );
    assert!(text.contains("test c ... FAILED\n"));
    assert!(!text.contains("test a ... ok"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn filter_without_a_format_only_fits_the_budget() {
    let output = run(&["filter"], TEST_RUN);
    assert_eq!(stdout(&output), TEST_RUN);
}

#[test]
fn filter_prints_json_that_matches_the_schema() {
    let output = run(&["--json", "filter", "--format", "cargo-test"], TEST_RUN);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let value: Json = serde_json::from_slice(&output.stdout).unwrap();
    assert_matches("filter", &value);
    assert_eq!(value["format"], "cargo-test");
    assert_eq!(value["dropped_by_rules"], 7);
    assert_eq!(value["lines_in"], TEST_RUN.lines().count());
}

#[test]
fn the_budget_comes_from_the_flag_then_the_environment() {
    let long: String = (1..=2000).map(|i| format!("line {i}\n")).collect();
    let by_variable = run_with(&["--json", "filter"], &long, Some("100"));
    let value: Json = serde_json::from_slice(&by_variable.stdout).unwrap();
    assert!(value["lines_out"].as_u64().unwrap() < 40, "{value}");

    let by_flag = run_with(
        &["--json", "filter", "--budget", "100000"],
        &long,
        Some("100"),
    );
    let value: Json = serde_json::from_slice(&by_flag.stdout).unwrap();
    assert_eq!(value["dropped_by_budget"], 0, "the flag wins");

    // Legacy CONDENSER_BUDGET still works as fallback when POET_FILTER_BUDGET is unset.
    let mut legacy_cmd = command(&["--json", "filter"]);
    legacy_cmd.env("CONDENSER_BUDGET", "100");
    let mut child = legacy_cmd.stdin(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(long.as_bytes())
        .unwrap();
    let legacy = child.wait_with_output().unwrap();
    let value: Json = serde_json::from_slice(&legacy.stdout).unwrap();
    assert!(value["lines_out"].as_u64().unwrap() < 40, "{value}");

    let default = run(&["--json", "filter"], &long);
    let value: Json = serde_json::from_slice(&default.stdout).unwrap();
    let kept = value["lines_out"].as_u64().unwrap();
    assert!((100..2000).contains(&kept), "{kept}");
}

#[test]
fn report_explains_mixed_omissions_and_input_decoding() {
    let text = (1..=100)
        .map(|i| format!("line {i}\r\nline {i}\r\n"))
        .collect::<String>()
        + "tail";
    let out = run_with(
        &["filter", "--report", "--json", "--full-output", "full.log"],
        &text,
        Some("0"),
    );
    let value: Json = serde_json::from_slice(&out.stdout).unwrap();
    assert_matches("filter_report", &value);
    assert_eq!(value["report"]["source"], "environment");
    assert_eq!(
        value["report"]["clipped_lines"],
        serde_json::json!([1, 201])
    );
    assert_eq!(value["report"]["state"], "over");
    assert!(value["result"]["text"]
        .as_str()
        .unwrap()
        .contains("99 lines dropped from lines 3-199 of full.log"));
    let mut child = command(&["filter", "--report", "--json", "--budget", "0"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"error: \xff")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let value: Json = serde_json::from_slice(&output.stdout).unwrap();
    assert_matches("filter_report", &value);
    assert_eq!(value["report"]["lossy"], true);
    assert_eq!(value["report"]["protected_lines"], 1);
    assert_eq!(value["report"]["state"], "over_with_failures");
    let long = "字".repeat(100000);
    let out = run(&["filter", "--report", "--budget", "6"], &long);
    assert!(stdout(&out).contains("clipped lines [1]"));
    assert!(stdout(&out).contains("99997 characters dropped"));
}

#[test]
fn a_marker_names_the_full_output() {
    let long: String = (1..=2000).map(|i| format!("line {i}\n")).collect();
    let output = run(&["filter", "--full-output", "/tmp/full.log"], &long);
    assert!(stdout(&output).contains(" of /tmp/full.log]"));
}

#[test]
fn bytes_that_are_not_utf8_are_replaced() {
    let mut child = command(&["filter"]).stdin(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"ok \xff\xfe end\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "ok \u{fffd}\u{fffd} end\n");
}

#[test]
fn a_wrong_request_is_refused_with_exit_2_and_its_code() {
    json_error(
        &run(&["--json", "filter", "--format", "nonsense"], ""),
        2,
        "unknown_format",
    );
    json_error(
        &run_with(&["--json", "filter"], "", Some("lots")),
        2,
        "invalid_setting",
    );
    json_error(
        &run(
            &["--json", "filter", "--format", "grep", "--command", "ls"],
            "",
        ),
        2,
        "usage",
    );
    let text = run(&["filter", "--format", "nonsense"], "");
    assert_eq!(text.status.code(), Some(2));
    assert_eq!(
        stderr(&text),
        "poet-filter: no format is named 'nonsense'; the formats are cargo, cargo-test, go, go-test, runner, grep, exact, file, plain\n"
    );
}

#[test]
fn a_usage_error_is_json_wherever_json_is_asked_for_and_one_line_otherwise() {
    json_error(&run(&["filter", "--json", "--bogus"], ""), 2, "usage");
    let text = run(&["filter", "--bogus"], "");
    assert_eq!(text.status.code(), Some(2));
    assert_eq!(stderr(&text).lines().count(), 1, "{}", stderr(&text));
    assert!(stderr(&text).starts_with("poet-filter: "));
}

#[test]
fn help_and_version_go_to_standard_output() {
    let help = command(&["--help"]).output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains("Start here"));
    let version = command(&["--version"]).output().unwrap();
    assert_eq!(version.status.code(), Some(0));
    assert!(stdout(&version).contains(env!("CARGO_PKG_VERSION")));
}

/// Each `poet-filter` command in the root help's "Start here" parses and runs, so a renamed command
/// or flag fails here and not in a reader's hands.
#[test]
fn every_command_in_the_root_help_runs() {
    let help = stdout(&command(&["--help"]).output().unwrap());
    let start = help.split("Start here").nth(1).expect("a Start here part");
    let mut checked = 0;
    for line in start.lines() {
        let Some(at) = line.find("poet-filter ") else {
            continue;
        };
        // The command ends at the column of its description, or at the closing backquote.
        let words = line[at..].split(['`']).next().unwrap();
        let words = words.split("   ").next().unwrap().trim_end();
        let args = split_args(words);
        let args: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
        let output = run(&args, "error: x\n");
        assert_eq!(
            output.status.code(),
            Some(0),
            "`{words}` failed: {}",
            stderr(&output)
        );
        checked += 1;
    }
    assert!(checked >= 4, "only {checked} commands found in the help");
}

/// Splits a command line into words, keeping double-quoted words whole.
fn split_args(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

#[test]
fn closed_output_exits_141() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = command(&["schema"]).stdout(writer).status().unwrap();
    assert_eq!(status.code(), Some(141));
}

/// The input schema and the reader agree: any text is input, and the formats `--format` takes are
/// the ones the schema lists.
#[test]
fn the_schema_and_the_parser_agree_on_formats() {
    let document = schema();
    let listed: Vec<&str> = document["$defs"]["format"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["const"].as_str().unwrap())
        .collect();
    for name in &listed {
        let output = run(&["--json", "filter", "--format", name], "x\n");
        assert_eq!(output.status.code(), Some(0), "{name}");
        let value: Json = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["format"], *name);
    }
    assert!(problems("/input/filter", &Json::from("any text")).is_empty());
    assert!(!problems("/input/filter", &Json::from(3)).is_empty());
}

#[test]
fn the_schema_lists_every_output_and_error_code_and_matches_its_snapshot() {
    let document = schema();
    let snapshot = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/schema.json");
    let text = format!("{}\n", serde_json::to_string_pretty(&document).unwrap());
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::create_dir_all(snapshot.parent().unwrap()).unwrap();
        fs::write(&snapshot, &text).unwrap();
    }
    let stored = fs::read_to_string(&snapshot)
        .expect("a stored snapshot; run with UPDATE_SNAPSHOTS=1 to write it");
    assert_eq!(
        text, stored,
        "the schema changed; if intended, run with UPDATE_SNAPSHOTS=1"
    );
    assert_eq!(
        document["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    for output in ["filter", "error"] {
        assert!(
            !document["outputs"][output].is_null(),
            "no schema for {output}"
        );
    }
    let codes = &document["$defs"]["error"]["properties"]["error"]["properties"]["code"]["enum"];
    for code in [
        "usage",
        "unknown_format",
        "invalid_setting",
        "unreadable_input",
    ] {
        assert!(
            codes.as_array().unwrap().iter().any(|c| c == code),
            "{code} missing from {codes}"
        );
    }
}
