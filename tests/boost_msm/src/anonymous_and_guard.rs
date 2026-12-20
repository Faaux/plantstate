//! AnonymousAndGuard.cpp

use plantstate::StateMachine;

use crate::support::*;
use anonymous_and_guard::{InCompleted, InRunning};

plantstate::include_machine!(AnonymousAndGuard);

struct Success {
    value: usize,
}
struct Failure;

#[derive(Default)]
struct AnonymousAndGuard {
    logged: u32,
}

fail_on_unhandled!(AnonymousAndGuard);

/// Boost prints the types of the event and the states.
fn log_action<E>(context: &mut AnonymousAndGuard, _: &E, _: &mut AnonymousAndGuardQueue) {
    context.logged += 1;
}

fn validate(_: &AnonymousAndGuard, event: &Success) -> bool {
    event.value > 0
}

#[test]
fn anonymous_and_guard_test1() {
    let mut sm = StateMachine::new(AnonymousAndGuard::default());
    sm.process_event(Success { value: 0 });
    assert!(sm.is_flag_set::<InRunning>());
    assert!(sm.is_flag_set::<InCompleted>());
    assert_eq!(sm.logged, 2); // not checked in Boost
}

#[test]
fn anonymous_and_guard_test2() {
    let mut sm = StateMachine::new(AnonymousAndGuard::default());
    sm.process_event(Success { value: 1 });
    assert!(sm.is_flag_set::<InRunning>());
    assert!(sm.is_flag_set::<InCompleted>());
    assert_eq!(sm.logged, 3); // not checked in Boost
}
