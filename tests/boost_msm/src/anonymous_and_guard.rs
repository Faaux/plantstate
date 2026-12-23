//! AnonymousAndGuard.cpp

use crate::support::fail_on_unhandled;
use anonymous_and_guard::flags::{InCompleted, InRunning};

plantstate::include_machine!(AnonymousAndGuard);

struct Success {
    value: usize,
}
struct Failure;

#[derive(Default)]
struct AnonymousAndGuard {
    logged: u32,
}

fail_on_unhandled!(AnonymousAndGuard, anonymous_and_guard);

/// Boost prints the types of the event and the states.
fn log_action<E>(context: &mut AnonymousAndGuard, _: &E) {
    context.logged += 1;
}

fn validate(_: &AnonymousAndGuard, event: &Success) -> bool {
    event.value > 0
}

#[test]
fn anonymous_and_guard_test1() {
    let mut sm = anonymous_and_guard::Machine::new(AnonymousAndGuard::default());
    sm.process_event(Success { value: 0 });
    assert!(sm.is_flag_set::<InRunning>());
    assert!(sm.is_flag_set::<InCompleted>());
    assert_eq!(sm.logged, 2); // not checked in Boost
}

#[test]
fn anonymous_and_guard_test2() {
    let mut sm = anonymous_and_guard::Machine::new(AnonymousAndGuard::default());
    sm.process_event(Success { value: 1 });
    assert!(sm.is_flag_set::<InRunning>());
    assert!(sm.is_flag_set::<InCompleted>());
    assert_eq!(sm.logged, 3); // not checked in Boost
}
