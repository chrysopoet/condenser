//! Compare the incremental strategy to the original batch implementation.
use poet_filter::{condense, condense_reader, Format, Options};
use proptest::prelude::*;
use std::io::BufReader;

fn compare(text: &str, budget: usize, chunk: usize) {
    for format in Format::ALL {
        let options = Options::new(format)
            .with_budget(budget)
            .with_first_line(8)
            .with_full_output("é.log");
        let streamed =
            condense_reader(BufReader::with_capacity(chunk, text.as_bytes()), &options).unwrap();
        assert_eq!(
            streamed.output,
            condense(text, &options),
            "{format:?} budget {budget} chunk {chunk}"
        );
        assert_eq!(streamed.charged, streamed.output.text.chars().count());
        assert!(!streamed.lossy);
    }
}

proptest! {
    #[test]
    fn arbitrary_chunks_keep_the_batch_result(lines in proptest::collection::vec(0usize..13,0..140),budget in 0..800usize,chunk in 1..90usize){
        let examples=["", "  ", "warning: hi", "error: ü", "test x ... ok","=== RUN   TestA","--- PASS: TestA (0.00s)","ok  \tfoo\t0.2s","a:1:hello","a:2:there","✅","one\r","\x1b[32mplain"];
        let text=lines.iter().map(|&i|examples[i]).collect::<Vec<_>>().join("\n");
        compare(&text,budget,chunk);
    }
}

#[test]
fn failure_context_crosses_input_boundaries() {
    let mut text = (0..200)
        .map(|i| format!("{i}: output\r\n"))
        .collect::<String>();
    text.push_str("error: late failure");
    compare(&text, 0, 1);
    let r = condense_reader(text.as_bytes(), &Options::new(Format::Plain).with_budget(0)).unwrap();
    assert_eq!(r.protected, 31);
    assert_eq!(r.clipped, [1]);
    assert!(r.output.text.contains("error: late failure"));
}

#[test]
fn source_offsets_survive_filtering_before_clipping() {
    let text = (1..=100)
        .map(|i| format!("line {i}\r\nline {i}\r\n"))
        .collect::<String>()
        + "tail";
    let options = Options::new(Format::Plain)
        .with_first_line(8)
        .with_budget(0)
        .with_full_output("full.log");
    let r = condense_reader(text.as_bytes(), &options).unwrap();
    assert_eq!(r.output, condense(&text, &options));
    assert!(r
        .output
        .text
        .contains("99 lines dropped from lines 10-206 of full.log"));
    assert_eq!(r.clipped, [8, 208]);
}
