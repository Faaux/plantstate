//! Backmp11Transitions.cpp

use std::mem::take;

use plantstate::StateMachine;

use crate::support::*;
use transitions::InMyOtherState;

plantstate::include_machine!(Transitions);

struct TriggerTransition;
struct TriggerInternalTransition;
struct TriggerInternalTransitionWithGuard {
    value: bool,
}
struct TriggerSmInternalTransition;
struct TriggerAnyTransition;
struct EnterSubmachine;

#[derive(Default)]
struct Transitions {
    entered: StateCounters,
    /// The number of actions per state or state machine whose transition was taken.
    machine: u32,
    my_state: u32,
    submachine: u32,
    my_substate: u32,
}

fail_on_unhandled!(Transitions);

// Only the entries are checked, so `count_states!` would be too much.
#[derive(Default)]
struct StateCounters {
    machine: u32,
    submachine: u32,
}

mod enter {
    use super::*;

    pub fn machine(context: &mut Transitions, _: &TransitionsEvent, _: &mut TransitionsQueue) {
        context.entered.machine += 1;
    }

    pub fn submachine(context: &mut Transitions, _: &TransitionsEvent, _: &mut TransitionsQueue) {
        context.entered.submachine += 1;
    }
}

fn machine_action<E>(context: &mut Transitions, _: &E, _: &mut TransitionsQueue) {
    context.machine += 1;
}

fn my_state_action<E>(context: &mut Transitions, _: &E, _: &mut TransitionsQueue) {
    context.my_state += 1;
}

fn submachine_action<E>(context: &mut Transitions, _: &E, _: &mut TransitionsQueue) {
    context.submachine += 1;
}

fn my_substate_action<E>(context: &mut Transitions, _: &E, _: &mut TransitionsQueue) {
    context.my_substate += 1;
}

fn my_guard(_: &Transitions, event: &TriggerInternalTransitionWithGuard) -> bool {
    event.value
}

fn not_my_guard(_: &Transitions, event: &TriggerInternalTransitionWithGuard) -> bool {
    !event.value
}

#[test]
fn start_stop() {
    let test_machine = StateMachine::new(Transitions::default());
    assert_eq!(test_machine.entered.machine, 1);
}

#[test]
fn transitions_test() {
    let mut test_machine = StateMachine::new(Transitions::default());

    test_machine.process_event(TriggerAnyTransition);
    assert_eq!(take(&mut test_machine.machine), 1);

    test_machine.process_event(TriggerInternalTransition);
    assert_eq!(take(&mut test_machine.my_state), 1);

    // Ensure MyState consumes the event instead of the state machine.
    test_machine.process_event(TriggerSmInternalTransition);
    assert_eq!(take(&mut test_machine.my_state), 1);
    assert_eq!(test_machine.machine, 0);

    test_machine.process_event(TriggerTransition);
    assert_eq!(take(&mut test_machine.my_state), 1);
    assert!(test_machine.is_flag_set::<InMyOtherState>());

    test_machine.process_event(TriggerAnyTransition);
    assert_eq!(take(&mut test_machine.machine), 1);

    test_machine.process_event(TriggerSmInternalTransition);
    assert_eq!(take(&mut test_machine.machine), 1);
}

#[test]
fn submachine_transitions() {
    let mut test_machine = StateMachine::new(Transitions::default());

    test_machine.process_event(EnterSubmachine);
    assert_eq!(test_machine.entered.submachine, 1);

    // Rejected by the state within the submachine, so the submachine gets it.
    test_machine.process_event(TriggerInternalTransitionWithGuard { value: false });
    assert_eq!(take(&mut test_machine.submachine), 1);

    test_machine.process_event(TriggerInternalTransitionWithGuard { value: true });
    assert_eq!(take(&mut test_machine.my_substate), 1);
}
