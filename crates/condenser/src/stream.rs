//! One-pass input with a rolling failure window and a compact pending omission.
use std::collections::VecDeque;
use std::io::{self, BufRead};

use crate::budget::{cut, marker, FAILURE_CONTEXT};
use crate::condense::rules_note;
use crate::rules::{self, Line};
use crate::{Condensed, Format, Options};

/// Output and accounting for a decoded byte stream.
#[derive(Debug)]
pub struct Report {
    /// The normal filter result.
    pub output: Condensed,
    /// Requested character budget.
    pub budget: usize,
    /// Unicode scalar values emitted, including markers and newlines.
    pub charged: usize,
    /// Lines protected by failures, including the failures.
    pub protected: usize,
    /// Characters in notes, gap markers and clipping suffixes.
    pub marker_cost: usize,
    /// Source line numbers where a line was shortened.
    pub clipped: Vec<usize>,
    /// Invalid byte sequences were replaced while reading.
    pub lossy: bool,
}

/// Condense byte input incrementally. Retain the output, the head/tail and context windows,
/// and any Go test package awaiting verdicts. A line itself may be arbitrarily long.
pub fn condense_reader(mut input: impl BufRead, options: &Options) -> io::Result<Report> {
    let mut filter = Filter::new(options);
    let mut buffer = Vec::new();
    let mut newline = false;
    let mut lossy = false;
    let mut count = 0;
    loop {
        buffer.clear();
        if input.read_until(b'\n', &mut buffer)? == 0 {
            break;
        }
        let decoded = String::from_utf8_lossy(&buffer);
        lossy |= matches!(decoded, std::borrow::Cow::Owned(_));
        newline = decoded.ends_with('\n');
        if options.format == Format::Exact {
            filter.window.text.push_str(&decoded);
            filter.window.written += 1;
        } else {
            let raw = decoded
                .strip_suffix("\r\n")
                .or_else(|| decoded.strip_suffix('\n'))
                .unwrap_or(&decoded);
            filter.line(raw, count);
        }
        count += 1;
    }
    filter.finish_package();
    filter.finish_grep();
    Ok(filter.window.finish(count, filter.dropped, newline, lossy))
}

struct Filter<'a> {
    window: Window<'a>,
    previous: Option<String>,
    package: Vec<Line>,
    grep: Option<Line>,
    grouped: bool,
    dropped: usize,
}
impl<'a> Filter<'a> {
    fn new(options: &'a Options) -> Self {
        Self {
            window: Window::new(options),
            previous: None,
            package: Vec::new(),
            grep: None,
            grouped: false,
            dropped: 0,
        }
    }
    fn line(&mut self, raw: &str, origin: usize) {
        let format = self.window.options.format;
        if format == Format::File {
            return self.window.push(Line {
                text: raw.to_owned(),
                origin,
            });
        }
        let mut text = rules::strip_escape_codes(raw);
        if format == Format::Plain {
            text = rules::strip_escape_codes(&text);
        }
        let line = Line { text, origin };
        match format {
            Format::Grep => self.grep(line),
            Format::GoTest
                if !self.package.is_empty()
                    || rules::go_test_header(&line.text).is_some()
                    || rules::go_verdict(&line.text).is_some() =>
            {
                let end = rules::is_go_package_summary(&line.text);
                self.package.push(line);
                if end {
                    self.finish_package();
                }
            }
            _ => self.filter(line, false),
        }
    }
    fn finish_package(&mut self) {
        if self.package.is_empty() {
            return;
        }
        let lines = std::mem::take(&mut self.package);
        let mut marked = vec![false; lines.len()];
        rules::mark_passing_test_output(&lines, &mut marked);
        for (line, skip) in lines.into_iter().zip(marked) {
            self.filter(line, skip);
        }
    }
    fn filter(&mut self, line: Line, skip: bool) {
        let s = &line.text;
        let noise = match self.window.options.format {
            Format::Cargo => rules::is_cargo_noise(s) || rules::is_backtrace_hint(s),
            Format::CargoTest => {
                rules::is_cargo_noise(s) || rules::is_backtrace_hint(s) || rules::is_test_noise(s)
            }
            Format::Go => rules::is_go_noise(s),
            Format::GoTest => rules::is_go_noise(s) || rules::is_go_test_noise(s),
            Format::Plain => self.previous.as_ref() == Some(s),
            Format::Runner => rules::is_passing_verdict(s),
            _ => false,
        };
        if skip
            || noise
            || (s.trim().is_empty() && self.previous.as_ref().is_none_or(|p| p.trim().is_empty()))
        {
            self.dropped += 1;
        } else {
            self.previous = Some(s.clone());
            self.window.push(line);
        }
    }
    fn grep(&mut self, line: Line) {
        if let Some(previous) = &self.grep {
            if let (Some((path, rest)), Some((next, _))) = (
                rules::grep_parts(&previous.text),
                rules::grep_parts(&line.text),
            ) {
                if path == next {
                    let origin = previous.origin;
                    if !self.grouped {
                        self.window.push(Line {
                            text: format!("{path}:"),
                            origin,
                        });
                    }
                    self.window.push(Line {
                        text: rest.to_string(),
                        origin,
                    });
                    self.grep = Some(line);
                    self.grouped = true;
                    return;
                }
            }
        }
        self.finish_grep();
        self.grep = Some(line);
    }
    fn finish_grep(&mut self) {
        if let Some(mut line) = self.grep.take() {
            if self.grouped {
                if let Some((_, rest)) = rules::grep_parts(&line.text) {
                    line.text = rest.to_string();
                }
            }
            self.window.push(line);
        }
        self.grouped = false;
    }
}

struct Pending {
    line: Line,
    size: usize,
    head: bool,
    protected: bool,
}
#[derive(Default)]
struct Gap {
    first: usize,
    last: usize,
    count: usize,
    cost: usize,
    small: String,
}

struct Window<'a> {
    options: &'a Options,
    queue: VecDeque<Pending>,
    total: usize,
    pending: usize,
    following: usize,
    text: String,
    written: usize,
    protected: usize,
    clipped: Vec<usize>,
    markers: usize,
    dropped: usize,
    gap: Gap,
}

impl<'a> Window<'a> {
    fn new(options: &'a Options) -> Self {
        Self {
            options,
            queue: VecDeque::new(),
            total: 0,
            pending: 0,
            following: 0,
            text: String::new(),
            written: 0,
            protected: 0,
            clipped: Vec::new(),
            markers: 0,
            dropped: 0,
            gap: Gap::default(),
        }
    }
    fn push(&mut self, line: Line) {
        let size = line.text.chars().count() + 1;
        self.total = self.total.saturating_add(size);
        self.pending += size;
        if line.text.trim().is_empty() {
            self.following = 0;
        }
        let failure = crate::failure::protected(self.options.format, &line.text);
        let protected = failure || self.following > 0;
        if failure {
            for p in self.queue.iter_mut().rev().take(FAILURE_CONTEXT) {
                if p.line.text.trim().is_empty() {
                    break;
                }
                p.protected = true;
            }
            self.following = FAILURE_CONTEXT;
        } else {
            self.following = self.following.saturating_sub(1);
        }
        self.queue.push_back(Pending {
            line,
            size,
            head: self.total <= self.options.budget / 2,
            protected,
        });
        while self.total > self.options.budget
            && self.queue.len() > FAILURE_CONTEXT
            && self.pending > self.options.budget / 2
        {
            self.emit();
        }
    }
    fn emit(&mut self) {
        let Some(p) = self.queue.pop_front() else {
            return;
        };
        let half = self.options.budget / 2;
        let keep =
            self.total <= self.options.budget || p.head || self.pending <= half || p.protected;
        self.pending -= p.size;
        let at = self.options.first_line.saturating_add(p.line.origin);
        if p.protected {
            self.protected += 1;
        }
        if !keep && !self.queue.is_empty() && (self.written > 0 || self.gap.count > 0) {
            let g = &mut self.gap;
            if g.count == 0 {
                g.first = at;
            }
            g.last = at;
            g.count += 1;
            g.cost += p.size;
            // Enough for the path, fixed prose and three decimal usize values.
            if g.cost
                <= 160usize.saturating_add(self.options.full_output.as_ref().map_or(0, String::len))
            {
                g.small.push_str(&p.line.text);
                g.small.push('\n');
            }
            return;
        }
        self.flush_gap();
        if !keep && p.size > half + 1 {
            let clipped = cut(&p.line.text, half);
            self.markers += clipped.chars().count() - half;
            self.clipped.push(at);
            self.text.push_str(&clipped);
        } else {
            self.text.push_str(&p.line.text);
        }
        self.text.push('\n');
        self.written += 1;
    }
    fn flush_gap(&mut self) {
        if self.gap.count == 0 {
            return;
        }
        let g = std::mem::take(&mut self.gap);
        let note = marker(
            g.count,
            g.first,
            g.last,
            self.options.full_output.as_deref(),
        );
        let cost = note.chars().count() + 1;
        if g.cost <= cost {
            self.text.push_str(&g.small);
            self.written += g.count;
        } else {
            self.markers += cost;
            self.text.push_str(&note);
            self.text.push('\n');
            self.written += 1;
            self.dropped += g.count;
        }
    }
    fn finish(
        mut self,
        lines_in: usize,
        dropped_by_rules: usize,
        newline: bool,
        lossy: bool,
    ) -> Report {
        while !self.queue.is_empty() {
            self.emit();
        }
        let format = self.options.format;
        if dropped_by_rules > 0 {
            let note = format!("{}\n", rules_note(format, dropped_by_rules));
            self.markers += note.chars().count();
            self.text.insert_str(0, &note);
            self.written += 1;
        }
        if format != Format::Exact && !newline && dropped_by_rules == 0 && self.dropped == 0 {
            self.text.pop();
        }
        Report {
            charged: self.text.chars().count(),
            budget: self.options.budget,
            protected: self.protected,
            marker_cost: self.markers,
            clipped: self.clipped,
            lossy,
            output: Condensed {
                text: self.text,
                format,
                lines_in,
                lines_out: self.written,
                dropped_by_rules,
                dropped_by_budget: self.dropped,
            },
        }
    }
}
