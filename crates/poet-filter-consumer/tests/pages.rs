use poet_filter::evidence::{Diagnostic, Stream};
use poet_filter::pages::{Entry, Listing};
use std::num::NonZeroUsize;

const RUN: Stream = Stream {
    origin: 1,
    revision: 1,
};

fn message(parent: Option<usize>, error: bool) -> Entry<'static> {
    Entry::Message {
        parent,
        error,
        value: Diagnostic {
            location: "test.rs",
            message: if error { "bad index" } else { "context" },
        },
    }
}

#[test]
fn expand_every_page_with_original_nesting_and_expire_on_change() {
    let names: Vec<_> = (0..4096).map(|i| format!("file-{i}")).collect();
    let mut rows: Vec<_> = names.iter().map(|name| Entry::File(name)).collect();
    rows.push(Entry::Directory("src"));
    rows.push(message(None, false));
    rows.push(message(Some(4097), true));
    rows.push(message(Some(4098), false));
    let listing = Listing::new(RUN, &rows).unwrap();
    let counts = listing.counts();
    assert_eq!((counts.files, counts.directories), (4096, 1));
    assert_eq!((counts.messages, counts.errors), (3, 1));
    assert_eq!(counts.first_error.unwrap().index, 4098);
    assert!(matches!(
        listing.first_error(),
        Some(Entry::Message {
            value: Diagnostic {
                message: "bad index",
                ..
            },
            ..
        })
    ));
    for n in [1, 17, 4098, usize::MAX] {
        let size = NonZeroUsize::new(n).unwrap();
        let mut cursor = None;
        let mut offset = 0;
        loop {
            let page = listing.page(cursor, size).unwrap();
            assert_eq!(page.start, offset);
            let end = offset.saturating_add(n).min(rows.len());
            assert!(std::ptr::eq(page.entries, &rows[offset..end]));
            assert_eq!(page.next.is_some(), end < rows.len());
            offset = end;
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(offset, rows.len());
    }
    let one = NonZeroUsize::MIN;
    let cursor = listing.page(None, one).unwrap().next;
    let changed = Stream { revision: 2, ..RUN };
    let fresh = Listing::new(changed, &rows[..2]).unwrap();
    assert!(fresh.page(cursor, one).is_none());
}

#[test]
fn reject_invalid_nesting_and_keep_empty_input_complete() {
    assert!(Listing::new(RUN, &[message(Some(0), true)]).is_none());
    assert!(Listing::new(RUN, &[Entry::File("x"), message(Some(0), true)]).is_none());
    let empty = Listing::new(RUN, &[]).unwrap();
    assert!(empty.first_error().is_none());
    assert!(empty.page(None, NonZeroUsize::MIN).unwrap().next.is_none());
}
