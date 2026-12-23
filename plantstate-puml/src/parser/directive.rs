//! Lines that only affect the layout.

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::{Parser, branch, combinator, multi, sequence};

use super::syntax_error::ParseResult;
use super::token;

/// Parses directives which have no influence on the state machine itself.
pub(super) fn directive(input: &str) -> ParseResult<'_, ()> {
    branch::alt((skinparam, directive_with_argument, layout_direction)).parse(input)
}

/// Parses `skinparam`, whose parameters may be enclosed in braces.
fn skinparam(input: &str) -> ParseResult<'_, ()> {
    let skinparam = (
        token::keyword("skinparam"),
        combinator::opt(bytes::is_not("{\r\n")),
        combinator::opt(braces),
        token::end_of_line,
    );
    combinator::value((), skinparam).parse(input)
}

fn directive_with_argument(input: &str) -> ParseResult<'_, ()> {
    let name = branch::alt((
        token::keyword("hide"),
        token::keyword("scale"),
        token::keyword("title"),
        token::keyword("!pragma"),
        token::keyword("!theme"),
    ));
    let directive = (
        name,
        character::space1,
        bytes::is_not("\r\n"),
        token::end_of_line,
    );
    combinator::value((), directive).parse(input)
}

fn layout_direction(input: &str) -> ParseResult<'_, ()> {
    let direction = branch::alt((
        bytes::tag("left to right direction"),
        bytes::tag("top to bottom direction"),
    ));
    sequence::preceded(direction, token::end_of_line).parse(input)
}

/// Skips balanced braces and everything within them.
fn braces(input: &str) -> ParseResult<'_, ()> {
    let content = branch::alt((combinator::value((), bytes::is_not("{}")), braces));
    sequence::delimited(
        character::char('{'),
        combinator::value((), multi::many0_count(content)),
        combinator::cut(token::symbol("`}`", "}")),
    )
    .parse(input)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;

    #[test]
    fn a_directive_is_skipped_with_its_line() {
        for source in [
            "skinparam linetype polyline",
            "skinparam state {\n  A<<s>> {\n  }\n}",
            "hide empty description",
            "scale 2",
            "title A -> B : c",
            "!pragma layout smetana",
            "!theme plain",
            "left to right direction",
            "top to bottom direction ",
        ] {
            assert_eq!(
                directive(&format!("{source}\nA")).unwrap(),
                ("A", ()),
                "{source}"
            );
        }
    }

    #[test]
    fn unknown_and_incomplete_directives_are_rejected() {
        for source in ["show a", "titles a", "title", "hide\na", "left to right"] {
            test_support::syntax_error(directive(source));
        }
    }

    #[test]
    fn braces_are_balanced() {
        assert_eq!(braces("{a{b}\n{}c} d").unwrap(), (" d", ()));

        test_support::syntax_error(braces("a"));
        for source in ["{", "{a{b}"] {
            assert_eq!(
                test_support::syntax_failure(braces(source)).expected,
                ["`}`"],
                "{source}"
            );
        }
    }
}
