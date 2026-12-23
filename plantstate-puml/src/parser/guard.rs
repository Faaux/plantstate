//! Guard conditions.

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::{Parser, branch, combinator, error, multi, sequence};

use super::name;
use super::syntax_error::ParseResult;
use super::token;
use crate::diagram::Guard;

/// Parses a guard enclosed in brackets, if there is one.
pub(super) fn optional_guard(input: &str) -> ParseResult<'_, Option<Guard<'_>>> {
    let open = token::spaced(character::char('['));
    let close = token::spaced(token::symbol("`]`", "]"));
    let guard = sequence::preceded(open, combinator::cut(sequence::terminated(guard_or, close)));
    combinator::opt(guard).parse(input)
}

fn guard_or(input: &str) -> ParseResult<'_, Guard<'_>> {
    let (input, operands) =
        multi::separated_list1(token::spaced(bytes::tag("||")), guard_and).parse(input)?;
    Ok((input, combine_operands(operands, Guard::Or)))
}

fn guard_and(input: &str) -> ParseResult<'_, Guard<'_>> {
    let (input, operands) =
        multi::separated_list1(token::spaced(bytes::tag("&&")), guard_operand).parse(input)?;
    Ok((input, combine_operands(operands, Guard::And)))
}

/// Parses a name, a negation or a parenthesized guard, one of which has to be present.
fn guard_operand(input: &str) -> ParseResult<'_, Guard<'_>> {
    let operand = branch::alt((
        negation,
        parenthesized,
        combinator::map(name::path, Guard::Named),
    ));
    combinator::cut(error::context("a guard", operand)).parse(input)
}

fn negation(input: &str) -> ParseResult<'_, Guard<'_>> {
    let operand = sequence::preceded((character::char('!'), character::space0), guard_operand);
    combinator::map(operand, |guard| Guard::Not(Box::new(guard))).parse(input)
}

fn parenthesized(input: &str) -> ParseResult<'_, Guard<'_>> {
    sequence::delimited(
        (character::char('('), character::space0),
        guard_or,
        combinator::cut(sequence::preceded(
            character::space0,
            token::symbol("`)`", ")"),
        )),
    )
    .parse(input)
}

/// Applies `combine` unless there is only a single operand, which is returned as is.
fn combine_operands<'src>(
    mut operands: Vec<Guard<'src>>,
    combine: fn(Vec<Guard<'src>>) -> Guard<'src>,
) -> Guard<'src> {
    if operands.len() == 1 {
        operands.swap_remove(0)
    } else {
        combine(operands)
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;

    fn parse_guard(source: &str) -> Guard<'_> {
        let (remaining, guard) = optional_guard(source).expect("the guard should be valid");
        assert_eq!(remaining, "");
        guard.expect("there should be a guard")
    }

    #[test]
    fn respects_precedence_of_guard_operators() {
        let named = Guard::Named;
        let not = |guard| Guard::Not(Box::new(guard));

        assert_eq!(
            parse_guard("[!G1 && (G2 || G3)]"),
            Guard::And(vec![
                not(named("G1")),
                Guard::Or(vec![named("G2"), named("G3")])
            ])
        );
        assert_eq!(
            parse_guard("[a||b&&c||!!d]"),
            Guard::Or(vec![
                named("a"),
                Guard::And(vec![named("b"), named("c")]),
                not(not(named("d"))),
            ])
        );
        assert_eq!(
            parse_guard("[ ! ( a && b ) ]"),
            not(Guard::And(vec![named("a"), named("b")]))
        );
        assert_eq!(parse_guard("[((a))]"), named("a"));
    }

    #[test]
    fn a_guard_is_optional() {
        for source in ["", "a", " / a", "]"] {
            assert_eq!(optional_guard(source).unwrap(), (source, None));
        }
        assert_eq!(
            optional_guard(" [ a::b ] c").unwrap(),
            ("c", Some(Guard::Named("a::b")))
        );
    }

    #[test]
    fn an_incomplete_guard_names_what_is_missing() {
        for (source, expected, remaining) in [
            ("[]", "a guard", "]"),
            ("[!]", "a guard", "]"),
            ("[a && ]", "a guard", "]"),
            ("[a || || b]", "a guard", "|| b]"),
            ("[()]", "a guard", ")]"),
            ("[(a]", "`)`", "]"),
            ("[a)]", "`]`", ")]"),
            ("[a b]", "`]`", "b]"),
            ("[a & b]", "`]`", "& b]"),
            ("[a", "`]`", ""),
        ] {
            let error = test_support::syntax_failure(optional_guard(source));

            assert_eq!(error.expected, [expected], "{source}");
            assert_eq!(error.remaining, remaining, "{source}");
        }
    }
}
