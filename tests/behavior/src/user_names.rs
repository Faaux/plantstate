plantstate::include_machine!(Context);

struct Context(Vec<&'static str>);
impl plantstate::Hooks<context::Root> for Context {}

struct Outcome(bool);
struct Go;

mod actions {
    use super::Context;

    pub(super) fn log<E>(context: &mut Context, _: &E) {
        context.0.push("log");
    }
}

fn payload(_: &Context, outcome: &Outcome) -> bool {
    outcome.0
}

fn queue(context: &mut Context, _: &Outcome) {
    context.0.push("action");
}

fn event(context: &mut Context, _: &context::Event) {
    context.0.push("entry");
}

#[test]
fn generated_names_do_not_hide_user_types_or_functions() {
    let mut sm = context::Machine::new(Context(Vec::new()));
    assert!(sm.is_flag_set::<context::flags::Outcome>());
    assert_eq!(
        sm.process_event(Outcome(false)),
        plantstate::Outcome::GuardRejected
    );
    assert_eq!(
        sm.process_event(Outcome(true)),
        plantstate::Outcome::Handled
    );
    assert_eq!(sm.0, ["action", "entry"]);
    assert!(!sm.is_flag_set::<context::flags::Outcome>());
    sm.process_event(String::new());
    sm.process_event(std::time::Duration::ZERO);
    assert_eq!(sm.0, ["action", "entry", "log", "log"]);
    assert!(sm.is_flag_set::<context::flags::Logged>());
}

#[test]
fn state_names_do_not_hide_runtime_or_generated_types() {
    let mut sm = context::Machine::new(Context(Vec::new()));
    // The composite is accessible from the module that included the machine.
    let _: Option<context::api::Api> = None;
    for _ in 0..8 {
        assert_eq!(sm.process_event(Go), plantstate::Outcome::Handled);
    }
    assert!(sm.is_flag_set::<context::flags::Marked>());
}
