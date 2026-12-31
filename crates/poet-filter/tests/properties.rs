//! Properties that hold for any output. Those every strategy must keep are the parts of the
//! condensing port's contract (ADR condensing-port), run here on poet-filter's own strategy.

use poet_filter::{condense, is_failure, Format, Options, Rules};
use poet_filter_testkit::{
    counts_add_up, keeps_every_failure, output, returns_exact_output_unchanged,
};
use proptest::prelude::*;

#[test]
fn never_panics_and_counts_add_up() {
    counts_add_up(&Rules);
}

#[test]
fn every_failure_line_is_kept() {
    keeps_every_failure(&Rules);
}

#[test]
fn exact_and_small_plain_output_are_unchanged() {
    returns_exact_output_unchanged(&Rules);
}

proptest! {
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
