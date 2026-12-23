//! KleeneDeferred.cpp

use plantstate::Outcome;

use crate::support::{count_states, fail_on_unhandled};
use kleene_deferred::flags::InStateB;

plantstate::include_machine!(KleeneDeferred);

struct Event1;
struct Event2;

#[derive(Default)]
struct KleeneDeferred {
    entered: StateCounters,
    exited: StateCounters,
}

fail_on_unhandled!(KleeneDeferred, kleene_deferred);
count_states!(KleeneDeferred: state_a, state_b);

fn is_event1(_: &KleeneDeferred, event: &kleene_deferred::Event) -> bool {
    matches!(event, kleene_deferred::Event::Event1(_))
}

#[test]
fn kleene_deferred_test() {
    let mut fsm = kleene_deferred::Machine::new(KleeneDeferred::default());
    assert_eq!(fsm.entered.state_a, 1);

    fsm.process_event(Event1);
    assert!(fsm.is_flag_set::<InStateB>());
    assert_eq!(fsm.exited.state_a, 1);
    assert_eq!(fsm.entered.state_b, 1);

    assert_eq!(fsm.process_event(Event1), Outcome::Deferred);
    assert!(fsm.is_flag_set::<InStateB>());
    assert_eq!(fsm.exited.state_a, 1);
    assert_eq!(fsm.entered.state_b, 1);

    // Goes to StateA, where the deferred event leads back to StateB.
    fsm.process_event(Event2);
    assert!(fsm.is_flag_set::<InStateB>());
    assert_eq!(fsm.exited.state_a, 2);
    assert_eq!(fsm.entered.state_b, 2);
}
