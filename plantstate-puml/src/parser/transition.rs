//! Transition endpoints, arrows and optional transition labels.

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::{Parser, branch, combinator, error, sequence};

use super::name;
use super::syntax_error::ParseResult;
use super::token;
use super::transition_label::{self, TransitionLabel};
use crate::diagram::{Endpoint, Transition};

/// Both ends of a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Endpoints<'src> {
    pub(super) source: Endpoint<'src>,
    pub(super) target: Endpoint<'src>,
}

/// Parses `A -> B : label`, where the colon and the label are optional.
pub(super) fn transition(input: &str) -> ParseResult<'_, Transition<'_>> {
    let (input, endpoints) = endpoints(input)?;
    let label_parser = sequence::preceded(
        token::spaced(character::char(':')),
        combinator::cut(|input| transition_label::parse(input, endpoints)),
    );
    let (input, label) = combinator::opt(label_parser).parse(input)?;
    let (input, _) = combinator::cut(token::end_of_line).parse(input)?;

    let Endpoints { source, target } = endpoints;
    let TransitionLabel {
        kind,
        trigger,
        actions,
        guard,
    } = label.unwrap_or(TransitionLabel::EMPTY);
    Ok((
        input,
        Transition {
            source,
            target,
            kind,
            trigger,
            actions,
            guard,
        },
    ))
}

/// Parses `A -> B`. After the arrow, a line like `title -> B` cannot be a layout directive.
fn endpoints(input: &str) -> ParseResult<'_, Endpoints<'_>> {
    let (input, source) = endpoint(input)?;
    let (input, _) = token::spaced(arrow).parse(input)?;
    let (input, target) = combinator::cut(endpoint).parse(input)?;
    Ok((input, Endpoints { source, target }))
}

fn endpoint(input: &str) -> ParseResult<'_, Endpoint<'_>> {
    branch::alt((
        combinator::value(Endpoint::InitialOrFinal, token::symbol("`[*]`", "[*]")),
        combinator::map(name::state_name, Endpoint::State),
    ))
    .parse(input)
}

/// Parses an arrow of any length, with an optional direction and style, e.g. `-left[#blue]->`.
fn arrow(input: &str) -> ParseResult<'_, ()> {
    let arrow = (
        bytes::take_while1(|c| c == '-'),
        combinator::opt(arrow_style),
        combinator::opt(arrow_direction),
        combinator::opt(arrow_style),
        bytes::take_while(|c| c == '-'),
        character::char('>'),
    );
    error::context("`->`", combinator::value((), arrow)).parse(input)
}

fn arrow_style(input: &str) -> ParseResult<'_, &str> {
    sequence::delimited(
        character::char('['),
        bytes::is_not("[]\r\n"),
        character::char(']'),
    )
    .parse(input)
}

fn arrow_direction(input: &str) -> ParseResult<'_, &str> {
    const DIRECTIONS: [&str; 11] = [
        "left", "right", "up", "down", "le", "ri", "do", "l", "r", "u", "d",
    ];

    combinator::verify(character::alpha1, |direction: &str| {
        DIRECTIONS.contains(&direction)
    })
    .parse(input)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;
    use crate::diagram::{Guard, TransitionKind, Trigger};

    fn parse_transition(source: &str) -> Transition<'_> {
        let (remaining, transition) = transition(source).expect("the transition should be valid");
        assert_eq!(remaining, "");
        transition
    }

    #[test]
    fn parses_initial_and_final_pseudostates() {
        assert_eq!(
            parse_transition("[*] -> A"),
            Transition {
                source: Endpoint::InitialOrFinal,
                ..test_support::transition_between("", "A")
            }
        );
        assert_eq!(
            parse_transition("A --> [*]"),
            Transition {
                target: Endpoint::InitialOrFinal,
                ..test_support::transition_between("A", "")
            }
        );
    }

    #[test]
    fn ignores_layout_of_arrows() {
        let arrows = [
            "->",
            "-->",
            "----->",
            "-up->",
            "-l->",
            "-[#red]->",
            "-[#red,dashed]->",
            "-left[#blue]->",
            "-[bold]down->",
        ];
        for arrow in arrows {
            for source in [format!("A {arrow} B"), format!("A{arrow}B")] {
                assert_eq!(
                    parse_transition(&source),
                    test_support::transition_between("A", "B"),
                    "{source}"
                );
            }
        }
    }

    #[test]
    fn rejects_malformed_arrows() {
        for source in [">", "--", "- >", "-sideways->", "-[]->", "-[a->", "=>"] {
            let error = test_support::syntax_error(arrow(source));

            assert_eq!(error.expected, ["`->`"], "{source}");
            assert_eq!(error.remaining, source);
        }
    }

    #[test]
    fn only_a_line_with_an_arrow_has_to_be_a_transition() {
        for source in ["A", "A B", "A : b", "1 -> A", "A\n-> B"] {
            test_support::syntax_error(transition(source));
        }
        for source in ["A ->", "A -> 1", "A ->\nB", "A -> B C", "A -> B : 1"] {
            test_support::syntax_failure(transition(source));
        }
    }

    #[test]
    fn a_transition_ends_with_its_line() {
        for source in [
            "A -> B\nC -> D",
            "A -> B :\nC -> D",
            "A -> B : e  \r\nC -> D",
        ] {
            assert_eq!(transition(source).unwrap().0, "C -> D", "{source:?}");
        }
    }

    #[test]
    fn parses_every_combination_of_label_parts() {
        for trigger in ["", "play", "*"] {
            for actions in ["", "/ a", "/a,b", "/ a , b"] {
                for guard in ["", "[g]", "[ g ]"] {
                    let source = format!("A -> B : {trigger} {actions} {guard}");
                    let expected = Transition {
                        trigger: match trigger {
                            "" => Trigger::Anonymous,
                            "*" => Trigger::Any,
                            name => Trigger::Named(name),
                        },
                        actions: match actions {
                            "" => vec![],
                            "/ a" => vec!["a"],
                            _ => vec!["a", "b"],
                        },
                        guard: (!guard.is_empty()).then_some(Guard::Named("g")),
                        ..test_support::transition_between("A", "B")
                    };
                    assert_eq!(parse_transition(&source), expected, "{source}");
                }
            }
        }
    }

    #[test]
    fn parses_internal_transitions() {
        for (source, trigger) in [
            ("A -> A : -play / defer [g]", Trigger::Named("play")),
            ("A -> A : - play / defer [g]", Trigger::Named("play")),
            ("A -> A : -* / defer [g]", Trigger::Any),
            ("A -> A : - / defer [g]", Trigger::Anonymous),
        ] {
            let expected = Transition {
                kind: TransitionKind::Internal,
                trigger,
                actions: vec!["defer"],
                guard: Some(Guard::Named("g")),
                ..test_support::transition_between("A", "A")
            };
            assert_eq!(parse_transition(source), expected, "{source}");
        }
        assert_eq!(
            parse_transition("A -> A : play").kind,
            TransitionKind::External
        );
    }

    #[test]
    fn paths_can_touch_label_delimiters_but_not_a_stray_colon() {
        assert_eq!(
            parse_transition("A -> B : a::b/run,log[ready]"),
            Transition {
                trigger: Trigger::Named("a::b"),
                actions: vec!["run", "log"],
                guard: Some(Guard::Named("ready")),
                ..test_support::transition_between("A", "B")
            }
        );

        let error = test_support::syntax_failure(transition("A -> B : a::b: c"));
        assert_eq!(error.remaining, ": c");
    }

    #[test]
    fn parses_paths() {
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
            let source = format!("A -> B : {name} / {name}, x [{name} && !{name}]");
            let expected = Transition {
                trigger: Trigger::Named(name),
                actions: vec![name, "x"],
                guard: Some(Guard::And(vec![
                    Guard::Named(name),
                    Guard::Not(Box::new(Guard::Named(name))),
                ])),
                ..test_support::transition_between("A", "B")
            };
            assert_eq!(parse_transition(&source), expected, "{source}");
        }
        assert_eq!(
            parse_transition("A.B -> C.D.E"),
            test_support::transition_between("A.B", "C.D.E")
        );
    }
}
