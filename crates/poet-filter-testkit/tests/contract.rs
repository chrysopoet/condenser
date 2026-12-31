//! The reference implementation passes the contract, and the contract catches a strategy that
//! breaks it.

use poet_filter::{Condensed, Condenser, Format, Options};
use poet_filter_testkit::{condense_contract, keeps_every_failure, Reference};

#[test]
fn the_reference_passes_the_contract() {
    condense_contract(&Reference);
}

#[test]
fn the_reference_keeps_failures_and_marks_the_rest() {
    let output = "one\ntwo\nerror: three\nfour\n";
    let condensed = Reference.condense(output, &Options::new(Format::Plain).with_budget(4));
    assert_eq!(
        condensed.text,
        "[poet-filter: 2 lines dropped from lines 1-2 of the output]\nerror: three\n[poet-filter: 1 lines dropped from lines 4-4 of the output]\n"
    );
    assert_eq!(condensed.dropped_by_budget, 3);
}

#[test]
fn output_that_fits_comes_back_whole() {
    let output = "one\r\ntwo\r\n";
    let condensed = Reference.condense(output, &Options::new(Format::Plain));
    assert_eq!(condensed.text, "one\ntwo\n");
    assert_eq!(condensed.dropped_by_budget, 0);
}

/// A strategy that keeps only the first line: it loses failures.
struct FirstLine;

impl Condenser for FirstLine {
    fn condense(&self, output: &str, options: &Options) -> Condensed {
        let text = output
            .lines()
            .next()
            .map(|line| format!("{line}\n"))
            .unwrap_or_default();
        Condensed {
            lines_out: text.lines().count(),
            text,
            format: options.format,
            lines_in: output.lines().count(),
            dropped_by_rules: 0,
            dropped_by_budget: output.lines().count().saturating_sub(1),
        }
    }
}

#[test]
fn the_contract_catches_a_strategy_that_loses_a_failure() {
    let caught = std::panic::catch_unwind(|| keeps_every_failure(&FirstLine));
    assert!(
        caught.is_err(),
        "the contract passed a strategy that loses failures"
    );
    // The other parts hold for it, so the failure is the one the contract names.
    poet_filter_testkit::counts_add_up(&FirstLine);
}
