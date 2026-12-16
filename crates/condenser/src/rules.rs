//! The rules of each format: the lines they drop, and the file names they write once.

use crate::format::Format;

/// A line of the output, with its place in the input (from 0), so a marker can say which input
/// lines it stands for.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub text: String,
    pub origin: usize,
}

/// The status words cargo prints, right-aligned, before its messages.
const CARGO_STATUS: [&str; 24] = [
    "Adding",
    "Blocking",
    "Building",
    "Checking",
    "Compiling",
    "Doc-tests",
    "Documenting",
    "Downgrading",
    "Downloaded",
    "Downloading",
    "Finished",
    "Fresh",
    "Generated",
    "Installed",
    "Installing",
    "Locking",
    "Packaging",
    "Removed",
    "Replacing",
    "Running",
    "Unpacking",
    "Updated",
    "Updating",
    "Waiting",
];

/// The lines of `input` after the rules of `format`, and how many lines the rules dropped.
pub(crate) fn apply(format: Format, input: &[&str]) -> (Vec<Line>, usize) {
    let lines = input.iter().enumerate().map(|(origin, text)| Line {
        text: (*text).to_string(),
        origin,
    });
    match format {
        Format::Cargo => drop_lines(lines, |line| is_cargo_status(line) || is_rust_hint(line)),
        Format::CargoTest => drop_lines(lines, |line| {
            is_cargo_status(line)
                || is_rust_hint(line)
                || is_backtrace_hint(line)
                || is_test_noise(line)
        }),
        Format::Grep => (group_by_file(lines.collect()), 0),
        Format::Exact | Format::Plain => (lines.collect(), 0),
    }
}

/// Drops the lines `noise` matches, then the blank lines left in a row, and the blank lines at the
/// start.
fn drop_lines(
    lines: impl Iterator<Item = Line>,
    noise: impl Fn(&str) -> bool,
) -> (Vec<Line>, usize) {
    let mut kept: Vec<Line> = Vec::new();
    let mut dropped = 0;
    for line in lines {
        let blank = line.text.trim().is_empty();
        let after_blank = kept.last().is_none_or(|last| last.text.trim().is_empty());
        if noise(&line.text) || (blank && after_blank) {
            dropped += 1;
        } else {
            kept.push(line);
        }
    }
    (kept, dropped)
}

/// A cargo status line, such as `   Compiling app v0.1.0 (/src/app)`.
fn is_cargo_status(line: &str) -> bool {
    if !line.starts_with(' ') {
        return false;
    }
    let trimmed = line.trim_start();
    CARGO_STATUS.iter().any(|word| {
        trimmed
            .strip_prefix(word)
            .is_some_and(|rest| rest.starts_with(' ') || rest.is_empty())
    })
}

/// A line the compiler or a lint adds after an error or a warning, and that only points elsewhere:
/// `For more information about this error, try `rustc --explain E0277`.` and the link to a lint's
/// documentation, `= help: for further information visit https://rust-lang.github.io/...`.
fn is_rust_hint(line: &str) -> bool {
    let line = line.trim();
    if let Some(rest) =
        line.strip_prefix("For more information about this error, try `rustc --explain ")
    {
        let Some(code) = rest.strip_suffix("`.") else {
            return false;
        };
        return code.len() > 1
            && code.starts_with('E')
            && code[1..].chars().all(|c| c.is_ascii_digit());
    }
    line.strip_prefix("= help: for further information visit https://rust-lang.github.io/")
        .is_some()
}

/// The note a panicking test prints about the backtrace variable, after its message.
fn is_backtrace_hint(line: &str) -> bool {
    line.trim() == "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace"
}

/// A line of a test run that carries no decision: a test that passed or was ignored, the count
/// of tests about to run, and the summary of a binary that had no tests.
fn is_test_noise(line: &str) -> bool {
    let line = line.trim_end();
    if line.starts_with("test result: ") {
        return line.starts_with("test result: ok. 0 passed; 0 failed;");
    }
    if let Some(rest) = line.strip_prefix("test ") {
        return rest.ends_with(" ... ok")
            || rest.ends_with(" ... ignored")
            || rest.contains(" ... ignored, ");
    }
    if let Some(rest) = line.strip_prefix("running ") {
        let count = rest
            .strip_suffix(" tests")
            .or_else(|| rest.strip_suffix(" test"));
        return count.is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    }
    // nextest: `        PASS [   0.004s] app parse::reads_a_line`.
    if line.trim_start().starts_with("PASS [") {
        return true;
    }
    is_progress_dots(line)
}

/// A progress line of `cargo test -q`: one dot per passing test, optionally followed by a count
/// such as ` 16/31`. A failure prints its own letter, so any other character keeps the line.
fn is_progress_dots(line: &str) -> bool {
    let line = line.trim();
    let dots = line.split_once(' ').map_or(line, |(dots, count)| {
        let is_count = count.split_once('/').is_some_and(|(done, total)| {
            !done.is_empty()
                && !total.is_empty()
                && done.chars().all(|c| c.is_ascii_digit())
                && total.chars().all(|c| c.is_ascii_digit())
        });
        if is_count {
            dots
        } else {
            ""
        }
    });
    !dots.is_empty() && dots.chars().all(|c| c == '.')
}

/// The file name and the rest of a search result line `path:12:text`.
fn grep_parts(line: &str) -> Option<(&str, &str)> {
    let (path, rest) = line.split_once(':')?;
    if path.is_empty() || path.starts_with(' ') {
        return None;
    }
    let (number, _) = rest.split_once(':')?;
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((path, rest))
}

/// Writes a file name once, above two or more matching lines in a row that name it. Nothing is
/// dropped: each line keeps its number and its text.
fn group_by_file(lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let Some((path, _)) = grep_parts(&lines[i].text) else {
            out.push(lines[i].clone());
            i += 1;
            continue;
        };
        let mut end = i + 1;
        while end < lines.len() && grep_parts(&lines[end].text).is_some_and(|(p, _)| p == path) {
            end += 1;
        }
        if end - i < 2 {
            out.push(lines[i].clone());
        } else {
            out.push(Line {
                text: format!("{path}:"),
                origin: lines[i].origin,
            });
            for line in &lines[i..end] {
                let (_, rest) = grep_parts(&line.text).expect("matched above");
                out.push(Line {
                    text: rest.to_string(),
                    origin: line.origin,
                });
            }
        }
        i = end;
    }
    out
}
