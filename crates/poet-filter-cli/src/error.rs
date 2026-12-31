//! The command's errors. Each has a stable code, for `--json`, and an exit code: 2 when the request
//! was wrong, 1 when something outside the request failed.

use std::fmt;
use std::io;

include!("../../../shared/error_codes.rs");

#[derive(Debug)]
pub enum CliError {
    /// The command line was wrong.
    Usage(String),
    /// `--format` named no format.
    UnknownFormat(String),
    /// A setting from the environment could not be read: its variable and its value.
    InvalidSetting {
        variable: &'static str,
        value: String,
    },
    /// Standard input could not be read.
    Input(io::Error),
}

error_codes! {
    CliError;
    CliError::Usage(_) => "usage", CliError::Usage("x".into());
    CliError::UnknownFormat(_) => "unknown_format", CliError::UnknownFormat("x".into());
    CliError::InvalidSetting { .. } => "invalid_setting", CliError::InvalidSetting { variable: "X", value: "x".into() };
    CliError::Input(_) => "unreadable_input", CliError::Input(io::Error::other("x"));
}

impl CliError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) | Self::UnknownFormat(_) | Self::InvalidSetting { .. } => 2,
            Self::Input(_) => 1,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(detail) => write!(f, "{detail}"),
            Self::UnknownFormat(name) => {
                let names: Vec<&str> = poet_filter::Format::ALL.iter().map(|f| f.name()).collect();
                write!(
                    f,
                    "no format is named '{name}'; the formats are {}",
                    names.join(", ")
                )
            }
            Self::InvalidSetting { variable, value } => write!(
                f,
                "{variable} is '{value}', not a number of characters; unset it or give --budget"
            ),
            Self::Input(error) => write!(f, "could not read standard input: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_returns_its_row_code() {
        for (error, code) in examples() {
            assert_eq!(error.code(), code);
        }
    }

    #[test]
    fn the_listed_codes_are_unique_lower_snake_case_and_are_the_rows() {
        let mut sorted = CODES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), CODES.len(), "a code appears twice");
        assert_eq!(examples().len(), CODES.len());
        for code in CODES {
            assert!(
                !code.is_empty() && code.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{code}"
            );
        }
    }

    #[test]
    fn a_wrong_request_exits_2_and_an_outside_failure_exits_1() {
        for (error, _) in examples() {
            let expected = match error.code() {
                "usage" | "unknown_format" | "invalid_setting" => 2,
                _ => 1,
            };
            assert_eq!(error.exit_code(), expected, "{}", error.code());
        }
    }
}
