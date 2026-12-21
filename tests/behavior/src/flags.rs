use std::cell::RefCell;
use std::rc::Rc;

use plantstate::{Flags, Hooks, Machine, Outcome, StateMachine};

plantstate::include_machine!(Coordinator);

struct Coordinator(Rc<RefCell<Vec<String>>>);
impl Hooks for Coordinator {}

struct StartSession;
struct Work;
struct EndSession;

fn session_active(_: &Coordinator, machine: Machine<'_, Coordinator>) -> bool {
    machine.is_flag_set::<coordinator::SessionActive>()
}

fn started(_: &Coordinator, _: &StartSession, machine: Machine<'_, Coordinator>) -> bool {
    machine.is_flag_set::<coordinator::Ready>()
}

fn in_session(_: &Coordinator, _: &CoordinatorEvent, flags: Flags<'_, Coordinator>) -> bool {
    flags.is_flag_set::<coordinator::SessionActive>()
}

macro_rules! snapshot {
    ($view:ident) => {{
        use coordinator::*;
        let active = [
            ("Idle", $view.is_flag_set::<Idle>()),
            ("Session", $view.is_flag_set::<SessionActive>()),
            ("Ready", $view.is_flag_set::<Ready>()),
            ("Busy", $view.is_flag_set::<Busy>()),
            ("Paused", $view.is_flag_set::<Paused>()),
            ("Enabled", $view.is_flag_set::<Enabled>()),
            ("Offline", $view.is_flag_set::<Offline>()),
        ];
        let names: Vec<_> = active
            .into_iter()
            .filter_map(|(name, set)| set.then_some(name))
            .collect();
        names.join(" ")
    }};
}

fn record(
    c: &mut Coordinator,
    _: &CoordinatorEvent,
    _: &mut CoordinatorQueue,
    flags: Flags<'_, Coordinator>,
) {
    c.0.borrow_mut().push(snapshot!(flags));
}

fn transition(c: &mut Coordinator, machine: Machine<'_, Coordinator>) {
    c.0.borrow_mut().push(snapshot!(machine));
}

#[test]
fn initial_entry_and_drop_follow_region_order() {
    let log = Rc::default();
    let sm = StateMachine::new(Coordinator(Rc::clone(&log)));
    assert_eq!(log.take(), ["Idle Offline", "Idle Paused Offline"]);
    drop(sm);
    assert_eq!(log.take(), ["Idle Paused Offline", "Idle Offline"]);
}

#[test]
fn callbacks_see_the_active_states_at_each_step() {
    let log = Rc::default();
    let mut sm = StateMachine::new(Coordinator(Rc::clone(&log)));
    log.take();

    assert_eq!(sm.process_event(StartSession), Outcome::Handled);
    assert!(sm.is_flag_set::<coordinator::Enabled>());
    assert_eq!(
        log.take(),
        [
            "Idle Paused Offline",          // Idle exit
            "Paused Offline",               // StartSession action; Paused still sets Offline
            "Session Paused Offline",       // Session entry, before Ready
            "Session Ready Paused Offline", // internal action in the second region
            "Session Ready Paused Offline", // Paused exit
            "Session Ready",                // anonymous action before Enabled entry
        ]
    );

    assert_eq!(sm.process_event(Work), Outcome::Handled);
    assert!(sm.is_flag_set::<coordinator::Enabled>());
    assert_eq!(log.take(), ["Session Enabled"]);

    assert_eq!(sm.process_event(EndSession), Outcome::Handled);
    assert!(sm.is_flag_set::<coordinator::Paused>());
    assert!(!sm.is_flag_set::<coordinator::SessionActive>());
    assert_eq!(
        log.take(),
        [
            "Session Busy Enabled", // Busy exit
            "Session Enabled",      // Session exit
            "Enabled",              // EndSession action
            "Idle Enabled Offline", // Idle entry
            "Idle Paused Offline",  // anonymous transition back to Paused
        ]
    );
}
