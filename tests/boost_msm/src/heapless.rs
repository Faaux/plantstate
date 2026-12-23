//! Backmp11Heapless.cpp, only the events posted while the machine starts

use crate::support::fail_on_unhandled;

plantstate::include_machine!(Heapless);

struct Greet;

#[derive(Default)]
struct Heapless {
    events: u32,
}

fail_on_unhandled!(Heapless, heapless);

fn post_greets(_: &mut Heapless, _: &heapless::Event, cb: &mut heapless::CallbackContext<'_>) {
    cb.post(Greet);
    cb.post(Greet);
    cb.post(Greet);
}

fn count_event(context: &mut Heapless, _: &Greet) {
    context.events += 1;
}

#[test]
fn heapless_state_machine() {
    let sm = heapless::Machine::new(Heapless::default());
    assert_eq!(sm.events, 3);
}
