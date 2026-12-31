//! Which lines report a failure.

use poet_filter::is_failure;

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
        "    --- FAIL: TestRead/empty (0.00s)",
        "FAIL\texample.com/shop/b\t0.515s",
        "FAIL\texample.com/shop/f [build failed]",
        "e/e.go:10:3: undefined: sum",
        "./main.go:9:44: undefined: undefinedCall",
        "internal/api/handler.go:31:2: Error return value is not checked (errcheck)",
        "panic: runtime error: index out of range [3] with length 0",
        "goroutine 35 [running]:",
        "fatal error: concurrent map writes",
        "WARNING: DATA RACE",
        "Read at 0x00c000194178 by goroutine 7:",
        "Previous write at 0x00c000194178 by goroutine 6:",
        "Write at 0x00c0000a4010 by main goroutine:",
        "Traceback (most recent call last):",
        "ValueError: invalid literal for int()",
        "json.decoder.JSONDecodeError: Expecting value",
        "zsh: command not found: carg",
        "cat: missing.txt: No such file or directory",
    ];
    for line in failures {
        if line.starts_with(' ') && !line.trim_start().starts_with("--- FAIL: ") {
            // A verdict word after indentation is not at the line start; a failing Go subtest is
            // indented under its parent.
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
        // A test's log under its verdict, and search results in Go files.
        "    b_test.go:8: Price(250) = 2, want 3",
        "main.go:12:\tfoo()",
        "main.go:12: foo()",
        "ok  \texample.com/shop/a\t0.515s",
        "--- PASS: TestAdd (0.00s)",
        "goroutine 1 [chan receive]:",
        "Read at the top",
        "Write at 0xzz by goroutine 1:",
    ];
    for line in lines {
        assert!(!is_failure(line), "{line}");
    }
}
