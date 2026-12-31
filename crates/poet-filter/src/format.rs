//! The formats poet-filter knows, and how a command line picks one.

/// A kind of output, which decides the rules that apply to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// A Rust build: `cargo build`, `check`, `clippy`, `run`, `doc`. Status lines are dropped.
    Cargo,
    /// A Rust test run: `cargo test`, `cargo nextest`. Status lines, passing and ignored tests are
    /// dropped.
    CargoTest,
    /// A Go build: `go build`, `vet`, `run`, `install`, `generate`, `get`, `mod`. Module download
    /// lines are dropped.
    Go,
    /// A Go test run: `go test`. Module download lines, tests that passed or were skipped (with
    /// their output under `-v`), passing package summaries and packages with no tests are dropped.
    GoTest,
    /// Pytest and JavaScript test runners with structured test verdicts.
    Runner,
    /// Search results as `grep -n` and `rg -n` print them: a file name written on many lines in a
    /// row is written once above them.
    Grep,
    /// Output the caller chose line by line, such as a file printed with `sed -n`, `head` or
    /// `cat`. Nothing is dropped and the budget does not apply.
    Exact,
    /// The text of a file a tool read, such as a `read_file` result. Its lines and colour codes
    /// are never changed; only the budget cuts it, and its marker names the lines it dropped.
    File,
    /// Any other output. Only the budget applies.
    Plain,
}

impl Format {
    /// Every format, in the order help and the schema list them.
    pub const ALL: [Format; 9] = [
        Format::Cargo,
        Format::CargoTest,
        Format::Go,
        Format::GoTest,
        Format::Runner,
        Format::Grep,
        Format::Exact,
        Format::File,
        Format::Plain,
    ];

    /// The name a caller gives, such as `cargo-test`.
    pub fn name(self) -> &'static str {
        match self {
            Format::Cargo => "cargo",
            Format::CargoTest => "cargo-test",
            Format::Go => "go",
            Format::GoTest => "go-test",
            Format::Runner => "runner",
            Format::Grep => "grep",
            Format::Exact => "exact",
            Format::File => "file",
            Format::Plain => "plain",
        }
    }

    /// One line on what the format drops.
    pub fn about(self) -> &'static str {
        match self {
            Format::Cargo => "a Rust build: drops cargo's status, count and hint lines",
            Format::CargoTest => {
                "a Rust test run: drops cargo's status, count and hint lines and the tests that passed or were ignored"
            }
            Format::Go => "a Go build: drops go's module download lines",
            Format::Runner => "pytest and JavaScript tests: drops passing pytest and TAP verdicts",
            Format::GoTest => {
                "a Go test run: drops go's module download lines, the tests that passed or were skipped with their output, and passing package summaries"
            }
            Format::Grep => {
                "search results (grep -n, rg -n): writes a file name once above its matching lines"
            }
            Format::Exact => "output chosen line by line (sed -n, head, tail, cat): never cut",
            Format::File => {
                "a file a tool read: lines never changed, the budget keeps its head and tail"
            }
            Format::Plain => {
                "any other output: drops repeated and extra blank lines, removes colour codes"
            }
        }
    }

    /// The format with this name.
    pub fn from_name(name: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|format| format.name() == name)
    }

    /// Whether the budget may drop lines of this format.
    pub fn has_budget(self) -> bool {
        self != Format::Exact
    }
}

/// The format of what `command`, a shell command line, prints. The command that prints is the
/// last stage of the last pipeline: `cd app && cargo test 2>&1 | tail -20` prints what `tail`
/// prints, which is [`Format::Exact`]. A command no rule knows is [`Format::Plain`].
pub fn detect(command: &str) -> Format {
    let words = last_stage(command);
    let mut words = words.iter().map(String::as_str).skip_while(|word| {
        is_assignment(word) || matches!(*word, "exec" | "time" | "env" | "command")
    });
    let Some(program) = words.next() else {
        return Format::Plain;
    };
    let program = program.rsplit('/').next().unwrap_or(program);
    match program {
        "pytest" | "py.test" | "jest" | "vitest" => Format::Runner,
        "python" | "python3" if words.next() == Some("-m") && words.next() == Some("pytest") => {
            Format::Runner
        }
        "node" if words.next() == Some("--test") => Format::Runner,
        "npx" if matches!(words.next(), Some("jest" | "vitest")) => Format::Runner,
        "cargo" => {
            let subcommand = words.find(|word| !word.starts_with('-') && !word.starts_with('+'));
            match subcommand {
                Some("test" | "nextest" | "t") => Format::CargoTest,
                Some(
                    "build" | "b" | "check" | "c" | "clippy" | "run" | "r" | "doc" | "install",
                ) => Format::Cargo,
                _ => Format::Plain,
            }
        }
        "go" => {
            // `go -C dir test`: the flag before the subcommand takes a value.
            let mut subcommand = None;
            while let Some(word) = words.next() {
                if word == "-C" {
                    words.next();
                } else if !word.starts_with('-') {
                    subcommand = Some(word);
                    break;
                }
            }
            match subcommand {
                Some("test") => Format::GoTest,
                Some("build" | "vet" | "run" | "install" | "generate" | "get" | "mod") => {
                    Format::Go
                }
                _ => Format::Plain,
            }
        }
        "grep" | "egrep" | "fgrep" | "rg" => Format::Grep,
        "git" => match words.find(|word| !word.starts_with('-')) {
            Some("grep") => Format::Grep,
            _ => Format::Plain,
        },
        "sed" => {
            if words.any(|word| word == "-n" || word.starts_with("-n")) {
                Format::Exact
            } else {
                Format::Plain
            }
        }
        "head" | "tail" | "cat" | "nl" | "wc" => Format::Exact,
        _ => Format::Plain,
    }
}

/// Whether a word sets a variable for the command, such as `RUST_LOG=debug`.
fn is_assignment(word: &str) -> bool {
    match word.split_once('=') {
        Some((name, _)) => {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit())
        }
        None => false,
    }
}

/// The words of the last stage of the last pipeline of a command line. Quotes group words and
/// hide the operators inside them; a backslash escapes the next character.
fn last_stage(command: &str) -> Vec<String> {
    let mut stage: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = command.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                in_word = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    word.push(next);
                    in_word = true;
                }
            }
            ' ' | '\t' => end_word(&mut stage, &mut word, &mut in_word),
            '|' | ';' | '\n' | '&' => {
                // `2>&1` and `&>` are redirections, not operators.
                if c == '&' && (word.ends_with('>') || chars.peek() == Some(&'>')) {
                    word.push(c);
                    in_word = true;
                    continue;
                }
                if (c == '|' || c == '&') && chars.peek() == Some(&c) {
                    chars.next();
                }
                end_word(&mut stage, &mut word, &mut in_word);
                if !stage.is_empty() {
                    stage.clear();
                }
            }
            _ => {
                word.push(c);
                in_word = true;
            }
        }
    }
    end_word(&mut stage, &mut word, &mut in_word);
    stage
}

fn end_word(stage: &mut Vec<String>, word: &mut String, in_word: &mut bool) {
    if *in_word {
        stage.push(std::mem::take(word));
        *in_word = false;
    }
}
