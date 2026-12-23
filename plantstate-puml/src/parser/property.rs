//! State properties: flags, entry and exit behaviors, and descriptions.

use nom::character::complete as character;
use nom::{Parser, branch, combinator, error, sequence};

use super::guard;
use super::name;
use super::syntax_error::ParseResult;
use super::token;
use super::transition_label;
use crate::diagram::{Behavior, BehaviorKind, Description, Flag, Statement};

/// Parses `name : ...`, optionally preceded by `state`.
pub(super) fn property(input: &str) -> ParseResult<'_, Statement<'_>> {
    let (input, state) = property_owner(input)?;
    branch::alt((
        combinator::map(|input| flag(input, state), Statement::Flag),
        combinator::map(|input| behavior(input, state), Statement::Behavior),
        combinator::map(|input| description(input, state), Statement::Description),
    ))
    .parse(input)
}

/// Parses the name of the state and the colon after it.
fn property_owner(input: &str) -> ParseResult<'_, &str> {
    let declared_name = sequence::preceded(
        (token::keyword("state"), character::space1),
        name::state_name,
    );
    // `A::B` is a path, not the description `:B` of `A`.
    let colon = sequence::terminated(character::char(':'), combinator::not(character::char(':')));
    sequence::terminated(
        branch::alt((declared_name, name::state_name)),
        token::spaced(error::context("`:`", colon)),
    )
    .parse(input)
}

/// Parses `flag name`.
fn flag<'src>(input: &'src str, state: &'src str) -> ParseResult<'src, Flag<'src>> {
    let name = sequence::terminated(
        error::context("the name of a flag", name::identifier),
        token::end_of_line,
    );
    let flag = sequence::preceded(
        (token::keyword("flag"), character::space0),
        combinator::cut(name),
    );
    combinator::map(flag, |name| Flag { state, name }).parse(input)
}

/// Parses `entry action1, action2 [guard]`, or the same with `exit`.
fn behavior<'src>(input: &'src str, state: &'src str) -> ParseResult<'src, Behavior<'src>> {
    let (input, kind) = behavior_kind(input)?;
    let (input, _) = character::space0(input)?;
    let (input, actions) = transition_label::action_list(input)?;
    let (input, guard) = guard::optional_guard(input)?;
    let (input, _) = combinator::cut(token::end_of_line).parse(input)?;
    Ok((
        input,
        Behavior {
            state,
            kind,
            actions,
            guard,
        },
    ))
}

fn behavior_kind(input: &str) -> ParseResult<'_, BehaviorKind> {
    branch::alt((
        combinator::value(BehaviorKind::Entry, token::keyword("entry")),
        combinator::value(BehaviorKind::Exit, token::keyword("exit")),
    ))
    .parse(input)
}

/// Parses any text that is not empty.
fn description<'src>(input: &'src str, state: &'src str) -> ParseResult<'src, Description<'src>> {
    let text = combinator::verify(token::rest_of_line, |text: &str| !text.is_empty());
    let description = combinator::map(text, |text| Description { state, text });
    error::context("a description", description).parse(input)
}

#[cfg(test)]
mod tests {
    use super::super::test_support;
    use super::*;
    use crate::diagram::Guard;

    #[test]
    fn a_property_begins_with_the_name_of_its_state() {
        for source in ["A : b", "A:b", "state A : b", "state  A :b"] {
            assert_eq!(property_owner(source).unwrap(), ("b", "A"), "{source}");
        }
        assert_eq!(property_owner("state : b").unwrap(), ("b", "state"));
        assert_eq!(property_owner("A.B : c").unwrap(), ("c", "A.B"));
        for source in ["A", "A b", "A::b", "A\n: b"] {
            assert_eq!(
                test_support::syntax_error(property_owner(source)).expected,
                ["`:`"],
                "{source}"
            );
        }
    }

    #[test]
    fn a_flag_has_a_single_name() {
        let (remaining, parsed) = flag("flag F\nB", "A").unwrap();
        assert_eq!(remaining, "B");
        assert_eq!(
            parsed,
            Flag {
                state: "A",
                name: "F"
            }
        );

        test_support::syntax_error(flag("flags F", "A"));
        assert_eq!(
            test_support::syntax_failure(flag("flag", "A")).expected,
            ["the name of a flag"]
        );
        assert_eq!(
            test_support::syntax_failure(flag("flag F G", "A")).expected,
            ["end of line"]
        );
    }

    #[test]
    fn a_behavior_has_actions_and_an_optional_guard() {
        let (remaining, parsed) = behavior("exit a, b [g]\nB", "A").unwrap();
        assert_eq!(remaining, "B");
        assert_eq!(
            parsed,
            Behavior {
                state: "A",
                kind: BehaviorKind::Exit,
                actions: vec!["a", "b"],
                guard: Some(Guard::Named("g")),
            }
        );
        let (_, parsed) = behavior("entry a", "A").unwrap();
        assert_eq!(parsed.kind, BehaviorKind::Entry);
        assert_eq!(parsed.guard, None);

        test_support::syntax_error(behavior("entryway a", "A"));
        assert_eq!(
            test_support::syntax_failure(behavior("entry [g]", "A")).expected,
            ["the name of an action"]
        );
        assert_eq!(
            test_support::syntax_failure(behavior("entry a b", "A")).expected,
            ["end of line"]
        );
    }

    #[test]
    fn a_description_is_any_text() {
        let (remaining, parsed) = description("a -> b : c \nB", "A").unwrap();
        assert_eq!(remaining, "B");
        assert_eq!(
            parsed,
            Description {
                state: "A",
                text: "a -> b : c"
            }
        );
        assert_eq!(
            test_support::syntax_error(description("  \nB", "A")).expected,
            ["a description"]
        );
    }
}
