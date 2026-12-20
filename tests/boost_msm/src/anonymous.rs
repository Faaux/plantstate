//! Anonymous.cpp and AnonymousEuml.cpp

use std::cell::Cell;

use plantstate::StateMachine;

use crate::support::*;
use anonymous::InState4;

plantstate::include_machine!(Anonymous);

struct Event1;

#[derive(Default)]
struct Anonymous {
    entered: StateCounters,
    exited: StateCounters,
    always_true: Cell<u32>,
    always_false: Cell<u32>,
    state2_to_state3: u32,
    state3_to_state4: u32,
}

fail_on_unhandled!(Anonymous);
count_states!(Anonymous: state1, state2, state3, state4);

fn state2_to_state3(context: &mut Anonymous, _: &AnonymousEvent, _: &mut AnonymousQueue) {
    context.state2_to_state3 += 1;
}

fn state3_to_state4(context: &mut Anonymous, _: &AnonymousEvent, _: &mut AnonymousQueue) {
    context.state3_to_state4 += 1;
}

fn always_true(context: &Anonymous, _: &AnonymousEvent) -> bool {
    context.always_true.update(|count| count + 1);
    true
}

fn always_false(context: &Anonymous, _: &AnonymousEvent) -> bool {
    context.always_false.update(|count| count + 1);
    false
}

#[test]
fn anonymous_test() {
    // This also takes all anonymous transitions.
    let mut p = StateMachine::new(Anonymous::default());
    assert!(p.is_flag_set::<InState4>());
    assert_eq!(p.exited.state1, 1);
    assert_eq!(p.entered.state1, 1);
    assert_eq!(p.exited.state2, 1);
    assert_eq!(p.entered.state2, 1);
    assert_eq!(p.exited.state3, 1);
    assert_eq!(p.entered.state3, 1);
    assert_eq!(p.entered.state4, 1);
    assert_eq!(p.always_true.get(), 1);
    assert_eq!(p.always_false.get(), 1);
    assert_eq!(p.state2_to_state3, 1);
    assert_eq!(p.state3_to_state4, 1);

    // This event goes back to the initial state, so it starts another round.
    p.process_event(Event1);
    assert!(p.is_flag_set::<InState4>());
    assert_eq!(p.exited.state1, 2);
    assert_eq!(p.entered.state1, 2);
    assert_eq!(p.exited.state2, 2);
    assert_eq!(p.entered.state2, 2);
    assert_eq!(p.exited.state3, 2);
    assert_eq!(p.entered.state3, 2);
    assert_eq!(p.entered.state4, 2);
    assert_eq!(p.exited.state4, 1);
    assert_eq!(p.always_true.get(), 2);
    assert_eq!(p.always_false.get(), 2);
    assert_eq!(p.state2_to_state3, 2);
    assert_eq!(p.state3_to_state4, 2);
}
