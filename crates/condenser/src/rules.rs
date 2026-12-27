//! The rules of each format: the lines they drop, and the file names they write once.

use crate::failure::is_failure;
use crate::format::Format;

/// A line of the output, with its place in the input (from 0), so a marker can say which input
/// lines it stands for.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub text: String,
    pub origin: usize,
}

/// The status words cargo prints, right-aligned, before its messages.
const CARGO_STATUS: [&str; 25] = [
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
    "Starting",
    "Unpacking",
    "Updated",
    "Updating",
    "Waiting",
];

/// The lines of `input` after the rules of `format`, and how many lines the rules dropped.
pub(crate) fn apply(format: Format, input: &[&str]) -> (Vec<Line>, usize) {
    // Colour and cursor codes are removed from every format but `exact`, which is never changed.
    let unchanged = input.iter().enumerate().map(|(origin, text)| Line {
        text: (*text).to_string(),
        origin,
    });
    let lines = unchanged.clone().map(|mut line| {
        line.text = strip_escape_codes(&line.text);
        line
    });
    match format {
        Format::Cargo => drop_lines(lines, |line| {
            is_cargo_noise(line) || is_backtrace_hint(line)
        }),
        Format::CargoTest => drop_lines(lines, |line| {
            is_cargo_noise(line) || is_backtrace_hint(line) || is_test_noise(line)
        }),
        Format::Go => drop_lines(lines, is_go_noise),
        Format::GoTest => go_test(lines.collect()),
        Format::Runner => drop_lines(lines, is_passing_verdict),
        Format::Grep => (group_by_file(lines.collect()), 0),
        Format::Plain => general(lines),
        Format::Exact | Format::File => (unchanged.collect(), 0),
    }
}

/// The rules for any output, which know nothing of its meaning: colour and cursor codes are
/// removed, a line that repeats the one before it is dropped, and so are the blank lines after a
/// blank line. Each rule is a fact of the text's structure, so none guesses at what a line says.
fn general(lines: impl Iterator<Item = Line>) -> (Vec<Line>, usize) {
    let mut kept: Vec<Line> = Vec::new();
    let mut dropped = 0;
    for mut line in lines {
        line.text = strip_escape_codes(&line.text);
        let blank = line.text.trim().is_empty();
        let after_blank = kept.last().is_none_or(|last| last.text.trim().is_empty());
        let repeats = kept.last().is_some_and(|last| last.text == line.text);
        if repeats || (blank && after_blank) {
            dropped += 1;
        } else {
            kept.push(line);
        }
    }
    (kept, dropped)
}

/// The text with its terminal escape sequences removed (ECMA-48): a control sequence (`ESC [`
/// parameters, intermediates and one final byte), a command or control string (`ESC ]` and the
/// like, up to a bell or `ESC \`) and a short escape (`ESC 7`, `ESC ( B`). A bare escape byte is
/// removed; any other character is kept, and a sequence cut off by the end of the text keeps what
/// came before it.
pub(crate) fn strip_escape_codes(text: &str) -> String {
    if !text.contains('\u{1b}') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('[') => {
                chars.next();
                // Parameter bytes (0x30 to 0x3f), intermediate bytes (0x20 to 0x2f), then one
                // final byte (0x40 to 0x7e), in that order. Any other character ends the
                // sequence early, and is kept.
                while chars
                    .next_if(|next| ('\u{30}'..='\u{3f}').contains(next))
                    .is_some()
                {}
                while chars
                    .next_if(|next| ('\u{20}'..='\u{2f}').contains(next))
                    .is_some()
                {}
                chars.next_if(|next| ('\u{40}'..='\u{7e}').contains(next));
            }
            // A command or control string: OSC, DCS, SOS, PM, APC.
            Some(']' | 'P' | 'X' | '^' | '_') => {
                chars.next();
                // It ends at a bell or `ESC \`. CAN and SUB cancel it, and are kept.
                while let Some(next) = chars.next_if(|next| !matches!(next, '\u{18}' | '\u{1a}')) {
                    if next == '\u{7}' {
                        break;
                    }
                    if next == '\u{1b}' {
                        chars.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            Some('\u{20}'..='\u{2f}') => {
                // Intermediate bytes, then one final byte (0x30 to 0x7e): `ESC ( B`.
                while chars
                    .next_if(|next| ('\u{20}'..='\u{2f}').contains(next))
                    .is_some()
                {}
                chars.next_if(|next| ('\u{30}'..='\u{7e}').contains(next));
            }
            Some('\u{30}'..='\u{7e}') => {
                // One final byte: `ESC 7`, `ESC c`.
                chars.next();
            }
            _ => {}
        }
    }
    out
}

/// Drops the lines `noise` matches, then the blank lines left in a row, and the blank lines at the
/// start.
fn drop_lines(
    lines: impl Iterator<Item = Line>,
    noise: impl Fn(&str) -> bool,
) -> (Vec<Line>, usize) {
    let lines: Vec<Line> = lines.collect();
    let marked: Vec<bool> = lines.iter().map(|line| noise(&line.text)).collect();
    drop_marked(lines, &marked)
}

/// Drops the lines marked as noise, then the blank lines left in a row, and the blank lines at
/// the start.
fn drop_marked(lines: Vec<Line>, marked: &[bool]) -> (Vec<Line>, usize) {
    let mut kept: Vec<Line> = Vec::new();
    let mut dropped = 0;
    for (line, noise) in lines.into_iter().zip(marked) {
        let blank = line.text.trim().is_empty();
        let after_blank = kept.last().is_none_or(|last| last.text.trim().is_empty());
        if *noise || (blank && after_blank) {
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

/// A line cargo prints around a build that carries no decision of its own: a status line, a
/// count of warnings, the wait for a lock, and a hint that only points elsewhere.
pub(crate) fn is_cargo_noise(line: &str) -> bool {
    is_cargo_status(line)
        || is_cargo_warning_count(line)
        || line.trim() == "warning: build failed, waiting for other jobs to finish..."
        || is_rust_hint(line)
}

/// The count cargo prints after a target's warnings: `warning: `app` (bin "app") generated 2
/// warnings`, with an optional note of fixes or duplicates. An error count stays: it is the
/// build's verdict, and `error: could not compile` already names the target.
fn is_cargo_warning_count(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("warning: `") else {
        return false;
    };
    let Some((_, rest)) = rest.split_once("` (") else {
        return false;
    };
    let Some((_, rest)) = rest.split_once(") generated ") else {
        return false;
    };
    let count_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let (count, tail) = rest.split_at(count_end);
    let Some(tail) = tail.strip_prefix(" warning") else {
        return false;
    };
    if count.is_empty() {
        return false;
    }
    let tail = tail.strip_prefix('s').unwrap_or(tail);
    let Some(note) = tail
        .strip_prefix(" (")
        .and_then(|note| note.strip_suffix(')'))
    else {
        return tail.is_empty();
    };
    let fixes = note.starts_with("run `cargo ")
        && (note.ends_with(" suggestion") || note.ends_with(" suggestions"));
    let duplicates = note
        .strip_suffix(" duplicates")
        .or_else(|| note.strip_suffix(" duplicate"))
        .is_some_and(is_number);
    fixes || duplicates
}

/// A line the compiler or a lint adds after an error or a warning, and that only points elsewhere:
/// `For more information about this error, try `rustc --explain E0277`.`, the same for several
/// codes (`For more information about an error, try ...`), the list `Some errors have detailed
/// explanations: E0277, E0308.`, and the link to a lint's documentation,
/// `= help: for further information visit https://rust-lang.github.io/...`.
fn is_rust_hint(line: &str) -> bool {
    let line = line.trim();
    if let Some(codes) = line.strip_prefix("Some errors have detailed explanations: ") {
        return codes
            .strip_suffix('.')
            .is_some_and(|list| list.split(", ").all(is_error_code));
    }
    if let Some(rest) = line.strip_prefix("For more information about ") {
        let code = rest
            .strip_prefix("this error, try `rustc --explain ")
            .or_else(|| rest.strip_prefix("an error, try `rustc --explain "));
        return code
            .and_then(|code| code.strip_suffix("`."))
            .is_some_and(is_error_code);
    }
    line.strip_prefix("= help: for further information visit https://rust-lang.github.io/")
        .is_some()
}

/// A rustc error code: `E` and digits, such as `E0277`.
fn is_error_code(code: &str) -> bool {
    code.len() > 1 && code.starts_with('E') && code[1..].chars().all(|c| c.is_ascii_digit())
}

/// A non-empty run of ASCII digits.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// The note a panicking test prints about the backtrace variable, after its message.
pub(crate) fn is_backtrace_hint(line: &str) -> bool {
    line.trim() == "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace"
}

/// Only drop complete TAP success records and verbose pytest passes with a progress counter.
pub(crate) fn is_passing_verdict(line: &str) -> bool {
    let line = line.trim();
    if is_failure(line) {
        return false;
    }
    if let Some((number, name)) = line.strip_prefix("ok ").and_then(|s| s.split_once(" - ")) {
        return number.parse::<u64>().is_ok() && !name.is_empty() && !name.contains('#');
    }
    let Some((test, progress)) = line.rsplit_once(" PASSED ") else {
        return false;
    };
    test.contains(".py::")
        && progress
            .trim()
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix("%]"))
            .and_then(|s| s.trim().parse::<u8>().ok())
            .is_some_and(|n| n <= 100)
}

/// A passing or ignored test, test count, passing summary or progress line.
pub(crate) fn is_test_noise(line: &str) -> bool {
    let line = line.trim_end();
    if line.starts_with("test result: ") {
        // A binary that passed has nothing to say beyond its count; a failure says FAILED.
        return line.starts_with("test result: ok. ");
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
    if let Some((duration, test)) = line
        .trim_start()
        .strip_prefix("PASS [")
        .and_then(|s| s.split_once("s] "))
    {
        return duration
            .trim()
            .parse::<f64>()
            .is_ok_and(|seconds| seconds.is_finite() && seconds >= 0.0)
            && test.split_whitespace().count() >= 2
            && !is_failure(line);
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

/// A line the go command prints while it fetches modules: `go: downloading example.com/m v1.2.3`,
/// the older `go: extracting` with a module and a version, and `go: finding module for package
/// example.com/m/p`. `go: found ...`, which says what was added, stays.
pub(crate) fn is_go_noise(line: &str) -> bool {
    let line = line.trim_end();
    if let Some(rest) = line
        .strip_prefix("go: downloading ")
        .or_else(|| line.strip_prefix("go: extracting "))
    {
        let mut words = rest.split(' ');
        return matches!(
            (words.next(), words.next(), words.next()),
            (Some(module), Some(version), None) if !module.is_empty() && version.starts_with('v')
        );
    }
    line.strip_prefix("go: finding module for package ")
        .is_some_and(|package| !package.is_empty() && !package.contains(' '))
}

/// The rules of a `go test` run. Line by line: module download lines, the verdicts `--- PASS:`
/// and `--- SKIP:` at any depth, a test binary's `PASS`, a package that passed (`ok  \t...`) and a
/// package with no tests (`?   \t... [no test files]`, and its coverage line). Under `-v`, each
/// test's output starts with a `=== RUN`, `=== PAUSE`, `=== CONT` or `=== NAME` line and runs up
/// to the next such line or verdict; that output is dropped when its test passed or was skipped in
/// the same package and it holds no failure line, and so is a header with no lines under it.
fn go_test(lines: Vec<Line>) -> (Vec<Line>, usize) {
    let mut marked: Vec<bool> = lines
        .iter()
        .map(|line| is_go_noise(&line.text) || is_go_test_noise(&line.text))
        .collect();
    let mut start = 0;
    while start < lines.len() {
        // One package's output ends with its summary line.
        let end = lines[start..]
            .iter()
            .position(|line| is_go_package_summary(&line.text))
            .map_or(lines.len(), |at| start + at + 1);
        mark_passing_test_output(&lines[start..end], &mut marked[start..end]);
        start = end;
    }
    drop_marked(lines, &marked)
}

/// Marks, within one package's output, the output of each test that passed or was skipped, and
/// each `===` header with no lines under it. Output that holds a failure line is kept whole.
pub(crate) fn mark_passing_test_output(lines: &[Line], marked: &mut [bool]) {
    let passed: std::collections::HashSet<&str> = lines
        .iter()
        .filter_map(|line| go_verdict(&line.text))
        .filter(|(verdict, _)| matches!(*verdict, "PASS" | "SKIP"))
        .map(|(_, name)| name)
        .collect();
    let mut i = 0;
    while i < lines.len() {
        let Some(name) = go_test_header(&lines[i].text) else {
            i += 1;
            continue;
        };
        let end = lines[i + 1..]
            .iter()
            .position(|line| ends_go_test_output(&line.text))
            .map_or(lines.len(), |at| i + 1 + at);
        let holds_failure = lines[i + 1..end].iter().any(|line| is_failure(&line.text));
        if end == i + 1 || (passed.contains(name) && !holds_failure) {
            marked[i..end].iter_mut().for_each(|mark| *mark = true);
        }
        i = end;
    }
}

/// A line of `go test` that carries no decision: a test that passed or was skipped, a test
/// binary's `PASS`, a package that passed, and a package with no tests.
pub(crate) fn is_go_test_noise(line: &str) -> bool {
    let line = line.trim_end();
    if go_verdict(line).is_some_and(|(verdict, _)| matches!(verdict, "PASS" | "SKIP")) {
        return true;
    }
    if line == "PASS" || line.starts_with("ok  \t") {
        return true;
    }
    if line.starts_with("?   \t") && line.ends_with("\t[no test files]") {
        return true;
    }
    // A package with no tests under `-cover`: `\texample.com/m/p\t\tcoverage: 0.0% of statements`.
    line.strip_prefix('\t')
        .and_then(|rest| rest.split_once("\t\tcoverage: "))
        .is_some_and(|(package, rest)| {
            !package.is_empty()
                && !package.contains(char::is_whitespace)
                && rest.ends_with(" of statements")
        })
}

/// The verdict and the name of a test's result line, `--- PASS: TestAdd/small (0.00s)`, at any
/// depth.
pub(crate) fn go_verdict(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix("--- ")?;
    let (verdict, rest) = rest.split_once(": ")?;
    if !matches!(verdict, "PASS" | "SKIP" | "FAIL") {
        return None;
    }
    let (name, time) = rest.trim_end().rsplit_once(" (")?;
    (!name.is_empty() && !name.contains(' ') && time.ends_with(')')).then_some((verdict, name))
}

/// The name of the test whose output a `-v` header line starts: `=== RUN   TestAdd`.
pub(crate) fn go_test_header(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("=== ")?;
    let (event, name) = rest.split_once(' ')?;
    if !matches!(event, "RUN" | "PAUSE" | "CONT" | "NAME") {
        return None;
    }
    let name = name.trim();
    (!name.is_empty() && !name.contains(' ')).then_some(name)
}

/// Whether a line ends the output of the test above it: another header, a verdict, a test
/// binary's `PASS` or `FAIL`, or a package's summary.
fn ends_go_test_output(line: &str) -> bool {
    go_test_header(line).is_some()
        || go_verdict(line).is_some()
        || matches!(line.trim_end(), "PASS" | "FAIL")
        || is_go_package_summary(line)
}

/// The summary line of one package: `ok  \t...`, `FAIL\t...` or `?   \t...`.
pub(crate) fn is_go_package_summary(line: &str) -> bool {
    line.starts_with("ok  \t") || line.starts_with("FAIL\t") || line.starts_with("?   \t")
}

/// The file name and the rest of a search result line `path:12:text`. A failure line, such as a Go
/// diagnostic `main.go:9:44: undefined: x`, has the same shape and is never split.
pub(crate) fn grep_parts(line: &str) -> Option<(&str, &str)> {
    if is_failure(line) {
        return None;
    }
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
