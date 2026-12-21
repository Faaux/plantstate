use plantstate::{Hooks, Machine, Outcome, StateMachine};

plantstate::include_machine!(Callbacks);

struct Callbacks(Vec<&'static str>);
impl Hooks for Callbacks {}

struct Run(bool);
struct Posted(&'static str);

fn empty(c: &Callbacks) -> bool {
    c.0.is_empty()
}

fn generic<E>(_: &Callbacks, _: &E) -> bool {
    true
}

fn idle(_: &Callbacks, machine: Machine<'_, Callbacks>) -> bool {
    machine.is_flag_set::<callbacks::Idle>()
}

fn allowed(_: &Callbacks, run: &Run, mut machine: Machine<'_, Callbacks>) -> bool {
    machine.post(Posted("guard"));
    run.0
}

fn first(c: &mut Callbacks) {
    c.0.push("context");
}

fn second<E>(c: &mut Callbacks, _: &E) {
    c.0.push("event");
}

fn third(c: &mut Callbacks, mut machine: Machine<'_, Callbacks>) {
    assert!(!machine.is_flag_set::<callbacks::Idle>());
    machine.post(Posted("action"));
    c.0.push("machine");
}

fn fourth(c: &mut Callbacks, run: &Run, machine: Machine<'_, Callbacks>) {
    assert!(run.0 && !machine.is_flag_set::<callbacks::Idle>());
    c.0.push("both");
}

fn delivered(c: &mut Callbacks, posted: &Posted, machine: Machine<'_, Callbacks>) {
    assert!(machine.is_flag_set::<callbacks::Idle>());
    c.0.push(posted.0);
}

#[test]
fn optional_arguments_and_posts_in_order() {
    let mut sm = StateMachine::new(Callbacks(Vec::new()));
    assert_eq!(sm.process_event(Run(true)), Outcome::Handled);
    assert_eq!(
        sm.0,
        ["context", "event", "machine", "both", "guard", "action"]
    );
}

#[test]
fn rejecting_guard_does_not_cancel_its_post() {
    let mut sm = StateMachine::new(Callbacks(Vec::new()));
    assert_eq!(sm.process_event(Run(false)), Outcome::GuardRejected);
    assert_eq!(sm.0, ["guard"]);
}
