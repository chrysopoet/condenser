//! poet-filter cuts a command's output to what its reader needs, before the reader takes it in. It
//! drops lines it knows carry no decision (a build tool's status lines, tests that passed), writes
//! repeated file names once, and fits what is left in a budget of characters: the head and the
//! tail stay, and so does every line that reports a failure, with the lines around it. Each run
//! of dropped lines is replaced by one marker that says how many lines went, and where they were.
//!
//! Its rules are exact: they match the structure of a line in a known format, never free wording,
//! and a line no rule knows is kept unless the budget needs its place. Output the caller chose
//! line by line (a file printed with `sed -n`, `head` or `cat`) is never cut.
//!
//! The crate is the whole of the rules and does no I/O: the caller reads the output, picks the
//! [`Format`] (or lets [`detect`] pick it from the command line) and writes the result.
//!
//! # Quick start
//!
//! ```
//! use poet_filter::{condense, detect, Format, Options};
//!
//! let output = "   Compiling app v0.1.0\n\
//!               test parse::reads_a_line ... ok\n\
//!               test parse::reads_two_lines ... FAILED\n\
//!               \n\
//!               test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";
//! let format = detect("cargo test --quiet");
//! assert_eq!(format, Format::CargoTest);
//!
//! let condensed = condense(output, &Options::new(format));
//! assert!(condensed.text.contains("reads_two_lines ... FAILED"));
//! assert!(!condensed.text.contains("reads_a_line"));
//! assert_eq!(condensed.dropped_by_rules, 2);
//! ```
#![warn(missing_docs)]

mod budget;
mod condense;
pub mod evidence;
mod failure;
mod format;
pub mod pages;
mod port;
mod rules;
mod scan;
mod stream;

pub use condense::{condense, Condensed, Options, DEFAULT_BUDGET};
pub use failure::is_failure;
pub use format::{detect, Format};
pub use port::{Condenser, Rules};
pub use stream::{condense_reader, Report};
