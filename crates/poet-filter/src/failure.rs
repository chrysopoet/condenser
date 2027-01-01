//! Which lines report a failure. Each rule matches the structure of a line in a known format: a
//! compiler diagnostic, a test runner's verdict, a traceback, a shell's error.

use crate::scan::{find_byte, is_ascii_digits, is_ascii_hexdigits};

/// Whether `line` reports a failure in a format poet-filter knows. The budget never drops such a
/// line, nor the lines next to it up to a blank line.
pub fn is_failure(line: &str) -> bool {
    let trimmed = line.trim_end();
    if trimmed.is_empty() {
        return false;
    }
    let first_colon = find_byte(trimmed.as_bytes(), b':');
    if let Some(colon) = first_colon {
        diagnostic(trimmed)
            || go(trimmed)
            || test_verdict(trimmed.trim_start())
            || compiler(trimmed)
            || traceback(trimmed, Some(colon))
            || shell(trimmed)
    } else {
        test_verdict_without_colon(trimmed.trim_start()) || traceback(trimmed, None)
    }
}

/// Preserve detached parts of a runner's report, even across blank lines.
pub(crate) fn protected(format: crate::Format, line: &str) -> bool {
    if is_failure(line) {
        return true;
    }
    if format != crate::Format::Runner {
        return false;
    }
    let text = line.trim();
    text.starts_with("E   ")
        || text.starts_with("___") && text.ends_with("___")
        || text.contains(".py::") && text.contains(" FAILED")
        || text.contains(".py:") && text.contains("Error")
        || text.starts_with("expect(")
        || text.starts_with("Expected:")
        || text.starts_with("Received:")
        || text.starts_with("at ") && text.contains(':')
        || text.starts_with("> ") && text.contains('|')
        || text.starts_with("❯ ")
        || text.starts_with("× ")
        || text.starts_with("- ")
        || text.starts_with("+ ")
        || text.starts_with("code: 'ERR_")
        || text.contains(" !== ")
}

/// TypeScript error codes, or a compiler diagnostic with a numeric source position.
fn compiler(line: &str) -> bool {
    if let Some((_, rest)) = line.split_once("error TS") {
        if rest
            .split_once(':')
            .is_some_and(|(code, _)| is_digits(code))
        {
            return true;
        }
    }
    [": error:", ": fatal error:", ": warning:", ": note:"]
        .iter()
        .any(|marker| {
            line.split_once(marker).is_some_and(|(position, _)| {
                position
                    .rsplit_once(':')
                    .is_some_and(|(path, number)| !path.is_empty() && is_digits(number))
            })
        })
}

/// A Go failure: a compiler, vet or linter diagnostic `path.go:12:3: message` at the start of a
/// line, a panic (`panic: …`) and the goroutine that panicked (`goroutine 7 [running]:`), a fatal
/// runtime error (`fatal error: …`), and the race detector's `WARNING: DATA RACE` with each access
/// it reports (`Previous write at 0x00c000194178 by goroutine 6:`).
fn go(line: &str) -> bool {
    if line.starts_with("panic: ")
        || line.starts_with("fatal error: ")
        || line == "WARNING: DATA RACE"
        || race_access(line)
    {
        return true;
    }
    if let Some(number) = line
        .strip_prefix("goroutine ")
        .and_then(|rest| rest.strip_suffix(" [running]:"))
    {
        return is_digits(number);
    }
    let Some((path, rest)) = line.split_once(".go:") else {
        return false;
    };
    if path.is_empty() || path.starts_with(char::is_whitespace) {
        return false;
    }
    let mut parts = rest.splitn(3, ':');
    let (Some(row), Some(column), Some(message)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    is_digits(row) && is_digits(column) && message.starts_with(' ')
}

/// An access in a race report: `Read at 0x… by goroutine 7:`, `Previous write at 0x… by main
/// goroutine:`.
fn race_access(line: &str) -> bool {
    let line = line.strip_prefix("Previous ").unwrap_or(line);
    let Some(rest) = ["Read at 0x", "Write at 0x", "read at 0x", "write at 0x"]
        .iter()
        .find_map(|access| line.strip_prefix(access))
    else {
        return false;
    };
    let Some((address, by)) = rest.split_once(" by ") else {
        return false;
    };
    let goroutine = by == "main goroutine:"
        || by
            .strip_prefix("goroutine ")
            .and_then(|number| number.strip_suffix(':'))
            .is_some_and(is_digits);
    is_ascii_hexdigits(address) && goroutine
}

fn is_digits(text: &str) -> bool {
    is_ascii_digits(text)
}

/// A compiler or tool diagnostic: `error: …`, `error[E0308]: …`, `warning: …`, `fatal: …`.
fn diagnostic(line: &str) -> bool {
    let Some(&first) = line.as_bytes().first() else {
        return false;
    };
    if !matches!(first, b'e' | b'w' | b'f' | b'E' | b'F') {
        return false;
    }
    for level in ["error", "warning", "fatal", "ERROR", "FATAL"] {
        if let Some(rest) = line.strip_prefix(level) {
            if rest.starts_with(": ") || rest == ":" {
                return true;
            }
            if let Some(code) = rest.strip_prefix('[') {
                if let Some((inside, after)) = code.split_once(']') {
                    if !inside.is_empty()
                        && inside
                            .as_bytes()
                            .iter()
                            .all(|&b| b.is_ascii_alphanumeric() || b == b':' || b == b'_')
                        && after.starts_with(':')
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// A test runner's verdict or failure section.
fn test_verdict(line: &str) -> bool {
    let has_quote = find_byte(line.as_bytes(), b'\'').is_some();
    // libtest: `test a::b ... FAILED`, `---- a::b stdout ----`, `failures:`, `test result: …`.
    (line.starts_with("test ") && line.ends_with(" ... FAILED"))
        || (line.starts_with("---- ") && line.ends_with(" ----"))
        || line == "failures:"
        || line.starts_with("test result: ")
        || (has_quote && line.contains("' panicked at "))
        || (has_quote && line.starts_with("thread '") && line.contains("panicked"))
        // nextest, pytest, go test, TAP and most runners: a leading verdict word in capitals.
        || starts_with_word(line, "FAIL")
        || starts_with_word(line, "FAILED")
        || starts_with_word(line, "PANIC")
        || starts_with_word(line, "TIMEOUT")
        || line.starts_with("not ok ")
        // go test, also a failing subtest under its parent.
        || line.trim_start().starts_with("--- FAIL: ")
}

/// Subset of `test_verdict` that can match when a line contains no `:` byte.
fn test_verdict_without_colon(line: &str) -> bool {
    let has_quote = find_byte(line.as_bytes(), b'\'').is_some();
    (line.starts_with("test ") && line.ends_with(" ... FAILED"))
        || (line.starts_with("---- ") && line.ends_with(" ----"))
        || (has_quote && line.contains("' panicked at "))
        || (has_quote && line.starts_with("thread '") && line.contains("panicked"))
        || starts_with_word(line, "FAIL")
        || starts_with_word(line, "FAILED")
        || starts_with_word(line, "PANIC")
        || starts_with_word(line, "TIMEOUT")
        || line.starts_with("not ok ")
}

/// A Python traceback and the exception line that ends it.
fn traceback(line: &str, first_colon: Option<usize>) -> bool {
    if line == "Traceback (most recent call last):" {
        return true;
    }
    // `ValueError: …`, `json.decoder.JSONDecodeError: …`, at the start of a line.
    let name_end = first_colon.unwrap_or(line.len());
    let name = &line[..name_end];
    (name.ends_with("Error") || name.ends_with("Exception"))
        && name.len() > "Error".len()
        && name.as_bytes()[0].is_ascii_alphabetic()
        && name
            .as_bytes()
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

/// A shell's error about the command itself: bash's `bash: x: command not found`, zsh's
/// `zsh: command not found: x`, and a tool's `x: file: No such file or directory`.
fn shell(line: &str) -> bool {
    line.ends_with(": command not found")
        || line.contains(": command not found: ")
        || line.ends_with(": No such file or directory")
        || line.ends_with(": Permission denied")
}

/// Whether `line` starts with `word` followed by the end, a space, a colon or a bracket.
fn starts_with_word(line: &str, word: &str) -> bool {
    match line.strip_prefix(word) {
        Some(rest) => rest.is_empty() || rest.starts_with([' ', ':', '[', '\t']),
        None => false,
    }
}
