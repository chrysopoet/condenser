//! Which format a command line prints.

use poet_filter::{detect, Format};

#[test]
fn each_command_line_has_its_format() {
    let cases = [
        ("cargo test", Format::CargoTest),
        ("cargo test --quiet -p app", Format::CargoTest),
        ("cargo +nightly test", Format::CargoTest),
        ("cargo nextest run", Format::CargoTest),
        ("pytest -v", Format::Runner),
        ("python3 -m pytest", Format::Runner),
        ("node --test", Format::Runner),
        ("node app.js --test", Format::Plain),
        ("npx jest", Format::Runner),
        ("vitest run", Format::Runner),
        ("tsc --noEmit", Format::Plain),
        ("clang -c calc.c", Format::Plain),
        ("RUST_BACKTRACE=1 cargo test 2>&1", Format::CargoTest),
        ("cd app && cargo build --release 2>&1", Format::Cargo),
        ("cargo clippy --all-targets -- -D warnings", Format::Cargo),
        ("/usr/local/bin/cargo check", Format::Cargo),
        ("cargo fmt --check", Format::Plain),
        ("grep -rn TODO src", Format::Grep),
        ("rg -n 'fn main'", Format::Grep),
        ("git grep -n Format", Format::Grep),
        ("git log --oneline", Format::Plain),
        ("sed -n '1,40p' src/lib.rs", Format::Exact),
        ("sed 's/a/b/' file", Format::Plain),
        ("cargo test 2>&1 | tail -20", Format::Exact),
        ("cat Cargo.toml", Format::Exact),
        ("time cargo test", Format::CargoTest),
        ("env RUST_LOG=debug cargo run", Format::Cargo),
        ("go test ./...", Format::GoTest),
        ("go test -v -run TestAdd ./pkg/...", Format::GoTest),
        ("go -C service test -race ./...", Format::GoTest),
        ("CGO_ENABLED=0 go build -o bin/app ./cmd/app", Format::Go),
        ("go vet ./...", Format::Go),
        ("go run ./cmd/app", Format::Go),
        ("go mod tidy", Format::Go),
        ("/usr/local/go/bin/go install ./...", Format::Go),
        ("go fmt ./...", Format::Plain),
        ("go env GOPATH", Format::Plain),
        ("go test ./... 2>&1 | tail -30", Format::Exact),
        ("make test", Format::Plain),
        ("", Format::Plain),
    ];
    for (command, format) in cases {
        assert_eq!(detect(command), format, "{command}");
    }
}

#[test]
fn an_operator_inside_quotes_does_not_end_the_stage() {
    assert_eq!(detect("grep -n 'a | b' file"), Format::Grep);
    assert_eq!(detect("cargo test -- \"x && y\""), Format::CargoTest);
}

#[test]
fn a_redirection_is_not_a_background_operator() {
    assert_eq!(detect("cargo build &> log"), Format::Cargo);
    assert_eq!(detect("cargo build 2>&1"), Format::Cargo);
}

#[test]
fn every_format_is_found_by_its_name() {
    for format in Format::ALL {
        assert_eq!(Format::from_name(format.name()), Some(format));
        assert!(!format.about().is_empty());
    }
    assert_eq!(Format::from_name("nonsense"), None);
}

#[test]
fn only_exact_output_has_no_budget() {
    for format in Format::ALL {
        assert_eq!(format.has_budget(), format != Format::Exact, "{format:?}");
    }
}
