//! TransitionSkipping.cpp

use std::cell::Cell;

use crate::support::{count_states, fail_on_unhandled};
use transition_skipping::flags::{InOther1, InOther2};

plantstate::include_machine!(TransitionSkipping);

struct Event3;

#[derive(Default)]
struct TransitionSkipping {
    entered: StateCounters,
    exited: StateCounters,
    guard_true: Cell<u32>,
    guard_false: Cell<u32>,
}

fail_on_unhandled!(TransitionSkipping, transition_skipping);
count_states!(TransitionSkipping: nested, other1, other2, other3, other4);

fn guard_true(context: &TransitionSkipping, _: &transition_skipping::Event) -> bool {
    context.guard_true.update(|count| count + 1);
    true
}

fn guard_false<E>(context: &TransitionSkipping, _: &E) -> bool {
    context.guard_false.update(|count| count + 1);
    false
}

#[test]
fn transition_skipping_test() {
    let mut msm = transition_skipping::Machine::new(TransitionSkipping::default());
    assert_eq!(msm.guard_true.get(), 1);
    assert_eq!(msm.guard_false.get(), 2);
    assert_eq!(msm.exited.nested, 1);
    assert_eq!(msm.entered.nested, 1);
    assert_eq!(msm.exited.other2, 0);
    assert_eq!(msm.entered.other2, 1);
    assert_eq!(msm.exited.other1, 0);
    assert_eq!(msm.entered.other1, 0);
    assert_eq!(msm.exited.other3, 0);
    assert_eq!(msm.entered.other3, 0);
    assert_eq!(msm.exited.other4, 0);
    assert_eq!(msm.entered.other4, 0);
    assert!(msm.is_flag_set::<InOther2>());

    msm.process_event(Event3);
    assert_eq!(msm.entered.other1, 1);
    assert!(msm.is_flag_set::<InOther1>());
}
