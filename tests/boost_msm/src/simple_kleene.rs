//! SimpleKleene.cpp

use plantstate::StateMachine;

use crate::support::*;

plantstate::include_machine!(SimpleKleene);

struct Event0;

#[derive(Default)]
struct SimpleKleene {
    entered: StateCounters,
    exited: StateCounters,
    action0: u32,
    action1: u32,
}

fail_on_unhandled!(SimpleKleene);
count_states!(SimpleKleene: state0, state1);

fn action0(context: &mut SimpleKleene, _: &Event0, _: &mut SimpleKleeneQueue) {
    context.action0 += 1;
}

fn action1(context: &mut SimpleKleene, _: &SimpleKleeneEvent, _: &mut SimpleKleeneQueue) {
    context.action1 += 1;
}

fn guard_false(_: &SimpleKleene, _: &Event0) -> bool {
    false
}

fn guard_true(_: &SimpleKleene, _: &SimpleKleeneEvent) -> bool {
    true
}

#[test]
fn simple_kleene_test() {
    let mut fsm = StateMachine::new(SimpleKleene::default());
    assert_eq!((fsm.entered.state0, fsm.exited.state0), (1, 0));

    fsm.process_event(Event0);
    assert_eq!((fsm.entered.state0, fsm.exited.state0), (1, 1));
    assert_eq!((fsm.entered.state1, fsm.exited.state1), (1, 0));

    // Not checked in Boost. Both transitions lead to the same state.
    assert_eq!((fsm.action0, fsm.action1), (0, 1));
}
