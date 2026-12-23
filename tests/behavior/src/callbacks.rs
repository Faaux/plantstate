use plantstate::{Hooks, Outcome};

plantstate::include_machine!(Callbacks);

#[derive(Default)]
struct Callbacks {
    log: Vec<&'static str>,
}
impl Hooks<callbacks::Root> for Callbacks {}

struct Run {
    allowed: bool,
}

struct Posted {
    source: &'static str,
}

fn empty(c: &Callbacks) -> bool {
    c.log.is_empty()
}

fn generic<E>(_: &Callbacks, _: &E) -> bool {
    true
}

fn idle(_: &Callbacks, machine: callbacks::CallbackContext<'_>) -> bool {
    machine.is_flag_set::<callbacks::flags::Idle>()
}

fn allowed(_: &Callbacks, run: &Run, mut machine: callbacks::CallbackContext<'_>) -> bool {
    machine.post(Posted { source: "guard" });
    run.allowed
}

fn first(c: &mut Callbacks) {
    c.log.push("context");
}

fn second<E>(c: &mut Callbacks, _: &E) {
    c.log.push("event");
}

fn third(c: &mut Callbacks, machine: &mut callbacks::CallbackContext<'_>) {
    assert!(!machine.is_flag_set::<callbacks::flags::Idle>());
    machine.post(Posted { source: "action" });
    c.log.push("machine");
}

fn fourth(c: &mut Callbacks, run: &Run, machine: &mut callbacks::CallbackContext<'_>) {
    assert!(run.allowed && !machine.is_flag_set::<callbacks::flags::Idle>());
    c.log.push("both");
}

fn delivered(c: &mut Callbacks, posted: &Posted, machine: &mut callbacks::CallbackContext<'_>) {
    assert!(machine.is_flag_set::<callbacks::flags::Idle>());
    c.log.push(posted.source);
}

#[test]
fn optional_arguments_and_posts_in_order() {
    let mut sm = callbacks::Machine::new(Callbacks::default());
    assert_eq!(sm.process_event(Run { allowed: true }), Outcome::Handled);
    assert_eq!(
        sm.log,
        ["context", "event", "machine", "both", "guard", "action"]
    );
}

#[test]
fn rejecting_guard_does_not_cancel_its_post() {
    let mut sm = callbacks::Machine::new(Callbacks::default());
    assert_eq!(
        sm.process_event(Run { allowed: false }),
        Outcome::GuardRejected
    );
    assert_eq!(sm.log, ["guard"]);
}
