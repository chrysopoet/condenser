use condenser::evidence::{project, Diagnostic};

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
    let view = project(check, 1, 16, |row| row.location.starts_with("src/"));
    assert_eq!((view.excluded, view.omitted), (9000, 999));
    assert_eq!(view.records.len(), 1);
    let cause = &view.records[0];
    assert_eq!(cause.index, 9000);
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
        let view = project([row()], count, bytes, |_| true);
        assert!(view.records.is_empty());
        assert_eq!(view.omitted, 1);
    }
    let full = project([row()], 1, 5, |_| true);
    assert!(!full.records[0].truncated);
    assert_eq!(full.omitted, 0);
}
