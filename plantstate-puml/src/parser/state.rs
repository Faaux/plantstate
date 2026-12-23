//! Declarations of states.

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::{Parser, combinator, sequence};

use super::body;
use super::name;
use super::syntax_error::ParseResult;
use super::token;
use crate::diagram::{Region, State};

/// Parses the declaration of a state, including the body of a composite state.
pub(super) fn state(input: &str) -> ParseResult<'_, State<'_>> {
    let (input, _) = (token::keyword("state"), character::space1).parse(input)?;
    let (input, label) = combinator::opt(state_label).parse(input)?;
    let (input, name) = name::state_name(input)?;
    let (input, stereotype) = combinator::opt(token::spaced(stereotype)).parse(input)?;
    let (input, _) = combinator::opt(token::spaced(color)).parse(input)?;
    let (input, regions) = combinator::opt(state_body).parse(input)?;
    let (input, _) = token::end_of_line(input)?;
    Ok((
        input,
        State {
            name,
            label,
            stereotype,
            regions: regions.unwrap_or_default(),
        },
    ))
}

/// Parses `"label" as `.
fn state_label(input: &str) -> ParseResult<'_, &str> {
    let label = sequence::delimited(
        character::char('"'),
        bytes::is_not("\"\r\n"),
        character::char('"'),
    );
    let separator = (character::space1, token::keyword("as"), character::space1);
    sequence::terminated(label, separator).parse(input)
}

/// Parses `<<stereotype>>`.
fn stereotype(input: &str) -> ParseResult<'_, &str> {
    sequence::delimited(bytes::tag("<<"), bytes::is_not("<>\r\n"), bytes::tag(">>")).parse(input)
}

/// Parses `#color`.
fn color(input: &str) -> ParseResult<'_, &str> {
    sequence::preceded(character::char('#'), bytes::is_not(" \t\r\n{")).parse(input)
}

/// Parses the regions of a composite state and the braces around them.
fn state_body(input: &str) -> ParseResult<'_, Vec<Region<'_>>> {
    let regions = sequence::delimited(token::end_of_line, body::body, token::symbol("`}`", "}"));
    sequence::preceded(
        token::spaced(character::char('{')),
        combinator::cut(regions),
    )
    .parse(input)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;
    use crate::diagram::Statement;

    #[test]
    fn parses_state_declarations() {
        let state = State {
            name: "A",
            label: None,
            stereotype: None,
            regions: Vec::new(),
        };
        for (source, expected) in [
            ("state A", state.clone()),
            ("state A #pink", state.clone()),
            (
                "state A{\n}",
                State {
                    regions: vec![Region::default()],
                    ..state.clone()
                },
            ),
            (
                "state A <<choice>>",
                State {
                    stereotype: Some("choice"),
                    ..state.clone()
                },
            ),
            (
                "state \"Some label\" as A <<s>> #pink {\n}",
                State {
                    name: "A",
                    label: Some("Some label"),
                    stereotype: Some("s"),
                    regions: vec![Region::default()],
                },
            ),
        ] {
            assert_eq!(super::state(source).unwrap(), ("", expected), "{source}");
        }
    }

    #[test]
    fn a_label_is_quoted_and_followed_by_as() {
        assert_eq!(state_label("\"a b\" as C").unwrap(), ("C", "a b"));
        for source in [
            "\"a\" C",
            "\"a\"as C",
            "\"a\" asC",
            "\"\" as C",
            "\"a\nb\" as C",
            "a as C",
        ] {
            test_support::syntax_error(state_label(source));
        }
    }

    #[test]
    fn a_stereotype_is_enclosed_in_angle_brackets() {
        assert_eq!(stereotype("<<a b>> C").unwrap(), (" C", "a b"));
        for source in ["<a>", "<<>>", "<<a>", "<<a<b>>", "<<a\n>>"] {
            test_support::syntax_error(stereotype(source));
        }
    }

    #[test]
    fn a_color_ends_at_a_space_or_brace() {
        assert_eq!(color("#pink {").unwrap(), (" {", "pink"));
        assert_eq!(color("#pink{").unwrap(), ("{", "pink"));
        for source in ["pink", "#", "# pink"] {
            test_support::syntax_error(color(source));
        }
    }

    #[test]
    fn a_state_body_holds_statements() {
        let (remaining, regions) = state_body(" {\nA -> B\n--\n} C").unwrap();

        assert_eq!(remaining, " C");
        let transition = Statement::Transition(test_support::transition_between("A", "B"));
        assert_eq!(
            regions,
            [
                Region {
                    statements: vec![transition]
                },
                Region::default()
            ]
        );
    }

    #[test]
    fn an_opened_state_body_has_to_be_closed() {
        test_support::syntax_error(state_body("A"));
        for (source, expected) in [
            ("{", "`}`"),
            ("{\nA -> B\n", "`}`"),
            ("{\n@enduml", "`}`"),
            ("{ A -> B\n}", "end of line"),
        ] {
            assert_eq!(
                test_support::syntax_failure(state_body(source)).expected,
                [expected],
                "{source:?}"
            );
        }
    }
}
