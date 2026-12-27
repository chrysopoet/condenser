//! Optional views over diagnostics decoded by the caller. No I/O or automatic selection.

/// A checker record in input order. Locations are exact, never shortened into aliases.
pub struct Diagnostic<'a> {
    /// File or other checker location.
    pub location: &'a str,
    /// Original message.
    pub message: &'a str,
}

/// A selected record, with a possibly shortened message.
pub struct Fragment<'a> {
    /// Zero-based index before selection.
    pub index: usize,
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
                index,
                location: record.location,
                message: &record.message[..end],
                truncated: end < record.message.len(),
            });
        }
    }
    view
}
