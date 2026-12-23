//! The label of a transition, i.e. everything after its colon.

use nom::character::complete as character;
use nom::{Err as NomErr, Parser, branch, combinator, error, multi, sequence};

use super::guard;
use super::name;
use super::syntax_error::{ParseResult, SyntaxError};
use super::token;
use super::transition::Endpoints;
use crate::diagram::{Endpoint, Guard, TransitionKind, Trigger};

/// What is written after the colon of a transition.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct TransitionLabel<'src> {
    pub(super) kind: TransitionKind,
    pub(super) trigger: Trigger<'src>,
    pub(super) actions: Vec<&'src str>,
    pub(super) guard: Option<Guard<'src>>,
}

impl TransitionLabel<'_> {
    /// The label of a transition without a colon.
    pub(super) const EMPTY: Self = Self {
        kind: TransitionKind::External,
        trigger: Trigger::Anonymous,
        actions: Vec::new(),
        guard: None,
    };
}

/// Parses `event / action1, action2 [guard]`, each part of which is optional.
pub(super) fn parse<'src>(
    input: &'src str,
    endpoints: Endpoints<'src>,
) -> ParseResult<'src, TransitionLabel<'src>> {
    let (input, kind) = kind(input, endpoints)?;
    let (input, trigger) = trigger(input)?;
    let (input, actions) = optional_action_list(input)?;
    let (input, guard) = guard::optional_guard(input)?;
    Ok((
        input,
        TransitionLabel {
            kind,
            trigger,
            actions,
            guard,
        },
    ))
}

/// Parses the `-` of an internal transition, which has to stay in the same state.
fn kind<'src>(input: &'src str, endpoints: Endpoints<'src>) -> ParseResult<'src, TransitionKind> {
    let (remaining, dash) = combinator::opt(token::spaced(character::char('-'))).parse(input)?;
    if dash.is_none() {
        return Ok((remaining, TransitionKind::External));
    }
    if endpoints.source != endpoints.target || endpoints.source == Endpoint::InitialOrFinal {
        return Err(NomErr::Failure(SyntaxError {
            remaining: input,
            expected: vec!["the source and target of an internal transition to be the same state"],
        }));
    }
    Ok((remaining, TransitionKind::Internal))
}

fn trigger(input: &str) -> ParseResult<'_, Trigger<'_>> {
    // Reports names like `1st` as such instead of treating them as the end of the event.
    let nothing = combinator::cut(error::context(
        "the name of an event",
        combinator::not(character::satisfy(name::is_identifier_character)),
    ));
    branch::alt((
        combinator::value(Trigger::Any, character::char('*')),
        combinator::map(name::path, Trigger::Named),
        combinator::value(Trigger::Anonymous, nothing),
    ))
    .parse(input)
}

/// Parses an optional slash followed by a required action list if the slash is present.
fn optional_action_list(input: &str) -> ParseResult<'_, Vec<&str>> {
    let actions = sequence::preceded(token::spaced(character::char('/')), action_list);
    combinator::map(combinator::opt(actions), Option::unwrap_or_default).parse(input)
}

/// Parses one or more comma-separated actions.
///
/// This must only be used where actions are mandatory, as it does not allow for backtracking.
pub(super) fn action_list(input: &str) -> ParseResult<'_, Vec<&str>> {
    let action = combinator::cut(error::context("the name of an action", name::path));
    multi::separated_list1(token::spaced(character::char(',')), action).parse(input)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;

    const SAME_STATE: Endpoints<'_> = Endpoints {
        source: Endpoint::State("A"),
        target: Endpoint::State("A"),
    };

    #[test]
    fn a_dash_makes_a_transition_internal() {
        for source in ["-play", "- play", " -  play"] {
            assert_eq!(
                kind(source, SAME_STATE).unwrap(),
                ("play", TransitionKind::Internal),
                "{source}"
            );
        }
        assert_eq!(
            kind("play", SAME_STATE).unwrap(),
            ("play", TransitionKind::External)
        );
    }

    #[test]
    fn an_internal_transition_stays_in_its_state() {
        for (source, target) in [
            (Endpoint::State("A"), Endpoint::State("B")),
            (Endpoint::State("A"), Endpoint::InitialOrFinal),
            (Endpoint::InitialOrFinal, Endpoint::InitialOrFinal),
        ] {
            let endpoints = Endpoints { source, target };

            assert_eq!(
                kind("play", endpoints).unwrap(),
                ("play", TransitionKind::External)
            );
            let error = test_support::syntax_failure(kind("-play", endpoints));
            assert_eq!(
                error.expected,
                ["the source and target of an internal transition to be the same state"]
            );
            assert_eq!(error.remaining, "-play");
        }
    }

    #[test]
    fn a_trigger_is_an_event_or_any_event_or_nothing() {
        assert_eq!(
            trigger("a::Play / b").unwrap(),
            (" / b", Trigger::Named("a::Play"))
        );
        assert_eq!(trigger("* [g]").unwrap(), (" [g]", Trigger::Any));
        for source in ["", "/ a", "[g]", "\n"] {
            assert_eq!(trigger(source).unwrap(), (source, Trigger::Anonymous));
        }

        let error = test_support::syntax_failure(trigger("1st"));
        assert_eq!(error.expected, ["the name of an event"]);
        assert_eq!(error.remaining, "1st");
    }

    #[test]
    fn actions_are_separated_by_commas() {
        assert_eq!(action_list("a").unwrap(), ("", vec!["a"]));
        assert_eq!(
            action_list("a , b::c,d [g]").unwrap(),
            (" [g]", vec!["a", "b::c", "d"])
        );
        for (source, remaining) in [("", ""), (", a", ", a"), ("a,", ""), ("a,, b", ", b")] {
            let error = test_support::syntax_failure(action_list(source));

            assert_eq!(error.expected, ["the name of an action"], "{source}");
            assert_eq!(error.remaining, remaining, "{source}");
        }
    }

    #[test]
    fn actions_are_only_required_after_a_slash() {
        assert_eq!(optional_action_list(" [g]").unwrap(), (" [g]", vec![]));
        assert_eq!(optional_action_list(" / a").unwrap(), ("", vec!["a"]));
        assert_eq!(
            test_support::syntax_failure(optional_action_list(" / [g]")).expected,
            ["the name of an action"]
        );
    }

    #[test]
    fn an_empty_label_is_the_same_as_none() {
        assert_eq!(parse("", SAME_STATE).unwrap(), ("", TransitionLabel::EMPTY));
    }
}
