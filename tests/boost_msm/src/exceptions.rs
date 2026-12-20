//! Backmp11Exceptions.cpp, with panics instead of exceptions

use std::cell::Cell;
use std::mem::take;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use plantstate::StateMachine;

use crate::support::*;
use exceptions::{InMyState, InShortState};

plantstate::include_machine!(Exceptions);

struct TriggerException {
    throw_if: ThrowTime,
}
struct TriggerCompletionTransition;

#[derive(Clone, Copy, PartialEq)]
enum ThrowTime {
    TransitionGuard,
    SourceExitAction,
    TransitionAction,
    TargetEntryAction,
}

#[derive(Default)]
struct Exceptions {
    guard_calls: Cell<u32>,
    action_calls: u32,
    my_state_entries: u32,
    my_state_exits: u32,
    my_other_state_entries: u32,
    my_other_state_exits: u32,
}

fail_on_unhandled!(Exceptions);

/// Tells the panics of this test apart from failed assertions.
struct Exception;

fn throw() {
    resume_unwind(Box::new(Exception)); // unlike `panic!`, this does not print anything
}

fn throws(action: impl FnOnce()) -> bool {
    match catch_unwind(AssertUnwindSafe(action)) {
        Ok(()) => false,
        Err(panic) if panic.is::<Exception>() => true,
        Err(panic) => resume_unwind(panic),
    }
}

impl TriggerException {
    fn throw_if(&self, time: ThrowTime) {
        if self.throw_if == time {
            throw();
        }
    }
}

fn my_guard(context: &Exceptions, event: &TriggerException) -> bool {
    context.guard_calls.update(|count| count + 1);
    event.throw_if(ThrowTime::TransitionGuard);
    true
}

fn my_action(context: &mut Exceptions, event: &TriggerException, _: &mut ExceptionsQueue) {
    context.action_calls += 1;
    event.throw_if(ThrowTime::TransitionAction);
}

// Entry and exit only do something for `TriggerException`, like the overloads in Boost.

fn enter_my_state(context: &mut Exceptions, event: &ExceptionsEvent, _: &mut ExceptionsQueue) {
    if let ExceptionsEvent::TriggerException(event) = event {
        context.my_state_entries += 1;
        event.throw_if(ThrowTime::TargetEntryAction);
    }
}

fn exit_my_state(context: &mut Exceptions, event: &ExceptionsEvent, _: &mut ExceptionsQueue) {
    if let ExceptionsEvent::TriggerException(event) = event {
        context.my_state_exits += 1;
        event.throw_if(ThrowTime::SourceExitAction);
    }
}

fn enter_my_other_state(
    context: &mut Exceptions,
    event: &ExceptionsEvent,
    _: &mut ExceptionsQueue,
) {
    if let ExceptionsEvent::TriggerException(event) = event {
        context.my_other_state_entries += 1;
        event.throw_if(ThrowTime::TargetEntryAction);
    }
}

fn exit_my_other_state(context: &mut Exceptions, event: &ExceptionsEvent, _: &mut ExceptionsQueue) {
    if let ExceptionsEvent::TriggerException(event) = event {
        context.my_other_state_exits += 1;
        event.throw_if(ThrowTime::SourceExitAction);
    }
}

fn always_throw(_: &mut Exceptions, _: &ExceptionsEvent, _: &mut ExceptionsQueue) {
    throw();
}

#[test]
fn external_transition() {
    let mut test_machine = StateMachine::new(Exceptions::default());
    let process = |test_machine: &mut StateMachine<Exceptions>, throw_if| {
        throws(|| {
            test_machine.process_event(TriggerException { throw_if });
        })
    };

    assert!(process(&mut test_machine, ThrowTime::TransitionGuard));
    assert!(test_machine.is_flag_set::<InMyState>());
    assert_eq!(test_machine.guard_calls.take(), 1);
    assert_eq!(test_machine.my_state_exits, 0);

    assert!(process(&mut test_machine, ThrowTime::SourceExitAction));
    assert!(test_machine.is_flag_set::<InMyState>());
    assert_eq!(take(&mut test_machine.my_state_exits), 1);
    assert_eq!(test_machine.action_calls, 0);

    // `backmp11` is in MyOtherState after this. `plantstate` only changes the state once it was
    // entered.
    assert!(process(&mut test_machine, ThrowTime::TransitionAction));
    assert!(test_machine.is_flag_set::<InMyState>());
    assert_eq!(take(&mut test_machine.action_calls), 1);
    assert_eq!(test_machine.my_other_state_entries, 0);

    // So this is the same transition again, while `backmp11` goes back to MyState.
    assert!(process(&mut test_machine, ThrowTime::TargetEntryAction));
    assert!(test_machine.is_flag_set::<InMyState>());
    assert_eq!(take(&mut test_machine.my_other_state_entries), 1);
    assert_eq!(test_machine.my_state_entries, 0);
    assert_eq!(test_machine.my_other_state_exits, 0);
}

#[test]
fn completion_transition() {
    let mut test_machine = StateMachine::new(Exceptions::default());
    assert!(throws(|| {
        test_machine.process_event(TriggerCompletionTransition);
    }));
    // AlwaysThrowingState in `backmp11`. The first transition is done, the anonymous one is not.
    assert!(test_machine.is_flag_set::<InShortState>());
}
