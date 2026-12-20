//! The error returned for malformed diagrams.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Describes where and why parsing a diagram failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct ParseError {
    line: usize,
    column: usize,
    expected: Vec<&'static str>,
}

impl ParseError {
    /// Creates an error for the position in `source` at which `remaining` starts.
    ///
    /// `remaining` must be a suffix of `source`.
    pub(crate) fn new(source: &str, remaining: &str, expected: Vec<&'static str>) -> Self {
        let consumed = source.strip_suffix(remaining).unwrap_or(source);
        let line_start = consumed.rfind('\n').map_or(0, |index| index + 1);
        Self {
            line: consumed.matches('\n').count() + 1,
            column: consumed[line_start..].chars().count() + 1,
            expected,
        }
    }

    /// Returns the line of the error, starting at 1.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the column of the error in characters, starting at 1.
    #[must_use]
    pub fn column(&self) -> usize {
        self.column
    }
}

impl Display for ParseError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}: ", self.line, self.column)?;
        match self.expected.as_slice() {
            [] => write!(formatter, "unexpected input"),
            [only] => write!(formatter, "expected {only}"),
            [first @ .., last] => write!(formatter, "expected {} or {last}", first.join(", ")),
        }
    }
}

impl Error for ParseError {}
