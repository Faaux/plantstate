//! The lines within a state machine or composite state.

use std::mem;

use nom::bytes::complete as bytes;
use nom::{Parser, branch, combinator, multi, sequence};

use super::directive;
use super::property;
use super::state;
use super::syntax_error::ParseResult;
use super::token;
use super::transition;
use crate::diagram::{Region, Statement};

/// The content of a line within the body of a state machine or composite state.
#[derive(Clone, Debug)]
enum Line<'src> {
    Statement(Statement<'src>),
    RegionSeparator,
    Directive,
}

/// Parses lines up to, but not including, a closing `}` or `@enduml`.
pub(super) fn body(input: &str) -> ParseResult<'_, Vec<Region<'_>>> {
    let line_with_trivia = sequence::terminated(combinator::cut(line), token::trivia);
    let body_lines = multi::many_till(line_with_trivia, combinator::peek(body_end));
    let (input, (lines, _)) = sequence::preceded(token::trivia, body_lines).parse(input)?;

    let mut regions = Vec::new();
    let mut region = Region::default();
    for parsed_line in lines {
        match parsed_line {
            Line::Statement(statement) => region.statements.push(statement),
            Line::RegionSeparator => regions.push(mem::take(&mut region)),
            Line::Directive => {}
        }
    }
    regions.push(region);
    Ok((input, regions))
}

fn body_end(input: &str) -> ParseResult<'_, &str> {
    branch::alt((bytes::tag("}"), bytes::tag("@enduml"), combinator::eof)).parse(input)
}

fn line(input: &str) -> ParseResult<'_, Line<'_>> {
    // Directives come last, which allows states to be named like one, e.g. `title -> hide`.
    branch::alt((
        combinator::value(Line::RegionSeparator, region_separator),
        combinator::map(transition::transition, |transition| {
            Line::Statement(Statement::Transition(transition))
        }),
        combinator::map(property::property, Line::Statement),
        combinator::map(state::state, |state| {
            Line::Statement(Statement::State(state))
        }),
        combinator::value(Line::Directive, directive::directive),
    ))
    .parse(input)
}

/// Parses `--` or `||`. Like PlantUML, this accepts longer separators as well.
fn region_separator(input: &str) -> ParseResult<'_, ()> {
    let dashes = (bytes::tag("--"), bytes::take_while(|c| c == '-'));
    let bars = (bytes::tag("||"), bytes::take_while(|c| c == '|'));
    let (input, _) = branch::alt((dashes, bars)).parse(input)?;
    token::end_of_line(input)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;
    use crate::diagram::{Behavior, BehaviorKind, Description, Flag, Guard};

    /// Parses `source` as the content of a diagram with a single region.
    fn parse_statements(source: &str) -> Vec<Statement<'_>> {
        let (remaining, mut regions) = body(source).expect("the body should be valid");
        assert_eq!(remaining, "");
        assert_eq!(
            regions.len(),
            1,
            "expected a single region, got {regions:?}"
        );
        regions.remove(0).statements
    }

    #[test]
    fn parses_properties() {
        assert_eq!(
            parse_statements(
                "A : flag F\nA: exit a, b [!g]\nstate A : entry c\nA : entryway to B -> C"
            ),
            [
                Statement::Flag(Flag {
                    state: "A",
                    name: "F"
                }),
                Statement::Behavior(Behavior {
                    state: "A",
                    kind: BehaviorKind::Exit,
                    actions: vec!["a", "b"],
                    guard: Some(Guard::Not(Box::new(Guard::Named("g")))),
                }),
                Statement::Behavior(Behavior {
                    state: "A",
                    kind: BehaviorKind::Entry,
                    actions: vec!["c"],
                    guard: None,
                }),
                Statement::Description(Description {
                    state: "A",
                    text: "entryway to B -> C"
                }),
            ]
        );
    }

    #[test]
    fn skips_comments_and_directives() {
        let source = "
            ' A -> B
            /' A -> B
               B -> C '/
            skinparam linetype polyline
            skinparam state {
                BackgroundColor<<s>> {
                }
            }
            hide empty description
            left to right direction
            title A -> B : c
        ";
        assert_eq!(parse_statements(source), []);
    }

    #[test]
    fn only_a_complete_arrow_rules_out_a_title_directive() {
        assert_eq!(parse_statements("title - draft"), []);
        assert_eq!(
            parse_statements("title -> B"),
            [Statement::Transition(test_support::transition_between(
                "title", "B"
            ))]
        );
        test_support::syntax_failure(body("title ->"));
    }

    #[test]
    fn allows_keywords_as_state_names() {
        assert_eq!(
            parse_statements("state -> title"),
            [Statement::Transition(test_support::transition_between(
                "state", "title"
            ))]
        );
        assert_eq!(
            parse_statements("state : flag flag"),
            [Statement::Flag(Flag {
                state: "state",
                name: "flag"
            })]
        );
    }

    #[test]
    fn a_region_separator_stands_on_its_own_line() {
        for source in ["--", "||", "-----", "|||", "--  \n"] {
            assert_eq!(region_separator(source).unwrap(), ("", ()), "{source:?}");
        }
        for source in ["-", "|", "-|", "--|", "-- A", "-->"] {
            test_support::syntax_error(region_separator(source));
        }
    }

    #[test]
    fn a_body_ends_before_a_brace_or_the_end_of_the_diagram() {
        for end in ["}", "@enduml", ""] {
            let source = format!("A -> B\n\n{end}");
            let (remaining, regions) = body(&source).unwrap();

            assert_eq!(remaining, end);
            assert_eq!(regions.len(), 1);
            assert_eq!(regions[0].statements.len(), 1);
        }
    }

    #[test]
    fn every_other_line_has_to_be_valid() {
        for source in ["A -> B\nC D\nE -> F", "C D"] {
            let error = test_support::syntax_failure(body(source));

            assert_eq!(error.expected, ["`->`", "`:`"], "{source}");
            assert!(error.remaining.starts_with('D'), "{source}");
        }
    }
}
