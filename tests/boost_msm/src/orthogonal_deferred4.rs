//! OrthogonalDeferred4.cpp

use plantstate::Outcome;

use crate::support::fail_on_unhandled;

plantstate::include_machine!(OrthogonalDeferred4);

struct Ping;

#[derive(Default)]
struct OrthogonalDeferred4 {
    conditional: bool,
    actions: u32,
}

fail_on_unhandled!(OrthogonalDeferred4, orthogonal_deferred4);

fn action(context: &mut OrthogonalDeferred4, _: &Ping) {
    context.actions += 1;
}

fn conditional(context: &OrthogonalDeferred4, _: &Ping) -> bool {
    context.conditional
}

#[test]
fn guard_reject_test() {
    let mut sm = orthogonal_deferred4::Machine::new(OrthogonalDeferred4::default());
    assert_eq!(sm.process_event(Ping), Outcome::Deferred);
    assert_eq!(sm.actions, 0);
}

#[test]
fn handle_discard_test() {
    let mut sm = orthogonal_deferred4::Machine::new(OrthogonalDeferred4 {
        conditional: true,
        ..Default::default()
    });
    sm.process_event(Ping);
    // Retried right away, because the other region has handled it. Boost expects the same from `back` and
    // `back11`, but only one action from `backmp11`.
    assert_eq!(sm.actions, 2);
}
