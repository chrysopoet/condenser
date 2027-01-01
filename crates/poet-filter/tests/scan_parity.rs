//! Byte-for-byte parity between the byte-oriented branchless/SWAR scanner and a straightforward
//! scalar `chars()` reference across all real fixtures, CRLF line endings, multi-byte UTF-8, and
//! malformed/truncated ECMA-48 escape sequences.

use std::fs;
use std::path::Path;

use poet_filter::{condense, condense_reader, detect, Format, Options};

const FIXTURES: [(&str, &str); 21] = [
    ("nextest", "cargo nextest run --status-level pass"),
    ("pytest", "pytest -v test_calc.py"),
    ("node", "node --test --test-reporter=tap node.js"),
    ("jest", "jest --runInBand calc.test.js"),
    ("vitest", "vitest run --globals calc.test.js"),
    ("tsc", "tsc --noEmit --skipLibCheck calc.ts"),
    ("clang", "clang -fsyntax-only calc.c"),
    ("go-test", "go test ./..."),
    ("go-test-v", "go test -v ./..."),
    ("go-build", "go build ./..."),
    ("go-download", "go build ./..."),
    ("go-race", "go test -race ./f"),
    ("cargo-test", "cargo test"),
    ("cargo-error", "cargo build"),
    ("cargo-panic", "cargo test"),
    ("cargo-build", "cargo build"),
    ("cargo-warn", "cargo build"),
    ("cargo-clippy", "cargo clippy"),
    ("python", "python3 t.py"),
    ("git", "git checkout nosuch"),
    ("grep", "grep -rn 'fn ' crates/poet-filter/src"),
];

/// Reference ECMA-48 stripper using `str::chars().peekable()` directly.
fn reference_strip_escape_codes(text: &str) -> String {
    if !text.contains('\u{1b}') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('[') => {
                chars.next();
                while chars
                    .next_if(|next| ('\u{30}'..='\u{3f}').contains(next))
                    .is_some()
                {}
                while chars
                    .next_if(|next| ('\u{20}'..='\u{2f}').contains(next))
                    .is_some()
                {}
                chars.next_if(|next| ('\u{40}'..='\u{7e}').contains(next));
            }
            Some(']' | 'P' | 'X' | '^' | '_') => {
                chars.next();
                while let Some(next) = chars.next_if(|next| !matches!(next, '\u{18}' | '\u{1a}')) {
                    if next == '\u{7}' {
                        break;
                    }
                    if next == '\u{1b}' {
                        chars.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            Some('\u{20}'..='\u{2f}') => {
                while chars
                    .next_if(|next| ('\u{20}'..='\u{2f}').contains(next))
                    .is_some()
                {}
                chars.next_if(|next| ('\u{30}'..='\u{7e}').contains(next));
            }
            Some('\u{30}'..='\u{7e}') => {
                chars.next();
            }
            _ => {}
        }
    }
    out
}

fn read_fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn byte_scanner_matches_reference_across_fixtures_crlf_and_utf8() {
    // 1. Every real fixture matches byte-for-byte between batch, streaming, and CRLF-converted input
    //    across default, small, and zero budgets.
    for (name, command) in FIXTURES {
        let input = read_fixture(&format!("{name}.txt"));
        let crlf = input.replace('\n', "\r\n");
        let format = detect(command);
        for budget in [0, 120, 4000] {
            let options = Options::new(format).with_budget(budget);
            let batch_lf = condense(&input, &options);
            let stream_lf = condense_reader(input.as_bytes(), &options).unwrap().output;
            let batch_crlf = condense(&crlf, &options);
            let stream_crlf = condense_reader(crlf.as_bytes(), &options).unwrap().output;
            assert_eq!(stream_lf, batch_lf, "lf stream!=batch for {name} @{budget}");
            assert_eq!(batch_crlf, batch_lf, "crlf batch!=lf for {name} @{budget}");
            assert_eq!(
                stream_crlf, batch_lf,
                "crlf stream!=lf for {name} @{budget}"
            );
        }
    }

    // 2. ECMA-48 CSI, OSC, DCS, SOS, PM, APC, CAN/SUB cancellations, truncated escapes,
    //    Unicode whitespace (\u{00a0}, \u{2003}, \u{3000}), CJK, and 4-byte emoji edge cases.
    let edge_cases = [
        "\x1b[31merror: boom\x1b[0m",
        "prefix \x1b[1;38;5;208m🦀 Rust UTF-8 日本語\x1b[0m suffix",
        "\x1b]0;window title with emoji 🚀\x07visible",
        "\x1b]8;;https://example.org\x1b\\link\x1b]8;;\x1b\\",
        "\x1bPignored\x18kept-after-can and \x1b_ignored\x1akept-after-sub",
        "\x1b(Bhello \x1b7world\x1b",
        "\x1b[31🦀cut-before-multibyte",
        "\x1b🦀bare-esc-before-multibyte",
        "   \t\u{00a0}\u{2003}\u{3000}   ",
        "duplicate line — café",
        "duplicate line — café",
        "ValueError",
        "RuntimeException: failed on ☃",
        "error[E0308]: mismatched types",
        "   Compiling crate_a v0.1.0",
        "test alpha::beta ... ok",
        "test alpha::gamma ... FAILED",
        "............. 13/13",
    ];

    for case in edge_cases {
        let expected_plain = reference_strip_escape_codes(case);
        // Plain mode with huge budget returns a single non-blank line stripped identically.
        if !expected_plain.trim().is_empty() {
            let single = format!("{case}\n");
            let opts = Options::new(Format::Plain).with_budget(10_000);
            let got_batch = condense(&single, &opts);
            let got_stream = condense_reader(single.as_bytes(), &opts).unwrap().output;
            assert_eq!(
                got_batch.text,
                format!("{expected_plain}\n"),
                "case={case:?}"
            );
            assert_eq!(got_stream, got_batch, "stream parity case={case:?}");
        }
    }

    // 3. Combined CRLF + Unicode + dense ANSI multi-line corpus across all formats.
    let mut corpus = String::new();
    for i in 0..40 {
        corpus.push_str(&format!("\x1b[32m   Compiling pkg_{i} v0.1.{i}\x1b[0m\r\n"));
        corpus.push_str(&format!("test mod_{i}::ok_{i} ... ok\r\n"));
        corpus.push_str("  \u{00a0}\u{3000}\r\n");
        corpus.push_str(&format!(
            "log {i}: café 日本語 🚀 \x1b[33mwarn\x1b[0m \x1b]0;osc\x07end\r\n"
        ));
    }
    corpus.push_str("\x1b[1;31merror[E0277]: trait bound `Foo: Bar` not satisfied\x1b[0m\r\n");
    corpus.push_str("ValueError\r\n");
    corpus.push_str("test mod_0::fail ... FAILED\r\n");

    let lf_corpus = corpus.replace("\r\n", "\n");
    for format in [
        Format::Cargo,
        Format::CargoTest,
        Format::Go,
        Format::GoTest,
        Format::Plain,
        Format::Runner,
        Format::Grep,
    ] {
        for budget in [0, 80, 500, 10_000] {
            let opts = Options::new(format).with_budget(budget);
            let a = condense(&corpus, &opts);
            let b = condense(&lf_corpus, &opts);
            let c = condense_reader(corpus.as_bytes(), &opts).unwrap().output;
            let d = condense_reader(lf_corpus.as_bytes(), &opts).unwrap().output;
            assert_eq!(a, b, "{format:?} @{budget} crlf!=lf");
            assert_eq!(a, c, "{format:?} @{budget} stream-crlf!=batch");
            assert_eq!(a, d, "{format:?} @{budget} stream-lf!=batch");
            // Exact Unicode scalar count parity on budget charging.
            let report = condense_reader(lf_corpus.as_bytes(), &opts).unwrap();
            assert_eq!(
                report.charged,
                report.output.text.chars().count(),
                "{format:?} @{budget} char count parity"
            );
        }
    }
}
