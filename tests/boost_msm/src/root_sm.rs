//! Backmp11RootSm.cpp and Backmp11Context.cpp

use plantstate::{Outcome, StateMachine};

use crate::support::*;

plantstate::include_machine!(RootSm);

struct EnterSubFsm;
struct ExitSubFsm;
struct TriggerAction;
struct TriggerActionWithGuard;

#[derive(Default)]
struct RootSm {
    machine_entries: u32,
    machine_exits: u32,
}

fail_on_unhandled!(RootSm);
empty_actions!(action);

fn count_machine_entry(context: &mut RootSm, _: &RootSmEvent, _: &mut RootSmQueue) {
    context.machine_entries += 1;
}

fn count_machine_exit(context: &mut RootSm, _: &RootSmEvent, _: &mut RootSmQueue) {
    context.machine_exits += 1;
}

fn guard(_: &RootSm, _: &TriggerActionWithGuard) -> bool {
    true
}

#[test]
fn backmp11_root_sm_test() {
    let mut upper_machine = StateMachine::new(RootSm::default());
    assert_eq!(upper_machine.machine_entries, 1);

    upper_machine.process_event(EnterSubFsm);
    assert_eq!(upper_machine.machine_entries, 2);

    let outcome = upper_machine.process_event(TriggerAction);
    assert_eq!(outcome, Outcome::Handled);
    let outcome = upper_machine.process_event(TriggerActionWithGuard);
    assert_eq!(outcome, Outcome::Handled);

    upper_machine.process_event(EnterSubFsm);
    assert_eq!(upper_machine.machine_entries, 3);

    upper_machine.process_event(ExitSubFsm);
    assert_eq!(upper_machine.machine_exits, 1);

    upper_machine.process_event(ExitSubFsm);
    assert_eq!(upper_machine.machine_exits, 2);
}
