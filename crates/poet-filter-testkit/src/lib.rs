//! The tests' side of poet-filter's condensing port (ADR condensing-port): [`Reference`], the simplest correct
//! strategy, and [`condense_contract`], what every [`Condenser`] must do. A new strategy is judged
//! by running the contract on it, and by comparing it with [`Reference`]. Never shipped.
//!
//! ```
//! use poet_filter::Rules;
//! use poet_filter_testkit::{condense_contract, Reference};
//!
//! condense_contract(&Rules);
//! condense_contract(&Reference);
//! ```
#![warn(missing_docs)]

use poet_filter::{is_failure, Condensed, Condenser, Format, Options};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestRng, TestRunner};

/// One line that looks like real output: noise, failures, blanks, status lines, test verdicts,
/// search results, and any printable text.
pub fn line() -> impl Strategy<Value = String> {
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

/// An output of up to 300 such lines, each ending with `\n`.
pub fn output() -> impl Strategy<Value = String> {
    prop::collection::vec(line(), 0..300).prop_map(|lines| {
        let mut text = lines.join("\n");
        text.push('\n');
        text
    })
}

/// Any format.
pub fn format() -> impl Strategy<Value = Format> {
    prop::sample::select(Format::ALL.to_vec())
}

/// Runs `check` on generated output of every format and a budget below 3000 characters, with a
/// fixed seed, so every run sees the same cases. Panics with the first case that fails.
fn each_case(
    check: impl Fn(&str, &Options, &Condensed) -> Result<(), TestCaseError>,
    strategy: &impl Condenser,
) {
    let config = Config {
        failure_persistence: None,
        ..Config::default()
    };
    let mut runner =
        TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha));
    runner
        .run(
            &(output(), format(), 0usize..3000),
            |(output, format, budget)| {
                let options = Options::new(format).with_budget(budget);
                let condensed = strategy.condense(&output, &options);
                check(&output, &options, &condensed)
            },
        )
        .unwrap_or_else(|error| panic!("{error}"));
}

/// Nothing panics, and the counts add up: the lines in are the input's, the lines out are the
/// text's, no more lines are dropped than came in, and the format is the one asked for.
pub fn counts_add_up(strategy: &impl Condenser) {
    each_case(
        |output, options, condensed| {
            prop_assert_eq!(condensed.lines_in, output.lines().count());
            prop_assert_eq!(condensed.lines_out, condensed.text.lines().count());
            prop_assert!(
                condensed.dropped_by_rules + condensed.dropped_by_budget <= condensed.lines_in
            );
            prop_assert_eq!(condensed.format, options.format);
            Ok(())
        },
        strategy,
    );
}

/// Every failure line of the input is a line of the result, whatever the budget.
pub fn keeps_every_failure(strategy: &impl Condenser) {
    each_case(
        |output, _, condensed| {
            for line in output.lines().filter(|line| is_failure(line)) {
                prop_assert!(
                    condensed.text.lines().any(|kept| kept == line),
                    "lost {:?}",
                    line
                );
            }
            Ok(())
        },
        strategy,
    );
}

/// Output of [`Format::Exact`] comes back unchanged, even with no budget.
pub fn returns_exact_output_unchanged(strategy: &impl Condenser) {
    each_case(
        |output, _, _| {
            let exact = strategy.condense(output, &Options::new(Format::Exact).with_budget(0));
            prop_assert_eq!(&exact.text, output);
            prop_assert_eq!(exact.dropped_by_rules + exact.dropped_by_budget, 0);
            Ok(())
        },
        strategy,
    );
}

/// Everything a [`Condenser`] must do. Panics, naming the case, when `strategy` fails one part.
pub fn condense_contract(strategy: &impl Condenser) {
    counts_add_up(strategy);
    keeps_every_failure(strategy);
    returns_exact_output_unchanged(strategy);
}

/// The simplest correct strategy: output that fits the budget comes back whole; otherwise every
/// failure line is kept and each run of other lines becomes one marker. It applies no rule and
/// keeps no context, so it is plainly right and plainly worse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reference;

impl Condenser for Reference {
    fn condense(&self, output: &str, options: &Options) -> Condensed {
        let lines: Vec<&str> = output.lines().collect();
        let whole = |text: String| Condensed {
            text,
            format: options.format,
            lines_in: lines.len(),
            lines_out: lines.len(),
            dropped_by_rules: 0,
            dropped_by_budget: 0,
        };
        if options.format == Format::Exact {
            return whole(output.to_string());
        }
        let ending = if output.ends_with('\n') && !lines.is_empty() {
            "\n"
        } else {
            ""
        };
        if lines.iter().map(|line| line.len() + 1).sum::<usize>() <= options.budget {
            return whole(lines.join("\n") + ending);
        }
        let place = options.full_output.as_deref().unwrap_or("the output");
        let mut out = Vec::new();
        let mut dropped = 0;
        let mut i = 0;
        while i < lines.len() {
            if is_failure(lines[i]) {
                out.push(lines[i].to_string());
                i += 1;
                continue;
            }
            let start = i;
            while i < lines.len() && !is_failure(lines[i]) {
                i += 1;
            }
            dropped += i - start;
            out.push(format!(
                "[poet-filter: {} lines dropped from lines {}-{} of {place}]",
                i - start,
                start + 1,
                i
            ));
        }
        Condensed {
            text: out.join("\n") + "\n",
            format: options.format,
            lines_in: lines.len(),
            lines_out: out.len(),
            dropped_by_rules: 0,
            dropped_by_budget: dropped,
        }
    }
}
