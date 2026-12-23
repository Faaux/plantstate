//! The error of a single parser, before its position in the source is known.

use nom::IResult;
use nom::error::{ContextError, ErrorKind, ParseError};

/// The result of running a parser on a part of the source.
pub(super) type ParseResult<'src, T> = IResult<&'src str, T, SyntaxError<'src>>;

/// The error type used while parsing, which keeps track of what would have been accepted.
#[derive(Debug)]
pub(super) struct SyntaxError<'src> {
    pub(super) remaining: &'src str,
    pub(super) expected: Vec<&'static str>,
}

impl<'src> ParseError<&'src str> for SyntaxError<'src> {
    fn from_error_kind(remaining: &'src str, _kind: ErrorKind) -> Self {
        Self {
            remaining,
            expected: Vec::new(),
        }
    }

    fn append(_remaining: &'src str, _kind: ErrorKind, other: Self) -> Self {
        other
    }

    /// Keeps the error of the alternative that got the furthest, or merges them if they are tied.
    fn or(mut self, other: Self) -> Self {
        if self.remaining.len() < other.remaining.len() {
            return self;
        }
        if self.remaining.len() > other.remaining.len() {
            return other;
        }
        for expected in other.expected {
            if !self.expected.contains(&expected) {
                self.expected.push(expected);
            }
        }
        self
    }
}

impl<'src> ContextError<&'src str> for SyntaxError<'src> {
    /// Describes what was expected, unless a nested parser already did so more precisely.
    fn add_context(remaining: &'src str, expected: &'static str, other: Self) -> Self {
        if other.expected.is_empty() {
            Self {
                remaining,
                expected: vec![expected],
            }
        } else {
            other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error<'src>(remaining: &'src str, expected: &[&'static str]) -> SyntaxError<'src> {
        SyntaxError {
            remaining,
            expected: expected.to_vec(),
        }
    }

    #[test]
    fn alternatives_keep_the_error_that_got_the_furthest() {
        for (first, second) in [("b", "a b"), ("a b", "b")] {
            let merged = error(first, &["first"]).or(error(second, &["second"]));
            let furthest = if first == "b" { "first" } else { "second" };

            assert_eq!(merged.remaining, "b");
            assert_eq!(merged.expected, [furthest]);
        }
    }

    #[test]
    fn tied_alternatives_are_merged_without_duplicates() {
        let merged = error("a", &["x", "y"]).or(error("a", &["y", "z"]));

        assert_eq!(merged.expected, ["x", "y", "z"]);
    }

    #[test]
    fn a_context_does_not_replace_a_more_precise_one() {
        let precise = SyntaxError::add_context("a b", "outer", error("b", &["inner"]));
        assert_eq!(precise.remaining, "b");
        assert_eq!(precise.expected, ["inner"]);

        let unknown = SyntaxError::add_context("a b", "outer", error("b", &[]));
        assert_eq!(unknown.remaining, "a b");
        assert_eq!(unknown.expected, ["outer"]);
    }
}
