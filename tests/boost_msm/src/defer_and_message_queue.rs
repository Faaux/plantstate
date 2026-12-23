//! TestDeferAndMessageQueue.cpp

use crate::support::{count_states, fail_on_unhandled};
use defer_and_message_queue::flags::{InConnecting, InResolving, InState22};

plantstate::include_machine!(DeferAndMessageQueue);

struct EventResolve;
struct EventResolved;
struct EventConnect;
struct EventRead;
struct EventD;

#[derive(Default)]
struct DeferAndMessageQueue {
    entered: StateCounters,
    exited: StateCounters,
    expected_action: u32,
}

fail_on_unhandled!(DeferAndMessageQueue, defer_and_message_queue);
count_states!(DeferAndMessageQueue: unresolved, resolving, resolved, connecting, state22);

fn enqueue_action1(
    _: &mut DeferAndMessageQueue,
    _: &EventConnect,
    cb: &mut defer_and_message_queue::CallbackContext<'_>,
) {
    cb.post(EventResolve);
}

fn enqueue_action2(
    _: &mut DeferAndMessageQueue,
    _: &EventConnect,
    cb: &mut defer_and_message_queue::CallbackContext<'_>,
) {
    cb.post(EventConnect);
}

fn expected_action(context: &mut DeferAndMessageQueue, _: &EventConnect) {
    context.expected_action += 1;
}

#[test]
fn test_defer_and_message_queue() {
    let mut p = defer_and_message_queue::Machine::new(DeferAndMessageQueue::default());

    p.process_event(EventConnect);
    assert!(p.is_flag_set::<InResolving>());
    assert!(p.is_flag_set::<InState22>());
    assert_eq!(p.exited.unresolved, 1);
    assert_eq!(p.entered.unresolved, 1);
    assert_eq!(p.entered.resolving, 1);

    p.process_event(EventResolved);
    assert!(p.is_flag_set::<InConnecting>());
    assert!(p.is_flag_set::<InState22>());
    assert_eq!(p.exited.resolved, 1);
    assert_eq!(p.entered.resolved, 1);
    assert_eq!(p.exited.resolving, 1);
    assert_eq!(p.entered.connecting, 1);
    assert_eq!(p.expected_action, 1);
}
