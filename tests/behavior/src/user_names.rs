plantstate::include_machine!(Context);

#[derive(Default)]
struct Context {
    log: Vec<&'static str>,
}
impl plantstate::Hooks<context::Root> for Context {}

struct Outcome {
    accepted: bool,
}
struct Go;

mod actions {
    use super::Context;

    pub(super) fn log<E>(context: &mut Context, _: &E) {
        context.log.push("log");
    }
}

fn payload(_: &Context, outcome: &Outcome) -> bool {
    outcome.accepted
}

fn queue(context: &mut Context, _: &Outcome) {
    context.log.push("action");
}

fn event(context: &mut Context, _: &context::Event) {
    context.log.push("entry");
}

#[test]
fn generated_names_do_not_hide_user_types_or_functions() {
    let mut sm = context::Machine::new(Context::default());
    assert!(sm.is_flag_set::<context::flags::Outcome>());
    assert_eq!(
        sm.process_event(Outcome { accepted: false }),
        plantstate::Outcome::GuardRejected
    );
    assert_eq!(
        sm.process_event(Outcome { accepted: true }),
        plantstate::Outcome::Handled
    );
    assert_eq!(sm.log, ["action", "entry"]);
    assert!(!sm.is_flag_set::<context::flags::Outcome>());
    sm.process_event(String::new());
    sm.process_event(std::time::Duration::ZERO);
    assert_eq!(sm.log, ["action", "entry", "log", "log"]);
    assert!(sm.is_flag_set::<context::flags::Logged>());
}

#[test]
fn state_names_do_not_hide_runtime_or_generated_types() {
    let mut sm = context::Machine::new(Context::default());
    // The composite is accessible from the module that included the machine.
    let _: Option<context::api::Api> = None;
    let _: Option<context::api::user::User> = None;
    for _ in 0..8 {
        assert_eq!(sm.process_event(Go), plantstate::Outcome::Handled);
    }
    assert!(sm.is_flag_set::<context::flags::Marked>());
}
