//! Backmp11EntryExit.cpp and Entries.cpp, only the default entry and exit of the submachine

use crate::support::{count_states, fail_on_unhandled};
use entry_exit::flags::{InState0, InSubmachine, InSubstate0, InSubstate1};

plantstate::include_machine!(EntryExit);

struct EnterSubmachine;
struct ExitSubmachine;

#[derive(Default)]
struct EntryExit {
    entered: StateCounters,
    exited: StateCounters,
}

fail_on_unhandled!(EntryExit, entry_exit);
count_states!(EntryExit: state0, submachine, substate0, substate1);

#[test]
fn backmp11_entry_exit_test() {
    let mut p = entry_exit::Machine::new(EntryExit::default());
    assert!(p.is_flag_set::<InState0>());
    assert_eq!(p.entered.state0, 1);

    p.process_event(EnterSubmachine);
    assert!(p.is_flag_set::<InSubmachine>());
    assert!(p.is_flag_set::<InSubstate0>());
    assert!(p.is_flag_set::<InSubstate1>());
    assert_eq!(p.exited.state0, 1);
    assert_eq!(p.entered.submachine, 1);
    assert_eq!(p.entered.substate0, 1);
    assert_eq!(p.entered.substate1, 1);

    p.process_event(ExitSubmachine);
    assert!(p.is_flag_set::<InState0>());
    assert_eq!(p.entered.state0, 2);
    assert_eq!(p.exited.submachine, 1);
    assert_eq!(p.exited.substate0, 1);
    assert_eq!(p.exited.substate1, 1);
}
