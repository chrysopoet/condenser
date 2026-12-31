use poet_filter::evidence::{project, Diagnostic, Stream};

const RUN: Stream = Stream {
    origin: 1,
    revision: 3,
};

#[test]
fn compounder_keeps_the_first_selected_cause_and_accounts_for_every_gap() {
    let check = (0..10000).map(|i| match i {
        9000 => Diagnostic {
            location: "src/a.rs:5:2",
            message: "missing input 🧪 here",
        },
        9001.. => Diagnostic {
            location: "src/b.rs:6:3",
            message: "dependent failure",
        },
        _ => Diagnostic {
            location: "other",
            message: "ok",
        },
    });
    let view = project(RUN, check, 1, 16, |row| row.location.starts_with("src/"));
    assert_eq!((view.excluded, view.omitted), (9000, 999));
    assert_eq!(view.records.len(), 1);
    let cause = &view.records[0];
    assert_eq!(cause.locator.index, 9000);
    assert_eq!(cause.location, "src/a.rs:5:2");
    assert_eq!(cause.message, "missing input ");
    assert!(cause.truncated);
}

#[test]
fn oversized_locations_are_never_reported_as_another_file() {
    let row = || Diagnostic {
        location: "file2",
        message: "error",
    };
    for (count, bytes) in [(0, 5), (1, 4)] {
        let view = project(RUN, [row()], count, bytes, |_| true);
        assert!(view.records.is_empty());
        assert_eq!(view.omitted, 1);
    }
    let full = project(RUN, [row()], 1, 5, |_| true);
    assert!(!full.records[0].truncated);
    assert_eq!(full.omitted, 0);
}

#[test]
fn identical_fragments_resolve_only_in_the_current_authorized_stream() {
    let row = || Diagnostic {
        location: "a.rs",
        message: "private diagnostic",
    };
    let other = Stream { origin: 2, ..RUN };
    let page = |stream| project(stream, [row()], 1, 7, |_| true);
    let left = page(RUN);
    let right = page(other);
    let a = &left.records[0];
    let b = &right.records[0];
    assert!(a.truncated && b.truncated);
    assert_eq!(a.message, b.message);
    assert_ne!(a.locator, b.locator);
    let rows = [row()];
    let original = a.locator.resolve(RUN, &rows, |id| id.index == 0).unwrap();
    assert_eq!(original.message, "private diagnostic");
    assert!(a.locator.resolve(RUN, &rows, |_| false).is_none());
    assert!(a.locator.resolve(other, &rows, |_| true).is_none());
    let rebuilt = Stream { revision: 4, ..RUN };
    assert!(a.locator.resolve(rebuilt, &rows, |_| true).is_none());
    assert!(a.locator.resolve(RUN, &[], |_| true).is_none());
    let log = format!("{:?}", a.locator);
    assert!(!log.contains("private") && !log.contains("a.rs"));
}
