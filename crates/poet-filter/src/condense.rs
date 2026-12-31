//! The one entry point: the rules of the format, then the budget.

use crate::budget::fit;
use crate::format::Format;
use crate::rules::apply;

/// The budget when the caller gives none, in characters: about 60 lines of 60 characters.
pub const DEFAULT_BUDGET: usize = 4000;

/// What to do with an output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// The format, whose rules apply.
    pub format: Format,
    /// The most characters the kept lines may take, apart from failures and markers.
    pub budget: usize,
    /// Where the caller keeps the whole output, named in each marker so a reader can look up
    /// what was dropped. poet-filter writes nothing there.
    pub full_output: Option<String>,
    /// The line number of the output's first line in the file it came from, so markers name
    /// the file's lines. 1 unless the output starts partway through a file.
    pub first_line: usize,
}

impl Options {
    /// The options for `format`, with [`DEFAULT_BUDGET`] and no file of the full output.
    pub fn new(format: Format) -> Options {
        Options {
            format,
            budget: DEFAULT_BUDGET,
            full_output: None,
            first_line: 1,
        }
    }

    /// The same options, numbering the output's first line as `line`.
    pub fn with_first_line(mut self, line: usize) -> Options {
        self.first_line = line;
        self
    }

    /// The same options with another budget.
    pub fn with_budget(mut self, budget: usize) -> Options {
        self.budget = budget;
        self
    }

    /// The same options, naming the file where the caller keeps the whole output.
    pub fn with_full_output(mut self, path: impl Into<String>) -> Options {
        self.full_output = Some(path.into());
        self
    }
}

/// An output after poet-filter, and what it dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condensed {
    /// The text to give the reader. Lines end with `\n`, also where the input had `\r\n`.
    pub text: String,
    /// The format whose rules applied.
    pub format: Format,
    /// The lines of the input.
    pub lines_in: usize,
    /// The lines of `text`, markers included.
    pub lines_out: usize,
    /// The input lines the format's rules dropped.
    pub dropped_by_rules: usize,
    /// The input lines the budget dropped.
    pub dropped_by_budget: usize,
}

/// Condenses `output` by `options`: the rules of the format first, then the budget. Output of
/// [`Format::Exact`] comes back unchanged.
pub fn condense(output: &str, options: &Options) -> Condensed {
    let input: Vec<&str> = output.lines().collect();
    let lines_in = input.len();
    if options.format == Format::Exact {
        return Condensed {
            text: output.to_string(),
            format: options.format,
            lines_in,
            lines_out: lines_in,
            dropped_by_rules: 0,
            dropped_by_budget: 0,
        };
    }
    let (lines, dropped_by_rules) = apply(options.format, &input);
    let fitted = fit(
        options.format,
        lines,
        options.budget,
        options.full_output.as_deref(),
        options.first_line,
    );
    let mut out = Vec::with_capacity(fitted.lines.len() + 1);
    if dropped_by_rules > 0 {
        out.push(rules_note(options.format, dropped_by_rules));
    }
    out.extend(fitted.lines);
    let mut text = out.join("\n");
    if !out.is_empty() && (output.ends_with('\n') || dropped_by_rules > 0 || fitted.dropped > 0) {
        text.push('\n');
    }
    Condensed {
        text,
        format: options.format,
        lines_in,
        lines_out: out.len(),
        dropped_by_rules,
        dropped_by_budget: fitted.dropped,
    }
}

/// The first line of an output whose rules dropped lines: how many, and of what kind.
pub(crate) fn rules_note(format: Format, dropped: usize) -> String {
    let what = match format {
        Format::CargoTest => {
            "cargo's status, count and hint lines, passing tests and their summaries, ignored tests, blank lines"
        }
        Format::Cargo => "cargo's status, count and hint lines and blank lines",
        Format::Go => "go's module download lines and blank lines",
        Format::GoTest => {
            "go's module download lines, passing and skipped tests with their output, passing and empty packages, blank lines"
        }
        Format::Plain => "repeated lines and extra blank lines",
        Format::Runner => "passing test verdicts and extra blank lines",
        // These formats drop no line, so they have no note.
        Format::Grep | Format::Exact | Format::File => "lines",
    };
    let lines = if dropped == 1 { "line" } else { "lines" };
    format!("[poet-filter: {dropped} {lines} dropped: {what}]")
}
