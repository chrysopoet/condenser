//! The file format: a file a tool read keeps its lines exactly, and only the budget cuts it.

use poet_filter::{condense, Format, Options};

fn source(count: usize) -> String {
    (1..=count)
        .map(|i| format!("let x{i} = {i}; // same\n"))
        .collect()
}

#[test]
fn a_file_under_the_budget_is_unchanged() {
    let text = "fn main() {\n\n\n}\n";
    let condensed = condense(text, &Options::new(Format::File));
    assert_eq!(condensed.text, text);
    assert_eq!(condensed.dropped_by_rules + condensed.dropped_by_budget, 0);
}

#[test]
fn repeated_and_blank_lines_of_a_file_are_kept() {
    let text = "a\na\n\n\n}\n";
    let condensed = condense(text, &Options::new(Format::File).with_budget(1000));
    assert_eq!(condensed.text, text);
    assert_eq!(condensed.dropped_by_rules, 0);
}

#[test]
fn colour_codes_in_a_file_are_kept() {
    let text = "\u{1b}[31mred\u{1b}[0m\n";
    let condensed = condense(text, &Options::new(Format::File));
    assert_eq!(condensed.text, text);
}

#[test]
fn a_long_file_keeps_its_head_and_tail_and_names_the_lines_dropped() {
    let text = source(400);
    let options = Options::new(Format::File)
        .with_budget(600)
        .with_full_output("src/lib.rs");
    let condensed = condense(&text, &options);

    assert!(condensed.text.starts_with("let x1 = 1; // same\n"));
    assert!(condensed.text.contains("let x400 = 400; // same\n"));
    assert!(condensed.dropped_by_budget > 0);
    let marker = condensed
        .text
        .lines()
        .find(|line| line.starts_with("[poet-filter:"))
        .expect("a marker");
    assert!(marker.contains("dropped from lines"), "{marker}");
    assert!(marker.ends_with("of src/lib.rs]"), "{marker}");
    assert!(condensed.text.len() <= 600 + marker.len() + 200);
}

#[test]
fn every_kept_line_of_a_file_is_one_of_its_input_lines() {
    let text = source(200);
    let condensed = condense(&text, &Options::new(Format::File).with_budget(400));
    for line in condensed.text.lines() {
        if line.starts_with("[poet-filter:") {
            continue;
        }
        assert!(text.lines().any(|input| input == line), "{line}");
    }
}

#[test]
fn a_part_of_a_file_names_its_dropped_lines_by_the_file_s_line_numbers() {
    let text = source(400);
    let options = Options::new(Format::File)
        .with_budget(600)
        .with_full_output("src/lib.rs")
        .with_first_line(101);
    let condensed = condense(&text, &options);
    let marker = condensed
        .text
        .lines()
        .find(|line| line.starts_with("[poet-filter:"))
        .expect("a marker");
    // The output starts at file line 101, so every number in the marker is at least 101.
    let first: usize = marker
        .split("dropped from lines ")
        .nth(1)
        .and_then(|rest| rest.split('-').next())
        .and_then(|number| number.parse().ok())
        .expect("a first line number");
    assert!(first > 101, "{marker}");
}

#[test]
fn the_format_has_a_name_and_a_budget() {
    assert_eq!(Format::from_name("file"), Some(Format::File));
    assert!(Format::File.has_budget());
}
