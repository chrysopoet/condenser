//! Shared fixture inventory and loader for integration tests.

use std::fs;
use std::path::Path;

// Recorded on small local examples with nextest 0.9.154, pytest 8.4.2, Node 26.15,
// Jest 30.5, Vitest 5.1, TypeScript 7.1 and Apple clang 21. Scratch paths are relative
// and whitespace-only lines are empty. No runner installation is needed for replay.
/// Each fixture and the command line that printed it.
pub const FIXTURES: [(&str, &str); 21] = [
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

/// Reads a fixture file under `tests/fixtures/`.
pub fn read_fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}
