//! Test2RegionsAnonymous.cpp

use crate::support::{count_states, fail_on_unhandled};
use two_regions_anonymous::flags::{InState1, InState1b, InState3};

plantstate::include_machine!(TwoRegionsAnonymous);

struct Event1;

#[derive(Default)]
struct TwoRegionsAnonymous {
    entered: StateCounters,
    exited: StateCounters,
}

fail_on_unhandled!(TwoRegionsAnonymous, two_regions_anonymous);
count_states!(TwoRegionsAnonymous: state1, state2, state3, state1b, state2b);

fn always_true(_: &TwoRegionsAnonymous, _: &Event1) -> bool {
    true
}

fn always_false(_: &TwoRegionsAnonymous, _: &Event1) -> bool {
    false
}

#[test]
fn test_2_regions_anonymous() {
    let mut p = two_regions_anonymous::Machine::new(TwoRegionsAnonymous::default());
    assert!(p.is_flag_set::<InState1>());
    assert!(p.is_flag_set::<InState1b>());

    p.process_event(Event1);
    assert!(p.is_flag_set::<InState3>());
    assert!(p.is_flag_set::<InState1b>());
    assert_eq!(p.exited.state1, 1);
    assert_eq!(p.entered.state1, 1);
    assert_eq!(p.exited.state2, 1);
    assert_eq!(p.entered.state2, 1);
    assert_eq!(p.exited.state3, 0);
    assert_eq!(p.entered.state3, 1);
    assert_eq!(p.entered.state1b, 1);
    assert_eq!(p.exited.state1b, 0);
    assert_eq!(p.entered.state2b, 0);
    assert_eq!(p.exited.state2b, 0);
}
