//! The grammar, from complete diagrams down to single names.
//!
//! PlantUML is line based: every statement is parsed up to and including the end of its line.

mod body;
mod directive;
mod guard;
mod name;
mod property;
mod state;
mod syntax_error;
mod token;
mod transition;
mod transition_label;

#[cfg(test)]
mod test_support;

use nom::character::complete as character;
use nom::{Err as NomErr, Parser, combinator, error};

use self::syntax_error::ParseResult;
use crate::diagram::Diagram;
use crate::parse_error::ParseError;

pub use self::name::is_valid_rust_identifier;

/// Parses the source of a single PlantUML state diagram.
///
/// # Errors
///
/// Returns an error if `source` is not a single diagram enclosed in `@startuml` and `@enduml`, if
/// the diagram has no name, or if it uses syntax outside of the supported subset.
pub fn parse(source: &str) -> Result<Diagram<'_>, ParseError> {
    match diagram(source) {
        Ok((_, diagram)) => Ok(diagram),
        Err(NomErr::Error(error) | NomErr::Failure(error)) => {
            Err(ParseError::new(source, error.remaining, error.expected))
        }
        Err(NomErr::Incomplete(_)) => unreachable!("only `complete` parsers are used"),
    }
}

fn diagram(input: &str) -> ParseResult<'_, Diagram<'_>> {
    let (input, _) = token::trivia(input)?;
    let (input, name) = diagram_start(input)?;
    let (input, regions) = body::body(input)?;
    let (input, _) = diagram_end(input)?;
    Ok((input, Diagram { name, regions }))
}

/// Parses `@startuml Name`.
fn diagram_start(input: &str) -> ParseResult<'_, &str> {
    let (input, _) = error::context("`@startuml`", token::keyword("@startuml")).parse(input)?;
    let (input, _) = character::space0(input)?;
    let (input, name) = error::context("the name of the diagram", name::identifier).parse(input)?;
    let (input, _) = token::end_of_line(input)?;
    Ok((input, name))
}

/// Parses `@enduml`, after which only whitespace and comments may follow.
fn diagram_end(input: &str) -> ParseResult<'_, ()> {
    let (input, _) = error::context("`@enduml`", token::keyword("@enduml")).parse(input)?;
    let (input, _) = token::end_of_line(input)?;
    let (input, _) = token::trivia(input)?;
    let (input, _) = error::context("end of input", combinator::eof).parse(input)?;
    Ok((input, ()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagram::{
        Behavior, BehaviorKind, Endpoint, Flag, Guard, Region, Statement, Transition, Trigger,
    };

    /// Returns the error for a diagram whose second line is `line`.
    fn parse_invalid_line(line: &str) -> String {
        let source = format!("@startuml Test\n{line}\n@enduml\n");
        match parse(&source) {
            Ok(diagram) => panic!("{line:?} should be invalid, got {diagram:?}"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn parses_player_example() {
        let diagram = parse(include_str!("../examples/player.puml")).unwrap();

        assert_eq!(diagram.name, "Player");
        let [Region { statements }] = diagram.regions.as_slice() else {
            panic!("expected a single region, got {:?}", diagram.regions);
        };
        let [Statement::State(player)] = statements.as_slice() else {
            panic!("expected a single state, got {statements:?}");
        };
        assert_eq!(player.name, "Player");
        let [Region { statements }] = player.regions.as_slice() else {
            panic!("expected a single region, got {:?}", player.regions);
        };
        assert_eq!(statements.len(), 18);
        assert_eq!(
            statements[0],
            Statement::Transition(Transition {
                source: Endpoint::InitialOrFinal,
                ..test_support::transition_between("", "Empty")
            })
        );
        assert_eq!(
            statements[6],
            Statement::Transition(Transition {
                trigger: Trigger::Named("cd_detected"),
                actions: vec!["store_cd_info"],
                guard: Some(Guard::And(vec![
                    Guard::Named("good_disk_format"),
                    Guard::Named("always_true"),
                ])),
                ..test_support::transition_between("Empty", "Stopped")
            })
        );
        assert_eq!(
            statements[9],
            Statement::Transition(Transition {
                trigger: Trigger::Named("open_close"),
                actions: vec!["stop_playback", "open_drawer"],
                ..test_support::transition_between("Playing", "Open")
            })
        );
        assert_eq!(
            statements[13..],
            [
                Statement::Flag(Flag {
                    state: "Playing",
                    name: "CDLoaded"
                }),
                Statement::Behavior(Behavior {
                    state: "Playing",
                    kind: BehaviorKind::Entry,
                    actions: vec!["start_playback"],
                    guard: Some(Guard::Named("always_true")),
                }),
                Statement::Behavior(Behavior {
                    state: "Paused",
                    kind: BehaviorKind::Entry,
                    actions: vec!["pause_playback"],
                    guard: None,
                }),
                Statement::Flag(Flag {
                    state: "Paused",
                    name: "CDLoaded"
                }),
                Statement::Flag(Flag {
                    state: "Stopped",
                    name: "CDLoaded"
                }),
            ]
        );
    }

    #[test]
    fn separates_orthogonal_regions() {
        for separator in ["--", "||", "-----", "  ||  "] {
            let source = format!(
                "@startuml Test\nstate A {{\n[*] --> B\n{separator}\n[*] -> C\nC -> D\n{separator}\n\
                 state E {{\nF -> G\n{separator}\nH -> I\n}}\n}}\n@enduml"
            );
            let diagram = parse(&source).unwrap();

            assert_eq!(diagram.regions.len(), 1, "{separator}");
            let Statement::State(outer) = &diagram.regions[0].statements[0] else {
                panic!("expected a state, got {diagram:?}");
            };
            let lengths: Vec<usize> = outer
                .regions
                .iter()
                .map(|region| region.statements.len())
                .collect();
            assert_eq!(lengths, [1, 2, 1], "{separator}");
            let Statement::State(inner) = &outer.regions[2].statements[0] else {
                panic!("expected a state, got {outer:?}");
            };
            assert_eq!(
                inner.regions,
                [("F", "G"), ("H", "I")].map(|(source, target)| Region {
                    statements: vec![Statement::Transition(test_support::transition_between(
                        source, target
                    ))],
                }),
                "{separator}"
            );
        }
    }

    #[test]
    fn separates_top_level_regions() {
        let diagram = parse("@startuml Test\n[*] -> A\n--\n[*] -> B\n||\n@enduml").unwrap();

        let lengths: Vec<usize> = diagram
            .regions
            .iter()
            .map(|region| region.statements.len())
            .collect();
        assert_eq!(lengths, [1, 1, 0]);
    }

    #[test]
    fn malformed_transitions_are_not_directives() {
        for (line, column) in [
            ("title -> B : Go [ready] / act", 25),
            ("hide -> B extra", 11),
        ] {
            assert_eq!(
                parse_invalid_line(line),
                format!("2:{column}: expected end of line")
            );
        }
    }

    #[test]
    fn accepts_windows_line_endings() {
        let source = include_str!("../examples/player.puml");
        let windows_source = source.replace('\n', "\r\n");
        assert_eq!(parse(&windows_source), parse(source));
    }

    #[test]
    fn reports_position_and_expectation() {
        for (line, expected) in [
            ("A B", "2:3: expected `->` or `:`"),
            ("[H] -> B", "2:1: expected `[*]` or the name of a state"),
            ("A ->", "2:5: expected `[*]` or the name of a state"),
            ("Ä -> B C", "2:8: expected end of line"),
            ("A -> B : e /", "2:13: expected the name of an action"),
            ("A -> B : e / a,", "2:16: expected the name of an action"),
            ("A -> B : e [", "2:13: expected a guard"),
            ("A -> B : e [a &&]", "2:17: expected a guard"),
            ("A -> B : e [(a]", "2:15: expected `)`"),
            ("A -> B : e [a b]", "2:15: expected `]`"),
            ("A -> B : e [g] / a", "2:16: expected end of line"),
            (
                "A -> B : -e",
                "2:10: expected the source and target of an internal transition to be the same \
                 state",
            ),
            ("1A -> B", "2:1: expected `[*]` or the name of a state"),
            ("A -> 1B", "2:6: expected `[*]` or the name of a state"),
            ("A. -> B", "2:3: expected the name of a state"),
            ("A..B -> C", "2:3: expected the name of a state"),
            ("A::B -> C", "2:2: expected `->` or `:`"),
            ("A -> B : 1e", "2:10: expected the name of an event"),
            ("A -> B : a::", "2:13: expected an identifier"),
            ("A -> B : ::", "2:12: expected an identifier"),
            ("A -> B : a:b", "2:11: expected end of line"),
            ("A -> B : e / 1a", "2:14: expected the name of an action"),
            ("A -> B : e [1g]", "2:13: expected a guard"),
            (
                "A -> loop",
                "2:6: expected a name which is not reserved by Rust",
            ),
            (
                "A -> B : move",
                "2:10: expected a name which is not reserved by Rust",
            ),
            (
                "A -> B : a::crate::b",
                "2:13: expected a name which is not reserved by Rust",
            ),
            (
                "A -> B : e [true]",
                "2:13: expected a name which is not reserved by Rust",
            ),
            ("A : flag a::b", "2:11: expected end of line"),
            ("A : flag", "2:9: expected the name of a flag"),
            ("A : flag a b", "2:12: expected end of line"),
            ("A : entry", "2:10: expected the name of an action"),
            ("A :", "2:4: expected a description"),
            ("state A {\nB -> C", "4:1: expected `}`"),
            (
                "state r#match",
                "2:7: expected a name without the raw identifier prefix `r#`",
            ),
            ("}", "2:1: expected `@enduml`"),
            (
                "/' comment",
                "2:3: expected the comment to be closed by `'/`",
            ),
        ] {
            assert_eq!(parse_invalid_line(line), expected, "{line}");
        }
    }

    #[test]
    fn requires_a_name() {
        for (source, expected) in [
            (
                "@startuml\n@enduml",
                "1:10: expected the name of the diagram",
            ),
            (
                "@startuml  \r\n@enduml",
                "1:12: expected the name of the diagram",
            ),
            ("@startuml", "1:10: expected the name of the diagram"),
            (
                "@startuml 1A\n@enduml",
                "1:11: expected the name of the diagram",
            ),
            ("@startuml A B\n@enduml", "1:13: expected end of line"),
            (
                "@startuml Self\n@enduml",
                "1:11: expected a name which is not reserved by Rust",
            ),
        ] {
            assert_eq!(
                parse(source).unwrap_err().to_string(),
                expected,
                "{source:?}"
            );
        }
        assert_eq!(parse("@startuml  A \n@enduml").unwrap().name, "A");
    }

    #[test]
    fn rejects_anything_but_a_single_diagram() {
        for (source, expected) in [
            ("", "1:1: expected `@startuml`"),
            ("A -> B", "1:1: expected `@startuml`"),
            ("@startuml Test\nA -> B\n", "3:1: expected `@enduml`"),
            (
                "@startuml A\n@enduml\n@startuml B\n@enduml",
                "3:1: expected end of input",
            ),
        ] {
            assert_eq!(
                parse(source).unwrap_err().to_string(),
                expected,
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_diagram_starts_with_its_name() {
        assert_eq!(diagram_start("@startuml A \nB").unwrap(), ("B", "A"));
        for (source, expected) in [
            ("@startumlA", "`@startuml`"),
            ("@startuml", "the name of the diagram"),
            ("@startuml A B", "end of line"),
        ] {
            assert_eq!(
                test_support::syntax_error(diagram_start(source)).expected,
                [expected],
                "{source}"
            );
        }
    }

    #[test]
    fn only_comments_follow_the_end_of_a_diagram() {
        assert_eq!(diagram_end("@enduml\n\n' a\n/' b '/").unwrap(), ("", ()));
        for (source, expected) in [
            ("@endumlA", "`@enduml`"),
            ("@enduml A", "end of line"),
            ("@enduml\nA", "end of input"),
        ] {
            assert_eq!(
                test_support::syntax_error(diagram_end(source)).expected,
                [expected],
                "{source}"
            );
        }
    }
}
