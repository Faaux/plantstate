//! Backmp11Heapless.cpp, only the events posted while the machine starts

use plantstate::StateMachine;

use crate::support::*;

plantstate::include_machine!(Heapless);

struct Greet;

#[derive(Default)]
struct Heapless {
    events: u32,
}

fail_on_unhandled!(Heapless);

fn post_greets(_: &mut Heapless, _: &HeaplessEvent, queue: &mut HeaplessQueue) {
    queue.post(Greet);
    queue.post(Greet);
    queue.post(Greet);
}

fn count_event(context: &mut Heapless, _: &Greet, _: &mut HeaplessQueue) {
    context.events += 1;
}

#[test]
fn heapless_state_machine() {
    let sm = StateMachine::new(Heapless::default());
    assert_eq!(sm.events, 3);
}
