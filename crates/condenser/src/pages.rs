//! Lossless borrowed pages of structured output already authorized by the caller.

use crate::evidence::{Diagnostic, Locator, Stream};
use std::num::NonZeroUsize;

/// One listing entry or a diagnostic in parent-before-child order.
pub enum Entry<'a> {
    /// File name.
    File(&'a str),
    /// Directory name.
    Directory(&'a str),
    /// Checker output with its original nesting.
    Message {
        /// Absolute index of an earlier parent diagnostic, if any.
        parent: Option<usize>,
        /// Whether the checker classified the message as an error.
        error: bool,
        /// Complete location and message.
        value: Diagnostic<'a>,
    },
}

/// Counts over the entire input.
#[derive(Default)]
pub struct Counts {
    /// Files.
    pub files: usize,
    /// Directories.
    pub directories: usize,
    /// All messages, including children and errors.
    pub messages: usize,
    /// Subset of messages classified as errors.
    pub errors: usize,
    /// First error in original order, even when outside the first page.
    pub first_error: Option<Locator>,
}

/// Continuation bound to a single ordered stream.
#[derive(Clone, Copy)]
pub struct Cursor(Locator);

/// A contiguous, unmodified portion of the input.
pub struct Page<'a> {
    /// Absolute position of the first entry.
    pub start: usize,
    /// Full records, including original parent indexes.
    pub entries: &'a [Entry<'a>],
    /// Present exactly when the remaining output was truncated.
    pub next: Option<Cursor>,
}

/// An immutable snapshot with one summary shared across all page reads.
pub struct Listing<'a> {
    stream: Stream,
    rows: &'a [Entry<'a>],
    counts: Counts,
}

impl<'a> Listing<'a> {
    /// Reject a parent that is missing, forward or a directory entry.
    pub fn new(stream: Stream, rows: &'a [Entry<'a>]) -> Option<Self> {
        let mut counts = Counts::default();
        for (index, row) in rows.iter().enumerate() {
            match row {
                Entry::File(_) => counts.files += 1,
                Entry::Directory(_) => counts.directories += 1,
                Entry::Message { parent, error, .. } => {
                    if let Some(p) = parent {
                        if !matches!(rows[..index].get(*p), Some(Entry::Message { .. })) {
                            return None;
                        }
                    }
                    counts.messages += 1;
                    if *error {
                        counts.errors += 1;
                        counts.first_error.get_or_insert(Locator { stream, index });
                    }
                }
            }
        }
        Some(Self {
            stream,
            rows,
            counts,
        })
    }

    /// Whole-stream summary.
    pub fn counts(&self) -> &Counts {
        &self.counts
    }

    /// Retrieve the first error without traversing earlier pages.
    pub fn first_error(&self) -> Option<&'a Entry<'a>> {
        self.rows.get(self.counts.first_error?.index)
    }

    /// Start with None. A stale continuation returns None, never a restarted page.
    pub fn page(&self, cursor: Option<Cursor>, size: NonZeroUsize) -> Option<Page<'a>> {
        let stream = self.stream;
        let start = match cursor {
            None => 0,
            Some(Cursor(id)) if id.stream == stream => id.index,
            Some(_) => return None,
        };
        let index = start.saturating_add(size.get()).min(self.rows.len());
        Some(Page {
            start,
            entries: self.rows.get(start..index)?,
            next: (index < self.rows.len()).then_some(Cursor(Locator { stream, index })),
        })
    }
}
