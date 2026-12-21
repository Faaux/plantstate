use plantstate::StateMachine;

plantstate::include_machine!(Context);

struct Context(Vec<&'static str>);
impl plantstate::Hooks for Context {}

struct Outcome(bool);
struct Go;

mod actions {
    use super::{Context, ContextQueue};

    pub(super) fn log<E>(context: &mut Context, _: &E, _: &mut ContextQueue) {
        context.0.push("log");
    }
}

fn payload(_: &Context, outcome: &Outcome) -> bool {
    outcome.0
}

fn queue(context: &mut Context, _: &Outcome, _: &mut ContextQueue) {
    context.0.push("action");
}

fn event(context: &mut Context, _: &ContextEvent, _: &mut ContextQueue) {
    context.0.push("entry");
}

#[test]
fn generated_names_do_not_hide_user_types_or_functions() {
    let mut sm = StateMachine::new(Context(Vec::new()));
    assert!(sm.is_flag_set::<context::Outcome>());
    assert_eq!(
        sm.process_event(Outcome(false)),
        plantstate::Outcome::GuardRejected
    );
    assert_eq!(
        sm.process_event(Outcome(true)),
        plantstate::Outcome::Handled
    );
    assert_eq!(sm.0, ["action", "entry"]);
    assert!(!sm.is_flag_set::<context::Outcome>());
    sm.process_event(String::new());
    sm.process_event(std::time::Duration::ZERO);
    assert_eq!(sm.0, ["action", "entry", "log", "log"]);
    assert!(sm.is_flag_set::<context::Logged>());
}

#[test]
fn state_names_do_not_hide_runtime_or_generated_types() {
    let mut sm = StateMachine::new(Context(Vec::new()));
    // The public composite module keeps its name even when a helper prefers it too.
    let _: Option<context::api::ApiStates> = None;
    for _ in 0..8 {
        assert_eq!(sm.process_event(Go), plantstate::Outcome::Handled);
    }
    assert!(sm.is_flag_set::<context::Marked>());
}
