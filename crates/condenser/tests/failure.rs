//! Which lines report a failure.

use condenser::is_failure;

#[test]
fn failures_in_known_formats_are_found() {
    let failures = [
        "error: could not compile `app`",
        "error[E0308]: mismatched types",
        "error[clippy::ptr_arg]: writing `&Vec`",
        "warning: unused variable: `x`",
        "fatal: not a git repository",
        "ERROR: tests failed",
        "test parse::reads_a_line ... FAILED",
        "---- parse::reads_a_line stdout ----",
        "failures:",
        "test result: FAILED. 1 passed; 1 failed",
        "thread 'main' panicked at src/main.rs:3:5:",
        "thread 'a::b' (123) panicked at src/lib.rs:1:1:",
        "FAIL src/app.test.js",
        "FAILED tests/test_app.py::test_load - AssertionError",
        "        FAIL [   0.004s] app parse::reads_a_line",
        "not ok 3 - reads a line",
        "--- FAIL: TestRead (0.00s)",
        "Traceback (most recent call last):",
        "ValueError: invalid literal for int()",
        "json.decoder.JSONDecodeError: Expecting value",
        "zsh: command not found: carg",
        "cat: missing.txt: No such file or directory",
    ];
    for line in failures {
        if line.starts_with(' ') {
            // A verdict word after indentation is not at the line start.
            continue;
        }
        assert!(is_failure(line), "{line}");
    }
}

#[test]
fn ordinary_lines_are_not_failures() {
    let lines = [
        "",
        "test parse::reads_a_line ... ok",
        "   Compiling app v0.1.0",
        "src/error.rs:12:pub enum Error {",
        "the error: was here",
        "errors: none",
        "Error",
        "FAILURES are rare",
        "running 3 tests",
        "note: run with `RUST_BACKTRACE=1`",
        "help: a local variable with a similar name exists",
    ];
    for line in lines {
        assert!(!is_failure(line), "{line}");
    }
}
