//! BigWithFunctors.cpp

use crate::support::{count_states, fail_on_unhandled};
use big_with_functors::flags::{InState1, InState12};

plantstate::include_machine!(BigWithFunctors);

struct Event1;
struct Event2;

#[derive(Default)]
struct BigWithFunctors {
    entered: StateCounters,
    exited: StateCounters,
}

fail_on_unhandled!(BigWithFunctors, big_with_functors);
count_states!(
    BigWithFunctors: state1, state2, state3, state4, state5, state6, state7, state8, state9,
    state10, state11, state12,
);

#[test]
fn big_with_functors_test() {
    let mut p = big_with_functors::Machine::new(BigWithFunctors::default());
    assert!(p.is_flag_set::<InState1>());
    assert_eq!(p.exited.state1, 0);
    assert_eq!(p.entered.state1, 1);
    assert_eq!(p.exited.state5, 0);
    assert_eq!(p.entered.state5, 0);

    for _ in 0..11 {
        p.process_event(Event1);
    }
    assert!(p.is_flag_set::<InState12>());
    assert_eq!(p.exited.state12, 0);
    assert_eq!(p.entered.state12, 1);
    assert_eq!(p.exited.state2, 1);
    assert_eq!(p.entered.state2, 1);
    assert_eq!(p.exited.state7, 1);
    assert_eq!(p.entered.state7, 1);
    assert_eq!(p.exited.state10, 1);
    assert_eq!(p.entered.state10, 1);

    for _ in 0..11 {
        p.process_event(Event2);
    }
    assert!(p.is_flag_set::<InState1>());
    assert_eq!(p.exited.state1, 1);
    assert_eq!(p.entered.state1, 2);
    assert_eq!(p.exited.state2, 2);
    assert_eq!(p.entered.state2, 2);
    assert_eq!(p.exited.state7, 2);
    assert_eq!(p.entered.state7, 2);
    assert_eq!(p.exited.state10, 2);
    assert_eq!(p.entered.state10, 2);
}
