//! The port behind which the condensing strategy can be replaced (ADR condensing-port).

use crate::condense::{condense, Condensed, Options};

/// A way to condense an output. An implementation keeps every failure line, counts what it
/// dropped, and returns output of [`Format::Exact`](crate::Format::Exact) unchanged; the
/// testkit's contract checks it.
pub trait Condenser {
    /// Condenses `output` as `options` asks: its format, its budget in characters, and where the
    /// caller keeps the whole output.
    fn condense(&self, output: &str, options: &Options) -> Condensed;
}

/// poet-filter's strategy: the rules of the format, then the budget. [`condense`] is this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules;

impl Condenser for Rules {
    fn condense(&self, output: &str, options: &Options) -> Condensed {
        condense(output, options)
    }
}
