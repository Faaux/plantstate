//! Helpers shared by the tests of the parsers.

use std::fmt::Debug;

use nom::Err as NomErr;

use super::syntax_error::{ParseResult, SyntaxError};
use crate::diagram::{Endpoint, Transition, TransitionKind, Trigger};

/// Returns the error of a parser that allows for other alternatives.
pub(super) fn syntax_error<T: Debug>(result: ParseResult<'_, T>) -> SyntaxError<'_> {
    match result {
        Err(NomErr::Error(error)) => error,
        other => panic!("expected an error that allows for backtracking, got {other:?}"),
    }
}

/// Returns the error of a parser that rules out any other alternative.
pub(super) fn syntax_failure<T: Debug>(result: ParseResult<'_, T>) -> SyntaxError<'_> {
    match result {
        Err(NomErr::Failure(error)) => error,
        other => panic!("expected an error without backtracking, got {other:?}"),
    }
}

pub(super) fn transition_between<'src>(source: &'src str, target: &'src str) -> Transition<'src> {
    Transition {
        source: Endpoint::State(source),
        target: Endpoint::State(target),
        kind: TransitionKind::External,
        trigger: Trigger::Anonymous,
        actions: Vec::new(),
        guard: None,
    }
}
