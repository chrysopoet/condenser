//! Which lines report a failure. Each rule matches the structure of a line in a known format: a
//! compiler diagnostic, a test runner's verdict, a traceback, a shell's error.

/// Whether `line` reports a failure in a format condenser knows. The budget never drops such a
/// line, nor the lines next to it up to a blank line.
pub fn is_failure(line: &str) -> bool {
    let trimmed = line.trim_end();
    diagnostic(trimmed) || test_verdict(trimmed) || traceback(trimmed) || shell(trimmed)
}

/// A compiler or tool diagnostic: `error: …`, `error[E0308]: …`, `warning: …`, `fatal: …`.
fn diagnostic(line: &str) -> bool {
    for level in ["error", "warning", "fatal", "ERROR", "FATAL"] {
        if let Some(rest) = line.strip_prefix(level) {
            if rest.starts_with(": ") || rest == ":" {
                return true;
            }
            if let Some(code) = rest.strip_prefix('[') {
                if let Some((inside, after)) = code.split_once(']') {
                    if !inside.is_empty()
                        && inside
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == ':' || c == '_')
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
    // libtest: `test a::b ... FAILED`, `---- a::b stdout ----`, `failures:`, `test result: …`.
    (line.starts_with("test ") && line.ends_with(" ... FAILED"))
        || (line.starts_with("---- ") && line.ends_with(" ----"))
        || line == "failures:"
        || line.starts_with("test result: ")
        || line.contains("' panicked at ")
        || line.starts_with("thread '") && line.contains("panicked")
        // nextest, pytest, go test, TAP and most runners: a leading verdict word in capitals.
        || starts_with_word(line, "FAIL")
        || starts_with_word(line, "FAILED")
        || starts_with_word(line, "PANIC")
        || starts_with_word(line, "TIMEOUT")
        || line.starts_with("not ok ")
        || line.starts_with("--- FAIL: ")
}

/// A Python traceback and the exception line that ends it.
fn traceback(line: &str) -> bool {
    if line == "Traceback (most recent call last):" {
        return true;
    }
    // `ValueError: …`, `json.decoder.JSONDecodeError: …`, at the start of a line.
    let name_end = line.find(':').unwrap_or(line.len());
    let name = &line[..name_end];
    (name.ends_with("Error") || name.ends_with("Exception"))
        && name.len() > "Error".len()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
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
