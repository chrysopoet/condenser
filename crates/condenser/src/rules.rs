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
        Format::Grep => (group_by_file(lines.collect()), 0),
        Format::Plain => general(lines),
        Format::Exact => (unchanged.collect(), 0),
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

/// A line cargo prints around a build that carries no decision of its own: a status line, a
/// count of warnings, the wait for a lock, and a hint that only points elsewhere.
fn is_cargo_noise(line: &str) -> bool {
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
fn is_backtrace_hint(line: &str) -> bool {
    line.trim() == "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace"
}

/// A line of a test run that carries no decision: a test that passed or was ignored, the count
/// of tests about to run, and the summary of a binary that had no tests.
fn is_test_noise(line: &str) -> bool {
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
