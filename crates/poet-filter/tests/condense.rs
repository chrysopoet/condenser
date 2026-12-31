//! The rules of each format, and the budget.

use poet_filter::{condense, Format, Options};

fn lines(count: usize, prefix: &str) -> String {
    (1..=count).map(|i| format!("{prefix} {i}\n")).collect()
}

#[test]
fn budget_counts_unicode_scalars_and_line_breaks() {
    for symbol in ["x", "é", "界", "🦀", "e\u{301}"] {
        let line = symbol.repeat(100);
        let input = format!("{line}\r\n");
        let budget = line.chars().count() + 1;
        let plain = Options::new(Format::Plain);
        let exact = condense(&input, &plain.with_budget(budget));
        assert_eq!(exact.text, format!("{line}\n"));
        let clipped = condense(&input, &Options::new(Format::Plain).with_budget(100));
        let prefix: String = line.chars().take(50).collect();
        let omitted = line.chars().count() - 50;
        assert_eq!(
            clipped.text,
            format!("{prefix} [poet-filter: {omitted} characters dropped]\n")
        );
        let failure = format!("error: {line}\n");
        let kept = condense(&failure, &Options::new(Format::Plain).with_budget(0));
        assert_eq!(kept.text, failure);
    }
}

#[test]
fn output_under_the_budget_is_unchanged() {
    let output = "one\ntwo\n\nthree\n";
    let condensed = condense(output, &Options::new(Format::Plain));
    assert_eq!(condensed.text, output);
    assert_eq!(condensed.lines_in, 4);
    assert_eq!(condensed.lines_out, 4);
    assert_eq!(condensed.dropped_by_rules + condensed.dropped_by_budget, 0);
}

#[test]
fn output_without_a_last_newline_keeps_none() {
    let condensed = condense("one\ntwo", &Options::new(Format::Plain));
    assert_eq!(condensed.text, "one\ntwo");
}

#[test]
fn empty_output_stays_empty() {
    let condensed = condense("", &Options::new(Format::CargoTest));
    assert_eq!(condensed.text, "");
    assert_eq!(condensed.lines_out, 0);
}

#[test]
fn exact_output_is_never_cut() {
    let output = lines(5000, "line");
    let condensed = condense(&output, &Options::new(Format::Exact).with_budget(10));
    assert_eq!(condensed.text, output);
    assert_eq!(condensed.dropped_by_budget, 0);
}

#[test]
fn cargo_drops_its_status_lines_and_says_so() {
    let output = "   Compiling app v0.1.0 (/src/app)\n    Checking dep v1.0.0\nwarning: unused variable: `x`\n --> src/lib.rs:1:5\n    Finished `dev` profile in 0.1s\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(
        condensed.text,
        "[poet-filter: 3 lines dropped: cargo's status, count and hint lines and blank lines]\nwarning: unused variable: `x`\n --> src/lib.rs:1:5\n"
    );
    assert_eq!(condensed.dropped_by_rules, 3);
}

#[test]
fn a_status_word_in_a_message_is_kept() {
    let output = "Compiling is slow\nerror: Finished early\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(condensed.text, output);
}

#[test]
fn cargo_test_drops_passing_and_ignored_tests_and_empty_binaries() {
    let output = "\nrunning 3 tests\ntest a ... ok\ntest b ... ignored\ntest c ... ignored, slow\ntest d ... FAILED\n\ntest result: FAILED. 1 passed; 1 failed\n\nrunning 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored\n\n";
    let condensed = condense(output, &Options::new(Format::CargoTest));
    let kept: Vec<&str> = condensed.text.lines().skip(1).collect();
    assert_eq!(
        kept,
        [
            "test d ... FAILED",
            "",
            "test result: FAILED. 1 passed; 1 failed",
            ""
        ]
    );
    assert_eq!(condensed.dropped_by_rules, 9);
    assert_eq!(condensed.lines_in, 13);
}

#[test]
fn grep_writes_a_file_name_once_above_two_or_more_matches() {
    let output =
        "src/a.rs:1:fn a() {}\nsrc/a.rs:7:fn b() {}\nsrc/b.rs:3:fn c() {}\nBinary file x matches\n";
    let condensed = condense(output, &Options::new(Format::Grep));
    assert_eq!(
        condensed.text,
        "src/a.rs:\n1:fn a() {}\n7:fn b() {}\nsrc/b.rs:3:fn c() {}\nBinary file x matches\n"
    );
    assert_eq!(condensed.dropped_by_rules, 0);
}

#[test]
fn the_budget_keeps_head_and_tail_and_marks_the_middle() {
    let output = lines(1000, "line");
    let condensed = condense(&output, &Options::new(Format::Plain).with_budget(200));
    let text = &condensed.text;
    assert!(text.starts_with("line 1\nline 2\n"), "{text}");
    assert!(text.ends_with("line 999\nline 1000\n"), "{text}");
    let marker = text
        .lines()
        .find(|line| line.starts_with("[poet-filter: "))
        .expect("a marker");
    assert!(marker.contains("lines dropped from lines"), "{marker}");
    assert_eq!(
        condensed.dropped_by_budget + condensed.lines_out - 1,
        1000,
        "every input line is kept or counted in the marker"
    );
    assert!(text.len() < 300, "{}", text.len());
}

#[test]
fn the_budget_keeps_a_failure_and_its_block() {
    let mut output = lines(500, "noise");
    output.push_str("\nerror: it broke\n  at step 3\n  at step 4\n\n");
    output.push_str(&lines(500, "more"));
    let condensed = condense(&output, &Options::new(Format::Plain).with_budget(200));
    for line in ["error: it broke", "  at step 3", "  at step 4"] {
        assert!(condensed.text.lines().any(|l| l == line), "{line}");
    }
}

#[test]
fn a_marker_names_the_file_of_the_full_output() {
    let output = lines(1000, "line");
    let options = Options::new(Format::Plain)
        .with_budget(200)
        .with_full_output("/tmp/full.log");
    let condensed = condense(&output, &options);
    assert!(
        condensed.text.contains("dropped from lines 14-")
            && condensed.text.contains("of /tmp/full.log]"),
        "{}",
        condensed.text
    );
}

#[test]
fn a_short_run_is_kept_rather_than_marked() {
    let mut output = lines(400, "noise");
    output.push_str("error: one\n\nerror: two\n");
    output.push_str(&lines(400, "noise"));
    let condensed = condense(&output, &Options::new(Format::Plain).with_budget(100));
    assert!(
        condensed.text.contains("error: one\n\nerror: two\n"),
        "{}",
        condensed.text
    );
}

#[test]
fn a_long_first_line_is_cut_inside_the_line() {
    let output = format!("{}\nend\n", "x".repeat(10_000));
    let condensed = condense(&output, &Options::new(Format::Plain).with_budget(100));
    let first = condensed.text.lines().next().unwrap();
    assert!(
        first.ends_with("[poet-filter: 9950 characters dropped]"),
        "{first}"
    );
}

#[test]
fn a_long_failure_line_is_never_cut() {
    let line = format!("error: {}", "x".repeat(10_000));
    let output = format!("{line}\nend\n");
    let condensed = condense(&output, &Options::new(Format::Plain).with_budget(100));
    assert!(condensed.text.lines().any(|l| l == line));
}

#[test]
fn crlf_line_ends_become_lf() {
    let condensed = condense("a\r\nb\r\n", &Options::new(Format::Plain));
    assert_eq!(condensed.text, "a\nb\n");
}

#[test]
fn cargo_test_quiet_drops_progress_dots_and_keeps_the_failure() {
    // Real `cargo test -q` output with 31 tests, one of them broken.
    let output = "\nrunning 31 tests\n................ 16/31\n...............\ntests::broken --- FAILED\n\nfailures:\n\n---- tests::broken stdout ----\nthread 'tests::broken' panicked at src/lib.rs:9:5:\nassertion failed\n\nfailures:\n    tests::broken\n\ntest result: FAILED. 30 passed; 1 failed; 0 ignored\n";
    let condensed = condense(output, &Options::new(Format::CargoTest));
    let kept: Vec<&str> = condensed.text.lines().collect();
    assert!(kept.contains(&"tests::broken --- FAILED"));
    assert!(kept.contains(&"thread 'tests::broken' panicked at src/lib.rs:9:5:"));
    assert!(!kept.iter().any(|line| line.contains("....")), "{kept:?}");
    assert!(
        !kept.iter().any(|line| line.starts_with("running ")),
        "{kept:?}"
    );
}

#[test]
fn a_line_with_a_letter_among_dots_is_kept() {
    let output = "..F..\n.... 4/5\n.x.. 4/5\n..... 5/x\n...\n";
    let condensed = condense(output, &Options::new(Format::CargoTest));
    let kept: Vec<&str> = condensed.text.lines().skip(1).collect();
    assert_eq!(kept, ["..F..", ".x.. 4/5", "..... 5/x"]);
    assert_eq!(condensed.dropped_by_rules, 2);
}

#[test]
fn cargo_drops_the_hint_lines_after_an_error_and_a_lint() {
    let output = "warning: useless use of `vec!`\n  = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#useless_vec\nerror[E0277]: cannot add `&str` to `u32`\nFor more information about this error, try `rustc --explain E0277`.\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(
        condensed.text,
        "[poet-filter: 2 lines dropped: cargo's status, count and hint lines and blank lines]\nwarning: useless use of `vec!`\nerror[E0277]: cannot add `&str` to `u32`\n"
    );
    assert_eq!(condensed.dropped_by_rules, 2);
}

#[test]
fn a_hint_look_alike_is_kept() {
    let output = "For more information about this error, try `rustc --explain` with a code.\n  = help: for further information visit the docs\nFor more information about this error, try `rustc --explain X1`.\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(condensed.text, output);
}

#[test]
fn cargo_test_drops_the_backtrace_note_after_a_panic() {
    let output = "thread 'a' panicked at src/lib.rs:1:1:\nboom\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let condensed = condense(output, &Options::new(Format::CargoTest));
    assert_eq!(
        condensed.text,
        "[poet-filter: 1 line dropped: cargo's status, count and hint lines, passing tests and their summaries, ignored tests, blank lines]\nthread 'a' panicked at src/lib.rs:1:1:\nboom\n"
    );
}

#[test]
fn cargo_drops_the_warning_counts_the_wait_and_the_explanation_lists() {
    let output = "warning: unused variable: `b`\n --> src/lib.rs:7:9\nwarning: `more` (lib) generated 2 warnings (run `cargo fix --lib -p more` to apply 2 suggestions)\nwarning: `more` (lib test) generated 2 warnings (2 duplicates)\nwarning: build failed, waiting for other jobs to finish...\nSome errors have detailed explanations: E0277, E0308.\nFor more information about an error, try `rustc --explain E0308`.\nwarning: `more` (lib) generated lots of warnings\nerror: could not compile `more` (lib) due to 1 previous error; 2 warnings emitted\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(
        condensed.text,
        "[poet-filter: 5 lines dropped: cargo's status, count and hint lines and blank lines]\nwarning: unused variable: `b`\n --> src/lib.rs:7:9\nwarning: `more` (lib) generated lots of warnings\nerror: could not compile `more` (lib) due to 1 previous error; 2 warnings emitted\n"
    );
}

#[test]
fn a_list_of_explanations_with_a_code_that_is_not_one_is_kept() {
    let output = "Some errors have detailed explanations: E0277, nope.\nSome errors have detailed explanations: E0277\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(condensed.text, output);
}

#[test]
fn cargo_test_drops_passing_summaries_and_the_nextest_start_but_keeps_a_failure() {
    let output = "    Starting 3 tests across 1 binary\ntest result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";
    let condensed = condense(output, &Options::new(Format::CargoTest));
    assert_eq!(
        condensed.text,
        "[poet-filter: 2 lines dropped: cargo's status, count and hint lines, passing tests and their summaries, ignored tests, blank lines]\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n"
    );
}

#[test]
fn cargo_run_drops_the_backtrace_note_after_a_panic_and_keeps_the_panic() {
    let output = "     Running `target/debug/more2`\n\nthread 'main' (1) panicked at src/main.rs:10:21:\nindex out of bounds: the len is 0 but the index is 0\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let condensed = condense(output, &Options::new(Format::Cargo));
    assert_eq!(
        condensed.text,
        "[poet-filter: 3 lines dropped: cargo's status, count and hint lines and blank lines]\nthread 'main' (1) panicked at src/main.rs:10:21:\nindex out of bounds: the len is 0 but the index is 0\n"
    );
}

#[test]
fn any_output_loses_its_colour_codes_repeats_and_blank_runs() {
    let output = "\u{1b}[31merror\u{1b}[0m: bad\nsame\nsame\n\n\n\u{1b}]8;;https://x\u{7}link\u{1b}]8;;\u{7}\nend\n";
    let condensed = condense(output, &Options::new(Format::Plain));
    assert_eq!(
        condensed.text,
        "[poet-filter: 2 lines dropped: repeated lines and extra blank lines]\nerror: bad\nsame\n\nlink\nend\n"
    );
    assert_eq!(condensed.dropped_by_rules, 2);
}

#[test]
fn an_escape_that_is_not_a_sequence_is_kept() {
    // `ESC [` followed by a byte outside 0x20 to 0x7e ends no sequence, so the byte is kept.
    let output = "a\u{1b}[\u{7f}b\n";
    let condensed = condense(output, &Options::new(Format::Plain));
    assert_eq!(condensed.text, "a\u{7f}b\n");
}

#[test]
fn garbage_input_never_panics_and_only_loses_escape_codes() {
    // A deterministic generator over a mix of bytes that matter to the escape rules.
    let alphabet = [
        '\u{1b}', '[', ']', '\\', '\u{7}', ';', '1', 'm', 'a', ' ', '\n', 'x', '\u{40}', '\u{20}',
    ];
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..2000 {
        let mut input = String::new();
        for _ in 0..40 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            input.push(alphabet[(state >> 33) as usize % alphabet.len()]);
        }
        let condensed = condense(&input, &Options::new(Format::Plain));
        assert!(condensed.lines_out <= condensed.lines_in + 1);
        assert!(!condensed.text.contains('\u{1b}'));
    }
}

#[test]
fn cargo_and_grep_lose_their_colour_codes_before_their_rules() {
    let build =
        "\u{1b}[1m\u{1b}[33mwarning\u{1b}[0m: unused\n\u{1b}[1m   Compiling\u{1b}[0m x v0.1.0\n";
    let condensed = condense(build, &Options::new(Format::Cargo));
    assert_eq!(
        condensed.text,
        "[poet-filter: 1 line dropped: cargo's status, count and hint lines and blank lines]\nwarning: unused\n"
    );
    let search = "\u{1b}[35ma.rs\u{1b}[0m:\u{1b}[32m1\u{1b}[0m:x\na.rs:2:y\n";
    let condensed = condense(search, &Options::new(Format::Grep));
    assert_eq!(condensed.text, "a.rs:\n1:x\n2:y\n");
}

#[test]
fn exact_output_keeps_its_colour_codes() {
    let output = "\u{1b}[31mred\u{1b}[0m\n";
    let condensed = condense(output, &Options::new(Format::Exact));
    assert_eq!(condensed.text, output);
}

fn plain(output: &str) -> String {
    condense(output, &Options::new(Format::Plain)).text
}

#[test]
fn a_short_escape_is_removed_whole() {
    assert_eq!(plain("a\u{1b}7b\u{1b}cc\n"), "abc\n");
    assert_eq!(plain("a\u{1b}(Bb\u{1b}%Gc\n"), "abc\n");
}

#[test]
fn a_control_string_ends_at_a_bell_or_a_string_terminator() {
    assert_eq!(plain("a\u{1b}Pq1\u{1b}\\b\n"), "ab\n");
    assert_eq!(plain("a\u{1b}_x\u{7}b\n"), "ab\n");
    assert_eq!(plain("a\u{1b}]0;title\u{1b}\\b\n"), "ab\n");
}

#[test]
fn cancel_and_substitute_abandon_a_control_string() {
    assert_eq!(plain("a\u{1b}]0;ti\u{18}b\n"), "a\u{18}b\n");
    assert_eq!(plain("a\u{1b}]0;ti\u{1a}b\n"), "a\u{1a}b\n");
}

#[test]
fn cancel_and_substitute_abandon_a_control_sequence() {
    assert_eq!(plain("a\u{1b}[3\u{18}b\n"), "a\u{18}b\n");
    assert_eq!(plain("a\u{1b}[3\u{1a}b\n"), "a\u{1a}b\n");
}

#[test]
fn grep_keeps_a_go_diagnostic_whole() {
    let output = "a.go:1:2: undefined: x\na.go:3:4: undefined: y\n";
    let condensed = condense(output, &Options::new(Format::Grep));
    assert_eq!(condensed.text, output);
}

#[test]
fn go_drops_module_downloads_and_keeps_what_was_found() {
    let output = "go: downloading github.com/google/go-cmp v0.6.0\ngo: finding module for package example.com/m/p\ngo: found example.com/m/p in example.com/m v1.0.0\ngo: downloading is slow today\n# example.com/dl\n./main.go:9:44: undefined: undefinedCall\n";
    let condensed = condense(output, &Options::new(Format::Go));
    assert_eq!(
        condensed.text,
        "[poet-filter: 2 lines dropped: go's module download lines and blank lines]\ngo: found example.com/m/p in example.com/m v1.0.0\ngo: downloading is slow today\n# example.com/dl\n./main.go:9:44: undefined: undefinedCall\n"
    );
}

#[test]
fn go_test_drops_passing_and_empty_packages_and_keeps_a_failure() {
    let output = "ok  \texample.com/a\t0.5s\n?   \texample.com/c\t[no test files]\n\texample.com/d\t\tcoverage: 0.0% of statements\n--- FAIL: TestPrice (0.00s)\n    b_test.go:8: Price(250) = 2, want 3\nFAIL\nFAIL\texample.com/b\t0.5s\nok  \texample.com/e\t(cached)\n";
    let condensed = condense(output, &Options::new(Format::GoTest));
    assert_eq!(
        condensed.text,
        "[poet-filter: 4 lines dropped: go's module download lines, passing and skipped tests with their output, passing and empty packages, blank lines]\n--- FAIL: TestPrice (0.00s)\n    b_test.go:8: Price(250) = 2, want 3\nFAIL\nFAIL\texample.com/b\t0.5s\n"
    );
}

#[test]
fn go_test_verbose_drops_the_output_of_passing_tests_only() {
    let output = "=== RUN   TestA\n    a_test.go:3: setting up\n--- PASS: TestA (0.00s)\n=== RUN   TestB\n=== RUN   TestB/one\n    b_test.go:9: got 1\n--- FAIL: TestB (0.00s)\n    --- FAIL: TestB/one (0.00s)\n=== RUN   TestC\n    c_test.go:2: no database\n--- SKIP: TestC (0.00s)\nFAIL\nFAIL\texample.com/b\t0.1s\n";
    let condensed = condense(output, &Options::new(Format::GoTest));
    assert_eq!(
        condensed.text,
        "[poet-filter: 7 lines dropped: go's module download lines, passing and skipped tests with their output, passing and empty packages, blank lines]\n=== RUN   TestB/one\n    b_test.go:9: got 1\n--- FAIL: TestB (0.00s)\n    --- FAIL: TestB/one (0.00s)\nFAIL\nFAIL\texample.com/b\t0.1s\n"
    );
}

#[test]
fn go_test_judges_a_test_by_its_verdict_in_its_own_package() {
    // TestA passes in package a and fails in package b: only package a's output is dropped.
    let output = "=== RUN   TestA\n    a_test.go:3: in a\n--- PASS: TestA (0.00s)\nPASS\nok  \texample.com/a\t0.1s\n=== RUN   TestA\n    a_test.go:3: in b\n--- FAIL: TestA (0.00s)\nFAIL\nFAIL\texample.com/b\t0.1s\n";
    let condensed = condense(output, &Options::new(Format::GoTest));
    assert!(!condensed.text.contains("in a"));
    assert!(condensed
        .text
        .contains("=== RUN   TestA\n    a_test.go:3: in b\n"));
}

#[test]
fn go_test_keeps_the_output_of_a_passing_test_that_holds_a_failure_line() {
    let output = "=== RUN   TestBuild\npanic: recovered and reported\n--- PASS: TestBuild (0.00s)\nPASS\nok  \texample.com/a\t0.1s\n";
    let condensed = condense(output, &Options::new(Format::GoTest));
    assert!(condensed
        .text
        .contains("=== RUN   TestBuild\npanic: recovered and reported\n"));
}

#[test]
fn a_parameter_after_an_intermediate_ends_a_control_sequence() {
    // `ESC [ space 1 m`: the intermediate comes before the parameter, so the sequence ends at
    // the `1`, which is kept.
    assert_eq!(plain("a\u{1b}[ 1mb\n"), "a1mb\n");
}
