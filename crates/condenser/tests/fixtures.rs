//! Real output of failing builds, tests and tools, recorded once into `fixtures/`. Each `.failures`
//! file lists, by hand, the lines a reader needs to act on the failure.

use std::fs;
use std::path::Path;

use condenser::{condense, detect, Options};

/// Each fixture and the command line that printed it.
const FIXTURES: [(&str, &str); 14] = [
    ("go-test", "go test ./..."),
    ("go-test-v", "go test -v ./..."),
    ("go-build", "go build ./..."),
    ("go-download", "go build ./..."),
    ("go-race", "go test -race ./f"),
    ("cargo-test", "cargo test"),
    ("cargo-error", "cargo build"),
    ("cargo-panic", "cargo test"),
    ("cargo-build", "cargo build"),
    ("cargo-warn", "cargo build"),
    ("cargo-clippy", "cargo clippy"),
    ("python", "python3 t.py"),
    ("git", "git checkout nosuch"),
    ("grep", "grep -rn 'fn ' crates/condenser/src"),
];

/// A budget far below every fixture's size, so the budget drops lines in each.
const SMALL_BUDGET: usize = 120;

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn every_labelled_failure_line_survives_a_small_budget() {
    let mut labelled = 0;
    for (name, command) in FIXTURES {
        let Ok(failures) = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.failures")),
        ) else {
            continue;
        };
        let options = Options::new(detect(command)).with_budget(SMALL_BUDGET);
        let condensed = condense(&read(&format!("{name}.txt")), &options);
        for line in failures.lines() {
            labelled += 1;
            assert!(
                condensed.text.lines().any(|kept| kept == line),
                "{name}: lost {line:?}\n{}",
                condensed.text
            );
        }
    }
    assert!(
        labelled >= 40,
        "only {labelled} labelled lines were checked"
    );
}

#[test]
fn the_rules_cut_a_failing_test_run_to_its_failures() {
    let output = read("cargo-test.txt");
    let condensed = condense(&output, &Options::new(detect("cargo test")));
    assert_eq!(condensed.dropped_by_budget, 0);
    assert!(
        condensed.text.len() * 2 < output.len(),
        "{} of {} characters kept",
        condensed.text.len(),
        output.len()
    );
    assert!(!condensed.text.contains("... ok"));
}

#[test]
fn the_rules_cut_a_failing_go_test_run_to_its_failures() {
    for (name, command) in [
        ("go-test", "go test ./..."),
        ("go-test-v", "go test -v ./..."),
    ] {
        let output = read(&format!("{name}.txt"));
        let condensed = condense(&output, &Options::new(detect(command)));
        assert_eq!(condensed.dropped_by_budget, 0, "{name}");
        for gone in [
            "--- PASS",
            "--- SKIP",
            "ok  \t",
            "[no test files]",
            "checking small",
            "needs a database",
        ] {
            assert!(!condensed.text.contains(gone), "{name} kept {gone:?}");
        }
        let failing = output.lines().filter(|line| line.contains("--- FAIL"));
        for line in failing {
            assert!(
                condensed.text.lines().any(|kept| kept == line),
                "{name} lost {line:?}"
            );
        }
    }
    // Under -v, 28 of the 57 lines belong to tests that passed or were skipped, to the empty
    // headers of tests whose subtests print, and to packages that passed or have no tests. What
    // stays is the failing tests and the panic with its stack.
    let verbose = read("go-test-v.txt");
    let condensed = condense(&verbose, &Options::new(detect("go test -v ./...")));
    assert_eq!(
        (condensed.lines_in, condensed.dropped_by_rules),
        (57, 28),
        "{}",
        condensed.text
    );
}

#[test]
fn grouped_search_results_give_back_every_line() {
    let output = read("grep.txt");
    let condensed = condense(&output, &Options::new(detect("grep -rn x .")));
    assert!(condensed.text.len() < output.len());
    let mut rebuilt = Vec::new();
    let mut file: Option<&str> = None;
    for line in condensed.text.lines() {
        if let Some(path) = line.strip_suffix(':').filter(|p| !p.contains(':')) {
            file = Some(path);
        } else if line
            .split_once(':')
            .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
        {
            rebuilt.push(format!("{}:{line}", file.expect("a file name above")));
        } else {
            file = None;
            rebuilt.push(line.to_string());
        }
    }
    assert_eq!(rebuilt, output.lines().collect::<Vec<_>>());
}

#[test]
fn a_real_build_loses_its_warning_count_and_keeps_its_warnings() {
    let output = read("cargo-warn.txt");
    let condensed = condense(&output, &Options::new(detect("cargo build")));
    assert!(!condensed.text.contains("generated 2 warnings"));
    assert!(!condensed.text.contains("Compiling"));
    assert_eq!(
        condensed.text.matches("warning: unused variable").count(),
        2
    );
}
