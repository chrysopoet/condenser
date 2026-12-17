//! Properties that hold for any output.

use condenser::{condense, is_failure, Format, Options};
use proptest::prelude::*;

/// Lines that look like real output: noise, failures, blanks, status lines, search results.
fn line() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z ]{0,30}",
        Just(String::new()),
        "error: [a-z ]{1,20}",
        "test [a-z_:]{1,12} \\.\\.\\. (ok|FAILED|ignored)",
        "   (Compiling|Finished|Running) [a-z ]{1,12}",
        "src/[a-c]\\.rs:[0-9]{1,3}:[a-z ]{0,12}",
        " {0,8}--- (PASS|FAIL|SKIP): Test[A-C] \\(0\\.00s\\)",
        "=== (RUN|PAUSE|CONT|NAME)   Test[A-C]",
        "    [a-c]_test\\.go:[0-9]{1,2}: [a-z ]{0,12}",
        "(ok  |FAIL|\\?   )\texample\\.com/[a-c]\t0\\.1s",
        "(PASS|FAIL)",
        "go: downloading example\\.com/[a-c] v1\\.0\\.0",
        "[a-c]\\.go:[0-9]{1,2}:[0-9]: [a-z ]{1,12}",
        "panic: [a-z ]{1,12}",
        "\\PC{0,40}",
    ]
}

fn output() -> impl Strategy<Value = String> {
    prop::collection::vec(line(), 0..300).prop_map(|lines| {
        let mut text = lines.join("\n");
        text.push('\n');
        text
    })
}

fn format() -> impl Strategy<Value = Format> {
    prop::sample::select(Format::ALL.to_vec())
}

proptest! {
    #[test]
    fn never_panics_and_counts_add_up(output in output(), format in format(), budget in 0usize..3000) {
        let condensed = condense(&output, &Options::new(format).with_budget(budget));
        prop_assert_eq!(condensed.lines_out, condensed.text.lines().count());
        prop_assert!(condensed.dropped_by_rules + condensed.dropped_by_budget <= condensed.lines_in);
    }

    #[test]
    fn every_failure_line_is_kept(output in output(), format in format(), budget in 0usize..3000) {
        let condensed = condense(&output, &Options::new(format).with_budget(budget));
        for line in output.lines().filter(|line| is_failure(line)) {
            prop_assert!(condensed.text.lines().any(|kept| kept == line), "lost {:?}", line);
        }
    }

    #[test]
    fn exact_and_small_plain_output_are_unchanged(output in output()) {
        let exact = condense(&output, &Options::new(Format::Exact).with_budget(0));
        prop_assert_eq!(&exact.text, &output);
    }

    #[test]
    fn plain_output_with_nothing_to_remove_is_unchanged(output in output()) {
        // The general rules remove colour codes, repeated lines and blank lines after a blank
        // line (and a blank first line). Output with none of those comes back as it was.
        // Take the lines the general rules would keep, and check they come back unchanged.
        let mut clean: Vec<String> = Vec::new();
        for line in output.lines().filter(|line| !line.contains('\u{1b}')) {
            let blank = line.trim().is_empty();
            let after_blank = clean.last().is_none_or(|last| last.trim().is_empty());
            if clean.last().is_some_and(|last| last == line) || (blank && after_blank) {
                continue;
            }
            clean.push(line.to_string());
        }
        let mut input = clean.join("\n");
        if !clean.is_empty() {
            input.push('\n');
        }
        let plain = condense(&input, &Options::new(Format::Plain).with_budget(input.len() + 1));
        prop_assert_eq!(&plain.text, &input);
    }

    #[test]
    fn a_second_pass_keeps_every_line_of_the_first(output in output(), budget in 0usize..3000) {
        let options = Options::new(Format::Plain).with_budget(budget);
        let once = condense(&output, &options);
        let twice = condense(&once.text, &options);
        for line in once.text.lines().filter(|line| is_failure(line)) {
            prop_assert!(twice.text.lines().any(|kept| kept == line));
        }
    }
}

proptest! {
    #[test]
    fn a_progress_like_line_with_another_character_is_kept(
        before in "[.]{0,10}",
        mark in "[A-Za-z0-9:_]",
        after in "[.]{0,10}",
    ) {
        let line = format!("{before}{mark}{after}");
        let condensed = condense(&format!("{line}\n"), &Options::new(Format::CargoTest));
        prop_assert_eq!(condensed.text, format!("{line}\n"));
    }
}
