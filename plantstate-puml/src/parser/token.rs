//! Whitespace, comments, keywords and symbols.

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::{Parser, branch, combinator, error, multi, sequence};

use super::name;
use super::syntax_error::{ParseResult, SyntaxError};

/// Skips whitespace, line breaks and comments between statements.
pub(super) fn trivia(input: &str) -> ParseResult<'_, ()> {
    let line_comment = (character::char('\''), bytes::take_while(|c| c != '\n'));
    let block_comment = (
        bytes::tag("/'"),
        combinator::cut(error::context(
            "the comment to be closed by `'/`",
            (bytes::take_until("'/"), bytes::tag("'/")),
        )),
    );
    let trivia = branch::alt((
        combinator::value((), character::multispace1),
        combinator::value((), line_comment),
        combinator::value((), block_comment),
    ));
    combinator::value((), multi::many0_count(trivia)).parse(input)
}

/// Parses the remainder of a line and returns it without surrounding whitespace.
pub(super) fn rest_of_line(input: &str) -> ParseResult<'_, &str> {
    let text = bytes::take_while(|c| c != '\r' && c != '\n');
    sequence::terminated(combinator::map(text, str::trim), end_of_line).parse(input)
}

pub(super) fn end_of_line(input: &str) -> ParseResult<'_, ()> {
    let end = branch::alt((character::line_ending, combinator::eof));
    let end = error::context("end of line", end);
    combinator::value((), sequence::preceded(character::space0, end)).parse(input)
}

/// Parses `word` as long as it is not just the beginning of a longer word.
pub(super) fn keyword<'src>(
    word: &'static str,
) -> impl Parser<&'src str, Output = &'src str, Error = SyntaxError<'src>> {
    sequence::terminated(
        bytes::tag(word),
        combinator::not(character::satisfy(name::is_identifier_character)),
    )
}

/// Parses `text` and reports a mismatch using `description`.
pub(super) fn symbol<'src>(
    description: &'static str,
    text: &'static str,
) -> impl Parser<&'src str, Output = &'src str, Error = SyntaxError<'src>> {
    error::context(description, bytes::tag(text))
}

/// Allows for spaces around `parser`, but not for line breaks.
pub(super) fn spaced<'src, P>(
    parser: P,
) -> impl Parser<&'src str, Output = P::Output, Error = SyntaxError<'src>>
where
    P: Parser<&'src str, Error = SyntaxError<'src>>,
{
    sequence::delimited(character::space0, parser, character::space0)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;

    #[test]
    fn trivia_is_whitespace_line_breaks_and_comments() {
        for source in [
            "",
            " \t\r\n ",
            "' A -> B\n",
            "/' A\n -> B '/",
            "'a\n\n/'b'/ 'c",
        ] {
            assert_eq!(trivia(source).unwrap(), ("", ()), "{source:?}");
        }
        assert_eq!(trivia(" 'a\n A ' b").unwrap(), ("A ' b", ()));
    }

    #[test]
    fn an_unclosed_comment_is_a_failure() {
        let error = test_support::syntax_failure(trivia(" /' a"));

        assert_eq!(error.expected, ["the comment to be closed by `'/`"]);
        assert_eq!(error.remaining, " a");
    }

    #[test]
    fn a_line_ends_with_a_line_break_or_the_input() {
        for (source, remaining) in [("", ""), (" \t", ""), ("\nA", "A"), (" \r\n A", " A")] {
            assert_eq!(end_of_line(source).unwrap(), (remaining, ()), "{source:?}");
        }

        let error = test_support::syntax_error(end_of_line("  A"));
        assert_eq!(error.expected, ["end of line"]);
        assert_eq!(error.remaining, "A");
    }

    #[test]
    fn the_rest_of_a_line_is_trimmed() {
        assert_eq!(rest_of_line("  a b \r\nc").unwrap(), ("c", "a b"));
        assert_eq!(rest_of_line("").unwrap(), ("", ""));
    }

    #[test]
    fn a_keyword_is_not_the_beginning_of_a_longer_word() {
        for (source, remaining) in [("state", ""), ("state A", " A"), ("state-", "-")] {
            assert_eq!(
                keyword("state").parse(source).unwrap(),
                (remaining, "state"),
                "{source}"
            );
        }
        for source in [
            "states",
            "state1",
            "state_",
            "state\u{301}",
            "stat",
            " state",
        ] {
            test_support::syntax_error(keyword("state").parse(source));
        }
    }

    #[test]
    fn a_missing_symbol_is_reported_by_its_description() {
        assert_eq!(symbol("`}`", "}").parse("} A").unwrap(), (" A", "}"));

        let error = test_support::syntax_error(symbol("`}`", "}").parse("A"));
        assert_eq!(error.expected, ["`}`"]);
        assert_eq!(error.remaining, "A");
    }

    #[test]
    fn spaced_does_not_skip_line_breaks() {
        let mut comma = spaced(character::char(','));

        assert_eq!(comma.parse(" \t, \nA").unwrap(), ("\nA", ','));
        test_support::syntax_error(comma.parse("\n,"));
    }
}
