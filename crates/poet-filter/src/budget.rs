//! Budget helpers: failure context radius, omission markers, and overlong-line clipping.

/// The most lines kept on each side of a failure line, up to the first blank line.
pub(crate) const FAILURE_CONTEXT: usize = 30;

/// The line that stands for `count` dropped lines, between input lines `first` and `last` (from
/// 1). The range can hold more lines than `count` when the format's rules dropped some inside it.
pub(crate) fn marker(count: usize, first: usize, last: usize, full_output: Option<&str>) -> String {
    let lines = if count == 1 { "line" } else { "lines" };
    let place = if first == last {
        format!("line {first}")
    } else {
        format!("lines {first}-{last}")
    };
    match full_output {
        Some(path) => format!("[poet-filter: {count} {lines} dropped from {place} of {path}]"),
        None => format!("[poet-filter: {count} {lines} dropped from {place} of the output]"),
    }
}

/// Keep up to `limit` Unicode scalar values and count the omitted ones.
pub(crate) fn cut(line: &str, limit: usize) -> String {
    let mut chars = line.char_indices();
    let Some((end, _)) = chars.nth(limit) else {
        return line.to_owned();
    };
    let dropped = 1 + chars.count();
    format!(
        "{} [poet-filter: {dropped} characters dropped]",
        &line[..end]
    )
}
