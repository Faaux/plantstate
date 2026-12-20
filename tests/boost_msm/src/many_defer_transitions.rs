//! ManyDeferTransitions.cpp and `uml_defer_transitions` of Backmp11ManyDeferTransitions.cpp

use plantstate::{Outcome, StateMachine};

use crate::support::*;
use many_defer_transitions::{InState4, InState5};

plantstate::include_machine!(ManyDeferTransitions);

struct Event1;
struct Event2;
struct Event3;
struct Event4;

trait Number {
    const NUMBER: u32;
}
impl Number for Event1 {
    const NUMBER: u32 = 1;
}
impl Number for Event2 {
    const NUMBER: u32 = 2;
}
impl Number for Event3 {
    const NUMBER: u32 = 3;
}
impl Number for Event4 {
    const NUMBER: u32 = 4;
}

#[derive(Default)]
struct ManyDeferTransitions {
    processed_events: Vec<u32>,
}

fail_on_unhandled!(ManyDeferTransitions);

fn action<E: Number>(context: &mut ManyDeferTransitions, _: &E, _: &mut ManyDeferTransitionsQueue) {
    context.processed_events.push(E::NUMBER);
}

#[test]
fn back_many_deferred_transitions() {
    let mut sm1 = StateMachine::new(ManyDeferTransitions::default());
    sm1.process_event(Event1);
    sm1.process_event(Event2);
    sm1.process_event(Event3);
    sm1.process_event(Event4);
    assert!(sm1.is_flag_set::<InState5>());

    // Not checked in Boost. `Event1` is still deferred, as every event is only retried once. Boost 1.93
    // starts over whenever it has handled a deferred event, so it gets 4, 2, 1, 3.
    assert_eq!(sm1.processed_events, [4, 2, 3]);
}

#[test]
fn uml_defer_transitions() {
    let mut state_machine = StateMachine::new(ManyDeferTransitions::default());
    assert_eq!(state_machine.process_event(Event2), Outcome::Deferred);
    assert_eq!(state_machine.process_event(Event3), Outcome::Deferred);
    assert_eq!(state_machine.process_event(Event1), Outcome::Deferred);

    state_machine.process_event(Event4);
    assert!(state_machine.is_flag_set::<InState4>());
    assert_eq!(state_machine.processed_events, [4, 2, 3, 1]);
}
