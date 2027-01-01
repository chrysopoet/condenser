//! The budget: fits the lines in a number of characters, keeping the head, the tail and every
//! failure with the lines around it.

use crate::failure::protected;
use crate::rules::Line;
use crate::scan::{count_utf8_chars, is_blank};

/// The most lines kept on each side of a failure line, up to the first blank line.
pub(crate) const FAILURE_CONTEXT: usize = 30;

/// What fitting the lines gave: the lines to print, and how many input lines the budget dropped.
pub(crate) struct Fitted {
    pub lines: Vec<String>,
    pub dropped: usize,
}

/// The characters a line takes, with its newline.
#[inline]
fn size(line: &Line) -> usize {
    count_utf8_chars(&line.text) + 1
}

/// Fits `lines` in `budget` characters. Lines that fit are returned as they are. Otherwise the
/// head and the tail take half of the budget each, every failure line is kept with up to
/// [`FAILURE_CONTEXT`] lines on each side that are not past a blank line, and each run of other
/// lines becomes one marker. A first or last line longer than its half is cut inside the line,
/// unless it is a failure or next to one. Markers number lines from `first_line`.
pub(crate) fn fit(
    format: crate::Format,
    lines: Vec<Line>,
    budget: usize,
    full_output: Option<&str>,
    first_line: usize,
) -> Fitted {
    let total: usize = lines.iter().map(size).sum();
    if total <= budget {
        return Fitted {
            lines: lines.into_iter().map(|line| line.text).collect(),
            dropped: 0,
        };
    }
    let n = lines.len();
    let mut keep = vec![false; n];
    let mut text: Vec<Option<String>> = vec![None; n];

    for i in (0..n).filter(|&i| protected(format, &lines[i].text)) {
        keep[i] = true;
        let mut j = i;
        while j > 0 && i - j < FAILURE_CONTEXT && !is_blank(&lines[j - 1].text) {
            j -= 1;
            keep[j] = true;
        }
        let mut j = i;
        while j + 1 < n && j - i < FAILURE_CONTEXT && !is_blank(&lines[j + 1].text) {
            j += 1;
            keep[j] = true;
        }
    }

    // A failure and its block are kept whole; the head and the tail cut only other lines.
    let half = budget / 2;
    let mut used = 0;
    for i in 0..n {
        if used + size(&lines[i]) > half {
            if i == 0 && !keep[0] {
                keep[0] = true;
                text[0] = Some(cut(&lines[0].text, half));
            }
            break;
        }
        keep[i] = true;
        used += size(&lines[i]);
    }
    let mut used = 0;
    for i in (0..n).rev() {
        if used + size(&lines[i]) > half {
            if i == n - 1 && !keep[i] {
                keep[i] = true;
                text[i] = Some(cut(&lines[i].text, half));
            }
            break;
        }
        keep[i] = true;
        used += size(&lines[i]);
    }

    let mut out = Vec::new();
    let mut dropped = 0;
    let mut i = 0;
    while i < n {
        if keep[i] {
            out.push(text[i].take().unwrap_or_else(|| lines[i].text.clone()));
            i += 1;
            continue;
        }
        let start = i;
        while i < n && !keep[i] {
            i += 1;
        }
        let count = i - start;
        let note = marker(
            count,
            first_line + lines[start].origin,
            first_line + lines[i - 1].origin,
            full_output,
        );
        let run = &lines[start..i];
        if run.iter().map(size).sum::<usize>() <= count_utf8_chars(&note) + 1 {
            // The marker would take more room than the lines it stands for.
            out.extend(run.iter().map(|line| line.text.clone()));
        } else {
            dropped += count;
            out.push(note);
        }
    }
    Fitted {
        lines: out,
        dropped,
    }
}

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
