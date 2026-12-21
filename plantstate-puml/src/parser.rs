//! The grammar, from complete diagrams down to single names.
//!
//! PlantUML is line based: every statement is parsed up to and including the end of its line.

use std::mem;

use nom::bytes::complete as bytes;
use nom::character::complete as character;
use nom::error::{ContextError, ErrorKind, ParseError as NomParseError};
use nom::{Err as NomErr, IResult, Parser};
use nom::{branch, combinator, error, multi, sequence};

use crate::diagram::{
    Behavior, BehaviorKind, Description, Diagram, Endpoint, Flag, Guard, Region, State, Statement,
    Transition, TransitionKind, Trigger,
};
use crate::parse_error::ParseError;

/// The result of running a parser on a part of the source.
type ParseResult<'src, T> = IResult<&'src str, T, SyntaxError<'src>>;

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

/// The error type used while parsing, which keeps track of what would have been accepted.
#[derive(Debug)]
struct SyntaxError<'src> {
    remaining: &'src str,
    expected: Vec<&'static str>,
}

impl<'src> NomParseError<&'src str> for SyntaxError<'src> {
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

/// The content of a line within the body of a state machine or composite state.
#[derive(Clone, Debug)]
enum Line<'src> {
    Statement(Statement<'src>),
    RegionSeparator,
    Directive,
}

fn diagram(input: &str) -> ParseResult<'_, Diagram<'_>> {
    let (input, _) = trivia(input)?;
    let (input, _) = error::context("`@startuml`", keyword("@startuml")).parse(input)?;
    let (input, _) = character::space0(input)?;
    let (input, name) = error::context("the name of the diagram", identifier).parse(input)?;
    let (input, _) = end_of_line(input)?;
    let (input, regions) = body(input)?;
    let (input, _) = error::context("`@enduml`", keyword("@enduml")).parse(input)?;
    let (input, _) = end_of_line(input)?;
    let (input, _) = trivia(input)?;
    let (input, _) = error::context("end of input", combinator::eof).parse(input)?;
    Ok((input, Diagram { name, regions }))
}

/// Parses lines up to, but not including, a closing `}` or `@enduml`.
fn body(input: &str) -> ParseResult<'_, Vec<Region<'_>>> {
    let mut regions = Vec::new();
    let mut region = Region::default();
    let (mut input, _) = trivia(input)?;
    while !input.is_empty() && !input.starts_with('}') && !input.starts_with("@enduml") {
        let (remaining, line) = combinator::cut(line).parse(input)?;
        match line {
            Line::Statement(statement) => region.statements.push(statement),
            Line::RegionSeparator => regions.push(mem::take(&mut region)),
            Line::Directive => {}
        }
        (input, _) = trivia(remaining)?;
    }
    regions.push(region);
    Ok((input, regions))
}

fn line(input: &str) -> ParseResult<'_, Line<'_>> {
    // Directives come last, which allows states to be named like one, e.g. `title -> hide`.
    branch::alt((
        combinator::value(Line::RegionSeparator, region_separator),
        combinator::map(transition, |transition| {
            Line::Statement(Statement::Transition(transition))
        }),
        combinator::map(property, Line::Statement),
        combinator::map(state, |state| Line::Statement(Statement::State(state))),
        combinator::value(Line::Directive, directive),
    ))
    .parse(input)
}

/// Parses `--` or `||`. Like PlantUML, this accepts longer separators as well.
fn region_separator(input: &str) -> ParseResult<'_, ()> {
    let dashes = (bytes::tag("--"), bytes::take_while(|c| c == '-'));
    let bars = (bytes::tag("||"), bytes::take_while(|c| c == '|'));
    let (input, _) = branch::alt((dashes, bars)).parse(input)?;
    end_of_line(input)
}

/// Parses directives which have no influence on the state machine itself.
fn directive(input: &str) -> ParseResult<'_, ()> {
    let skinparam = (
        keyword("skinparam"),
        combinator::opt(bytes::is_not("{\r\n")),
        combinator::opt(braces),
        end_of_line,
    );
    let with_argument = (
        branch::alt((
            keyword("hide"),
            keyword("scale"),
            keyword("title"),
            keyword("!pragma"),
            keyword("!theme"),
        )),
        character::space1,
        bytes::is_not("\r\n"),
        end_of_line,
    );
    let direction = (
        branch::alt((
            bytes::tag("left to right direction"),
            bytes::tag("top to bottom direction"),
        )),
        end_of_line,
    );
    branch::alt((
        combinator::value((), skinparam),
        combinator::value((), with_argument),
        combinator::value((), direction),
    ))
    .parse(input)
}

/// Skips balanced braces and everything within them.
fn braces(input: &str) -> ParseResult<'_, ()> {
    let content = branch::alt((combinator::value((), bytes::is_not("{}")), braces));
    sequence::delimited(
        character::char('{'),
        combinator::value((), multi::many0_count(content)),
        combinator::cut(symbol("`}`", "}")),
    )
    .parse(input)
}

fn transition(input: &str) -> ParseResult<'_, Transition<'_>> {
    let (input, source) = endpoint(input)?;
    let (input, _) = spaced(arrow).parse(input)?;
    // After the arrow, a line like `title -> B` cannot be a layout directive.
    combinator::cut(|input| transition_after_arrow(input, source)).parse(input)
}

fn transition_after_arrow<'src>(
    input: &'src str,
    source: Endpoint<'src>,
) -> ParseResult<'src, Transition<'src>> {
    let (input, target) = endpoint(input)?;
    let (input, colon) = combinator::opt(spaced(character::char(':'))).parse(input)?;
    if colon.is_none() {
        let (input, _) = end_of_line(input)?;
        let transition = Transition {
            source,
            target,
            kind: TransitionKind::External,
            trigger: Trigger::Anonymous,
            actions: Vec::new(),
            guard: None,
        };
        return Ok((input, transition));
    }

    let label = input;
    let (input, dash) = combinator::opt(spaced(character::char('-'))).parse(input)?;
    let kind = match dash {
        Some(_) => TransitionKind::Internal,
        None => TransitionKind::External,
    };
    if kind == TransitionKind::Internal && (source != target || source == Endpoint::InitialOrFinal)
    {
        return Err(NomErr::Failure(SyntaxError {
            remaining: label,
            expected: vec!["the source and target of an internal transition to be the same state"],
        }));
    }
    let (input, trigger) = trigger(input)?;
    let (input, slash) = combinator::opt(spaced(character::char('/'))).parse(input)?;
    let (input, actions) = match slash {
        Some(_) => actions(input)?,
        None => (input, Vec::new()),
    };
    let (input, guard) = optional_guard(input)?;
    let (input, _) = end_of_line(input)?;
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

fn endpoint(input: &str) -> ParseResult<'_, Endpoint<'_>> {
    branch::alt((
        combinator::value(Endpoint::InitialOrFinal, symbol("`[*]`", "[*]")),
        combinator::map(state_name, Endpoint::State),
    ))
    .parse(input)
}

/// Parses an arrow of any length, with an optional direction and style, e.g. `-left[#blue]->`.
fn arrow(input: &str) -> ParseResult<'_, ()> {
    const DIRECTIONS: [&str; 11] = [
        "left", "right", "up", "down", "le", "ri", "do", "l", "r", "u", "d",
    ];

    fn style(input: &str) -> ParseResult<'_, &str> {
        sequence::delimited(
            character::char('['),
            bytes::is_not("[]\r\n"),
            character::char(']'),
        )
        .parse(input)
    }

    let direction = combinator::verify(character::alpha1, |direction: &str| {
        DIRECTIONS.contains(&direction)
    });
    let arrow = (
        bytes::take_while1(|c| c == '-'),
        combinator::opt(style),
        combinator::opt(direction),
        combinator::opt(style),
        bytes::take_while(|c| c == '-'),
        character::char('>'),
    );
    error::context("`->`", combinator::value((), arrow)).parse(input)
}

fn trigger(input: &str) -> ParseResult<'_, Trigger<'_>> {
    // Reports names like `1st` as such instead of treating them as the end of the event.
    let nothing = combinator::cut(error::context(
        "the name of an event",
        combinator::not(character::satisfy(is_identifier_character)),
    ));
    branch::alt((
        combinator::value(Trigger::Any, character::char('*')),
        combinator::map(path, Trigger::Named),
        combinator::value(Trigger::Anonymous, nothing),
    ))
    .parse(input)
}

/// Parses one or more comma-separated actions.
///
/// This must only be used where actions are mandatory, as it does not allow for backtracking.
fn actions(input: &str) -> ParseResult<'_, Vec<&str>> {
    let action = combinator::cut(error::context("the name of an action", path));
    multi::separated_list1(spaced(character::char(',')), action).parse(input)
}

/// Parses a guard enclosed in brackets, if there is one.
fn optional_guard(input: &str) -> ParseResult<'_, Option<Guard<'_>>> {
    let guard = sequence::delimited(
        spaced(character::char('[')),
        guard_or,
        combinator::cut(spaced(symbol("`]`", "]"))),
    );
    combinator::opt(guard).parse(input)
}

fn guard_or(input: &str) -> ParseResult<'_, Guard<'_>> {
    let (input, operands) =
        multi::separated_list1(spaced(bytes::tag("||")), guard_and).parse(input)?;
    Ok((input, combine_operands(operands, Guard::Or)))
}

fn guard_and(input: &str) -> ParseResult<'_, Guard<'_>> {
    let (input, operands) =
        multi::separated_list1(spaced(bytes::tag("&&")), guard_operand).parse(input)?;
    Ok((input, combine_operands(operands, Guard::And)))
}

/// Parses a name, a negation or a parenthesized guard, one of which has to be present.
fn guard_operand(input: &str) -> ParseResult<'_, Guard<'_>> {
    let negation = sequence::preceded((character::char('!'), character::space0), guard_operand);
    let parenthesized = sequence::delimited(
        (character::char('('), character::space0),
        guard_or,
        combinator::cut(sequence::preceded(character::space0, symbol("`)`", ")"))),
    );
    let operand = branch::alt((
        combinator::map(negation, |guard| Guard::Not(Box::new(guard))),
        parenthesized,
        combinator::map(path, Guard::Named),
    ));
    combinator::cut(error::context("a guard", operand)).parse(input)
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

/// Parses `name : ...`, optionally preceded by `state`.
fn property(input: &str) -> ParseResult<'_, Statement<'_>> {
    let declared_name = sequence::preceded((keyword("state"), character::space1), state_name);
    let colon = sequence::terminated(character::char(':'), combinator::not(character::char(':')));
    let (input, state) = sequence::terminated(
        branch::alt((declared_name, state_name)),
        // `A::B` is a path, not the description `:B` of `A`.
        spaced(error::context("`:`", colon)),
    )
    .parse(input)?;

    let flag = sequence::preceded(
        (keyword("flag"), character::space0),
        combinator::cut(sequence::terminated(
            error::context("the name of a flag", identifier),
            end_of_line,
        )),
    );
    let behavior_kind = branch::alt((
        combinator::value(BehaviorKind::Entry, keyword("entry")),
        combinator::value(BehaviorKind::Exit, keyword("exit")),
    ));
    let behavior = (
        sequence::terminated(behavior_kind, character::space0),
        actions,
        optional_guard,
        combinator::cut(end_of_line),
    );
    let description = combinator::verify(rest_of_line, |text: &str| !text.is_empty());
    branch::alt((
        combinator::map(flag, |name| Statement::Flag(Flag { state, name })),
        combinator::map(behavior, |(kind, actions, guard, ())| {
            Statement::Behavior(Behavior {
                state,
                kind,
                actions,
                guard,
            })
        }),
        combinator::map(error::context("a description", description), |text| {
            Statement::Description(Description { state, text })
        }),
    ))
    .parse(input)
}

/// Parses the declaration of a state, including the body of a composite state.
fn state(input: &str) -> ParseResult<'_, State<'_>> {
    let (input, _) = (keyword("state"), character::space1).parse(input)?;
    let label = sequence::terminated(
        sequence::delimited(
            character::char('"'),
            bytes::is_not("\"\r\n"),
            character::char('"'),
        ),
        (character::space1, keyword("as"), character::space1),
    );
    let (input, label) = combinator::opt(label).parse(input)?;
    let (input, name) = state_name(input)?;
    let stereotype =
        sequence::delimited(bytes::tag("<<"), bytes::is_not("<>\r\n"), bytes::tag(">>"));
    let (input, stereotype) = combinator::opt(spaced(stereotype)).parse(input)?;
    let color = (character::char('#'), bytes::is_not(" \t\r\n{"));
    let (input, _) = combinator::opt(spaced(color)).parse(input)?;
    let (input, brace) = combinator::opt(spaced(character::char('{'))).parse(input)?;
    let (input, regions) = match brace {
        Some(_) => combinator::cut(sequence::delimited(end_of_line, body, symbol("`}`", "}")))
            .parse(input)?,
        None => (input, Vec::new()),
    };
    let (input, _) = end_of_line(input)?;
    Ok((
        input,
        State {
            name,
            label,
            stereotype,
            regions,
        },
    ))
}

/// Skips whitespace, line breaks and comments between statements.
fn trivia(input: &str) -> ParseResult<'_, ()> {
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
fn rest_of_line(input: &str) -> ParseResult<'_, &str> {
    let text = bytes::take_while(|c| c != '\r' && c != '\n');
    sequence::terminated(combinator::map(text, str::trim), end_of_line).parse(input)
}

fn end_of_line(input: &str) -> ParseResult<'_, ()> {
    let end = branch::alt((character::line_ending, combinator::eof));
    let end = error::context("end of line", end);
    combinator::value((), sequence::preceded(character::space0, end)).parse(input)
}

/// Parses `word` as long as it is not just the beginning of a longer word.
fn keyword<'src>(
    word: &'static str,
) -> impl Parser<&'src str, Output = &'src str, Error = SyntaxError<'src>> {
    sequence::terminated(
        bytes::tag(word),
        combinator::not(character::satisfy(is_identifier_character)),
    )
}

/// Parses `text` and reports a mismatch using `description`.
fn symbol<'src>(
    description: &'static str,
    text: &'static str,
) -> impl Parser<&'src str, Output = &'src str, Error = SyntaxError<'src>> {
    error::context(description, bytes::tag(text))
}

/// Allows for spaces around `parser`, but not for line breaks.
fn spaced<'src, P>(
    parser: P,
) -> impl Parser<&'src str, Output = P::Output, Error = SyntaxError<'src>>
where
    P: Parser<&'src str, Error = SyntaxError<'src>>,
{
    sequence::delimited(character::space0, parser, character::space0)
}

/// Parses the name of a state, which may be qualified like in `Outer.Inner`.
fn state_name(input: &str) -> ParseResult<'_, &str> {
    let inner = sequence::preceded(
        character::char('.'),
        combinator::cut(error::context("the name of a state", identifier)),
    );
    let name = combinator::recognize((identifier, multi::many0_count(inner)));
    error::context("the name of a state", name).parse(input)
}

/// Parses the path to a Rust item, e.g. `name`, `module::name` or `super::name`.
fn path(input: &str) -> ParseResult<'_, &str> {
    let separator = || bytes::tag("::");
    let parents = (
        combinator::opt((keyword("self"), separator())),
        multi::many0_count((keyword("super"), separator())),
    );
    let mut root = branch::alt((
        combinator::value(true, separator()),
        combinator::value(true, (keyword("crate"), separator())),
        combinator::map(combinator::recognize(parents), |parents: &str| {
            !parents.is_empty()
        }),
    ));

    let (remaining, has_root) = root.parse(input)?;
    let segment = || combinator::cut(error::context("an identifier", identifier));
    // Without a root nothing has been parsed yet, so there may just not be a path.
    let (remaining, _) = if has_root {
        segment().parse(remaining)?
    } else {
        identifier(remaining)?
    };
    let (remaining, _) =
        multi::many0_count(sequence::preceded(separator(), segment())).parse(remaining)?;
    Ok((remaining, &input[..input.len() - remaining.len()]))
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
fn identifier(input: &str) -> ParseResult<'_, &str> {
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

fn is_identifier_character(c: char) -> bool {
    unicode_ident::is_xid_continue(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parses `body` as the content of a diagram with a single region.
    fn parse_statements(body: &str) -> Vec<Statement<'_>> {
        let (remaining, mut regions) = super::body(body).expect("the body should be valid");
        assert_eq!(remaining, "");
        assert_eq!(
            regions.len(),
            1,
            "expected a single region, got {regions:?}"
        );
        regions.remove(0).statements
    }

    fn parse_transition(source: &str) -> Transition<'_> {
        match parse_statements(source).remove(0) {
            Statement::Transition(transition) => transition,
            other => panic!("expected a transition, got {other:?}"),
        }
    }

    fn parse_guard(source: &str) -> Guard<'_> {
        let (remaining, guard) = optional_guard(source).expect("the guard should be valid");
        assert_eq!(remaining, "");
        guard.expect("there should be a guard")
    }

    /// Returns the error for a diagram whose second line is `line`.
    fn parse_invalid_line(line: &str) -> String {
        let source = format!("@startuml Test\n{line}\n@enduml\n");
        match parse(&source) {
            Ok(diagram) => panic!("{line:?} should be invalid, got {diagram:?}"),
            Err(error) => error.to_string(),
        }
    }

    fn transition_between<'src>(source: &'src str, target: &'src str) -> Transition<'src> {
        Transition {
            source: Endpoint::State(source),
            target: Endpoint::State(target),
            kind: TransitionKind::External,
            trigger: Trigger::Anonymous,
            actions: Vec::new(),
            guard: None,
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
                ..transition_between("", "Empty")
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
                ..transition_between("Empty", "Stopped")
            })
        );
        assert_eq!(
            statements[9],
            Statement::Transition(Transition {
                trigger: Trigger::Named("open_close"),
                actions: vec!["stop_playback", "open_drawer"],
                ..transition_between("Playing", "Open")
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
    fn parses_initial_and_terminal_states() {
        assert_eq!(
            parse_transition("[*] -> A"),
            Transition {
                source: Endpoint::InitialOrFinal,
                ..transition_between("", "A")
            }
        );
        assert_eq!(
            parse_transition("A --> [*]"),
            Transition {
                target: Endpoint::InitialOrFinal,
                ..transition_between("A", "")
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
                    transition_between("A", "B"),
                    "{source}"
                );
            }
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
                        ..transition_between("A", "B")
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
                ..transition_between("A", "A")
            };
            assert_eq!(parse_transition(source), expected, "{source}");
        }
        assert_eq!(
            parse_transition("A -> A : play").kind,
            TransitionKind::External
        );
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
            assert_eq!(
                parse_statements(source),
                [Statement::State(expected)],
                "{source}"
            );
        }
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
                    statements: vec![Statement::Transition(transition_between(source, target))],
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
    fn allows_keywords_as_state_names() {
        assert_eq!(
            parse_transition("state -> title"),
            transition_between("state", "title")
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
                ..transition_between("A", "B")
            };
            assert_eq!(parse_transition(&source), expected, "{source}");
        }
        assert_eq!(
            parse_transition("A.B -> C.D.E"),
            transition_between("A.B", "C.D.E")
        );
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
}
