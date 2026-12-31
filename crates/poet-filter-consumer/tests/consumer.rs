//! poet-filter used as another product would: through the library, with output it produced itself.

use poet_filter::{condense, detect, is_failure, Format, Options};

#[test]
fn matched_build_failures_keep_their_only_distinguishing_code() {
    let options = Options::new(detect("cargo build")).with_budget(100);
    let noise = "   Compiling app v0.1.0\n".repeat(80);
    let [full, locked] = ["ENOSPC", "EROFS"].map(|code| {
        let raw = format!("{noise}error: writing target/app failed ({code})\n{noise}");
        let result = condense(&raw, &options);
        assert!(result.text.len() < raw.len());
        assert!(result.text.contains(&format!("failed ({code})")));
        result.text
    });
    assert_ne!(full, locked);
    assert_eq!(full.replace("ENOSPC", "?"), locked.replace("EROFS", "?"));
}

/// What a program that ran `cargo test` itself got back.
fn test_run() -> String {
    let mut output = String::from("   Compiling app v0.1.0\n\nrunning 200 tests\n");
    for i in 0..200 {
        output.push_str(&format!("test case_{i} ... ok\n"));
    }
    output.push_str("test case_bad ... FAILED\n\nfailures:\n\n---- case_bad stdout ----\nthread 'case_bad' panicked at src/lib.rs:4:9:\nassertion failed\n\nfailures:\n    case_bad\n\ntest result: FAILED. 200 passed; 1 failed; 0 ignored\n");
    output
}

#[test]
fn a_program_condenses_what_it_ran_and_finds_every_failure() {
    let output = test_run();
    let format = detect("cargo test --workspace");
    assert_eq!(format, Format::CargoTest);
    let condensed = condense(&output, &Options::new(format).with_budget(300));
    for line in output.lines().filter(|line| is_failure(line)) {
        assert!(condensed.text.lines().any(|kept| kept == line), "{line}");
    }
    assert!(condensed.text.len() * 5 < output.len());
    assert_eq!(condensed.dropped_by_rules, 203);
}

#[test]
fn markers_point_to_where_the_program_keeps_the_output() {
    let output: String = (0..3000).map(|i| format!("record {i}\n")).collect();
    let options = Options::new(Format::Plain)
        .with_budget(500)
        .with_full_output("runs/42.log");
    let condensed = condense(&output, &options);
    assert!(condensed.dropped_by_budget > 2000);
    let markers: Vec<&str> = condensed
        .text
        .lines()
        .filter(|line| line.starts_with("[poet-filter: "))
        .collect();
    assert_eq!(markers.len(), 1);
    assert!(markers[0].ends_with(" of runs/42.log]"), "{}", markers[0]);
}

#[test]
fn the_counts_tell_whether_anything_was_cut() {
    let small = condense("all good\n", &Options::new(Format::Plain));
    assert_eq!(small.dropped_by_rules + small.dropped_by_budget, 0);
    assert_eq!(small.text, "all good\n");
}
