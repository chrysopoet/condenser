//! Optional views over diagnostics decoded by the caller. No I/O or automatic selection.

/// Caller-issued identity of one immutable stream. Use a distinct opaque number
/// per origin and never reuse a revision after a rebuild or reordering.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stream {
    /// Opaque identifier without paths or source text.
    pub origin: u128,
    /// Generation of the ordered input.
    pub revision: u64,
}

/// A loggable locator. Possession conveys no permission to read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Locator {
    /// Identity at projection time.
    pub stream: Stream,
    /// Zero-based index before selection.
    pub index: usize,
}

impl Locator {
    /// Resolve against the caller's current snapshot, checking access on every read.
    /// Stale, unavailable and denied records all return None.
    pub fn resolve<'a>(
        self,
        current: Stream,
        rows: &'a [Diagnostic<'a>],
        allowed: impl FnOnce(Self) -> bool,
    ) -> Option<&'a Diagnostic<'a>> {
        if self.stream == current && allowed(self) {
            rows.get(self.index)
        } else {
            None
        }
    }
}

/// A checker record in input order. Locations are exact, never shortened into aliases.
pub struct Diagnostic<'a> {
    /// File or other checker location.
    pub location: &'a str,
    /// Original message.
    pub message: &'a str,
}

/// A selected record, with a possibly shortened message.
pub struct Fragment<'a> {
    /// Original stream and position.
    pub locator: Locator,
    /// Exact checker location.
    pub location: &'a str,
    /// UTF-8 prefix within the message budget.
    pub message: &'a str,
    /// Whether any bytes of this message were omitted.
    pub truncated: bool,
}

/// Coverage of a projection over the supplied records.
#[derive(Default)]
pub struct Projection<'a> {
    /// Selected records in input order.
    pub records: Vec<Fragment<'a>>,
    /// Records outside the caller's selection.
    pub excluded: usize,
    /// Selected records exceeding the count or location budget.
    pub omitted: usize,
}

/// Keep the first selected records, bounding each text field separately in bytes.
/// An overlong location counts as omitted. Inspect coverage before drawing conclusions.
/// The caller supplies authorized records and determines which failures are relevant.
pub fn project<'a>(
    stream: Stream,
    input: impl IntoIterator<Item = Diagnostic<'a>>,
    limit: usize,
    field_bytes: usize,
    mut select: impl FnMut(&Diagnostic<'a>) -> bool,
) -> Projection<'a> {
    let mut view = Projection::default();
    for (index, record) in input.into_iter().enumerate() {
        if !select(&record) {
            view.excluded += 1;
        } else if view.records.len() >= limit || record.location.len() > field_bytes {
            view.omitted += 1;
        } else {
            let mut end = field_bytes.min(record.message.len());
            while !record.message.is_char_boundary(end) {
                end -= 1;
            }
            view.records.push(Fragment {
                locator: Locator { stream, index },
                location: record.location,
                message: &record.message[..end],
                truncated: end < record.message.len(),
            });
        }
    }
    view
}
