//! TestDeferAndMessageQueue2.cpp

use plantstate::{Outcome, StateMachine};

use crate::support::*;
use defer_and_message_queue2::InState11;

plantstate::include_machine!(DeferAndMessageQueue2);

struct Event1;
struct Event2;
struct EventD;

#[derive(Default)]
struct DeferAndMessageQueue2 {
    entered: StateCounters,
    exited: StateCounters,
    expected_action: u32,
    expected_action2: u32,
}

fail_on_unhandled!(DeferAndMessageQueue2);
count_states!(DeferAndMessageQueue2: state11, state12, state13);

fn enqueue_action(
    _: &mut DeferAndMessageQueue2,
    _: &Event1,
    queue: &mut DeferAndMessageQueue2Queue,
) {
    queue.post(Event2);
}

fn expected_action(
    context: &mut DeferAndMessageQueue2,
    _: &EventD,
    _: &mut DeferAndMessageQueue2Queue,
) {
    context.expected_action += 1;
}

fn expected_action2(
    context: &mut DeferAndMessageQueue2,
    _: &Event2,
    _: &mut DeferAndMessageQueue2Queue,
) {
    context.expected_action2 += 1;
}

#[test]
fn test_defer_and_message_queue_2() {
    let mut p = StateMachine::new(DeferAndMessageQueue2::default());

    assert_eq!(p.process_event(EventD), Outcome::Deferred);
    assert!(p.is_flag_set::<InState11>());
    assert_eq!(p.entered.state11, 1);

    // The deferred `EventD` comes before the posted `Event2`.
    p.process_event(Event1);
    assert!(p.is_flag_set::<InState11>());
    assert_eq!(p.exited.state11, 1);
    assert_eq!(p.entered.state12, 1);
    assert_eq!(p.exited.state12, 1);
    assert_eq!(p.entered.state11, 2);
    assert_eq!(p.exited.state13, 1);
    assert_eq!(p.entered.state13, 1);
    assert_eq!(p.expected_action, 1);
    assert_eq!(p.expected_action2, 0);
}
