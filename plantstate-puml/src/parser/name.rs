//! Names of states and paths to Rust items.

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::{Err as NomErr, Parser, branch, combinator, error, multi, sequence};

use super::syntax_error::{ParseResult, SyntaxError};
use super::token;

/// Parses the name of a state, which may be qualified like in `Outer.Inner`.
pub(super) fn state_name(input: &str) -> ParseResult<'_, &str> {
    let inner = sequence::preceded(
        character::char('.'),
        combinator::cut(error::context("the name of a state", identifier)),
    );
    let name = combinator::recognize((identifier, multi::many0_count(inner)));
    error::context("the name of a state", name).parse(input)
}

/// Parses the path to a Rust item, e.g. `name`, `module::name` or `super::name`.
pub(super) fn path(input: &str) -> ParseResult<'_, &str> {
    let segment = || combinator::cut(error::context("an identifier", identifier));
    // Without a root nothing has been parsed yet, so there may just not be a path.
    let first_segment = branch::alt((sequence::preceded(path_root, segment()), identifier));
    let other_segments = multi::many0_count(sequence::preceded(path_separator, segment()));

    combinator::recognize((first_segment, other_segments)).parse(input)
}

/// Parses what a path is relative to: `::`, `crate::`, `self::` or any number of `super::`.
fn path_root(input: &str) -> ParseResult<'_, &str> {
    let parent = || (token::keyword("super"), path_separator);
    let this_module = (
        token::keyword("self"),
        path_separator,
        multi::many0_count(parent()),
    );

    branch::alt((
        path_separator,
        combinator::recognize((token::keyword("crate"), path_separator)),
        combinator::recognize(this_module),
        combinator::recognize(multi::many1_count(parent())),
    ))
    .parse(input)
}

fn path_separator(input: &str) -> ParseResult<'_, &str> {
    bytes::tag("::")(input)
}

/// Whether `name` is a single, non-raw Rust identifier through edition 2024.
pub fn is_valid_rust_identifier(name: &str) -> bool {
    // syn also accepts `gen` for editions before 2024 and ignores surrounding trivia.
    name != "gen"
        && !name.starts_with("r#")
        && syn::parse_str::<syn::Ident>(name).is_ok_and(|ident| ident == name)
}

/// Parses a Rust identifier. Raw identifiers like `r#loop` are not supported.
///
/// Keywords do not allow for backtracking, as this would hide the reason for the error.
pub(super) fn identifier(input: &str) -> ParseResult<'_, &str> {
    let start = character::satisfy(|c| c == '_' || unicode_ident::is_xid_start(c));
    // Otherwise `state r#match` would be parsed as state `r` with a color.
    let name = (
        combinator::opt(bytes::tag("r#")),
        start,
        bytes::take_while(is_identifier_character),
    );
    let (remaining, name) = combinator::recognize(name).parse(input)?;
    if !is_valid_rust_identifier(name) {
        return Err(NomErr::Failure(SyntaxError {
            remaining: input,
            expected: vec![if name.starts_with("r#") {
                "a name without the raw identifier prefix `r#`"
            } else {
                "a name which is not reserved by Rust"
            }],
        }));
    }
    Ok((remaining, name))
}

pub(super) fn is_identifier_character(c: char) -> bool {
    unicode_ident::is_xid_continue(c)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;

    #[test]
    fn parses_identifiers() {
        for name in ["a", "A1", "_a", "a_1", "Größe", "状態", "loops", "Final"] {
            assert_eq!(identifier(name).unwrap(), ("", name));
        }
        for name in ["match", "gen", "Self", "async", "_", "", "1", "1a", "-"] {
            assert!(identifier(name).is_err(), "{name}");
        }
        for name in ["r#match", "r#valid", "name ", "a::b"] {
            assert!(!is_valid_rust_identifier(name), "{name}");
        }
    }

    #[test]
    fn a_combining_mark_can_continue_but_not_start_an_identifier() {
        assert_eq!(identifier("x\u{301}:").unwrap(), (":", "x\u{301}"));
        test_support::syntax_error(identifier("\u{301}x"));
    }

    #[test]
    fn a_reserved_or_raw_identifier_is_a_failure() {
        for (name, expected) in [
            ("match", "a name which is not reserved by Rust"),
            ("r#valid", "a name without the raw identifier prefix `r#`"),
        ] {
            let error = test_support::syntax_failure(identifier(name));

            assert_eq!(error.expected, [expected], "{name}");
            assert_eq!(error.remaining, name);
        }
    }

    #[test]
    fn a_path_is_returned_as_written() {
        for name in [
            "a",
            "a::b::C",
            "::a::b",
            "crate::a",
            "self::a",
            "super::a",
            "super::super::a",
            "self::super::a",
            "crates::a",
        ] {
            assert_eq!(path(name).unwrap(), ("", name));
        }
        assert_eq!(path("a::b: c").unwrap(), (": c", "a::b"));
        assert_eq!(path("a ::b").unwrap(), (" ::b", "a"));
    }

    #[test]
    fn only_a_path_that_has_begun_is_a_failure() {
        for source in ["", "1a", "-", ":a", "[a]"] {
            assert_eq!(test_support::syntax_error(path(source)).remaining, source);
        }
        for (source, remaining) in [
            ("::", ""),
            ("crate::", ""),
            ("super::1", "1"),
            ("a::", ""),
            ("a::b::-", "-"),
            ("a:::b", ":b"),
        ] {
            let error = test_support::syntax_failure(path(source));

            assert_eq!(error.expected, ["an identifier"], "{source}");
            assert_eq!(error.remaining, remaining, "{source}");
        }
    }

    #[test]
    fn a_path_has_its_root_only_at_the_beginning() {
        for (source, remaining) in [
            ("a::crate::b", "crate::b"),
            ("a::super::b", "super::b"),
            ("super::self::a", "self::a"),
            ("crate::super::a", "super::a"),
            ("self", "self"),
            ("crate", "crate"),
        ] {
            let error = test_support::syntax_failure(path(source));

            assert_eq!(
                error.expected,
                ["a name which is not reserved by Rust"],
                "{source}"
            );
            assert_eq!(error.remaining, remaining, "{source}");
        }
    }

    #[test]
    fn a_state_name_may_be_qualified() {
        for name in ["A", "a", "A.B", "C.D.E"] {
            assert_eq!(state_name(name).unwrap(), ("", name));
        }
        assert_eq!(state_name("A::B").unwrap(), ("::B", "A"));
        assert_eq!(
            test_support::syntax_error(state_name("1")).expected,
            ["the name of a state"]
        );
        for (source, remaining) in [("A.", ""), ("A..B", ".B")] {
            let error = test_support::syntax_failure(state_name(source));

            assert_eq!(error.expected, ["the name of a state"], "{source}");
            assert_eq!(error.remaining, remaining, "{source}");
        }
    }
}
