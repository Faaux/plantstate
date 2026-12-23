//! TestDeferIn2Regions.cpp

use plantstate::Hooks;

use crate::support::count_states;
use defer_in_two_regions::flags::{InState12, InState13, InState21};

plantstate::include_machine!(DeferInTwoRegions);

struct Event1;
struct Event2;
struct Event3;
struct EventD;

#[derive(Default)]
struct DeferInTwoRegions {
    entered: StateCounters,
    exited: StateCounters,
    unhandled_event_d: u32,
}

impl Hooks<defer_in_two_regions::Root> for DeferInTwoRegions {
    fn on_unhandled(
        &mut self,
        event: &defer_in_two_regions::Event,
        _: &mut defer_in_two_regions::CallbackContext<'_>,
    ) {
        match event {
            defer_in_two_regions::Event::EventD(_) => self.unhandled_event_d += 1,
            _ => panic!("unhandled event"),
        }
    }
}

count_states!(DeferInTwoRegions: state11, state12, state13, state21, state22);

#[test]
fn test_defer_in_2_regions() {
    let mut p = defer_in_two_regions::Machine::new(DeferInTwoRegions::default());

    p.process_event(Event1);
    assert!(p.is_flag_set::<InState12>());
    assert!(p.is_flag_set::<InState21>());
    assert_eq!(p.exited.state11, 1);
    assert_eq!(p.entered.state11, 1);
    assert_eq!(p.entered.state12, 1);

    // deferred
    p.process_event(EventD);
    assert!(p.is_flag_set::<InState12>());
    assert!(p.is_flag_set::<InState21>());
    assert_eq!(p.exited.state11, 1);
    assert_eq!(p.entered.state11, 1);
    assert_eq!(p.entered.state12, 1);
    assert_eq!(p.exited.state12, 0);
    assert_eq!(p.exited.state21, 0);
    assert_eq!(p.entered.state21, 1);
    assert_eq!(p.exited.state22, 0);
    assert_eq!(p.entered.state22, 0);

    // The second region handles `EventD`, the first one defers it again.
    p.process_event(Event3);
    assert!(p.is_flag_set::<InState12>());
    assert!(p.is_flag_set::<InState21>());
    assert_eq!(p.exited.state21, 1);
    assert_eq!(p.entered.state21, 2);
    assert_eq!(p.exited.state22, 1);
    assert_eq!(p.entered.state22, 1);
    assert_eq!(p.unhandled_event_d, 0);

    // Boost checks that there is one deferred event and clears the queue before it goes on. Here, nobody is
    // left who handles or defers the event, so it has to be reported once.
    p.process_event(Event2);
    assert!(p.is_flag_set::<InState13>());
    assert!(p.is_flag_set::<InState21>());
    assert_eq!(p.exited.state21, 1);
    assert_eq!(p.entered.state21, 2);
    assert_eq!(p.exited.state22, 1);
    assert_eq!(p.entered.state22, 1);
    assert_eq!(p.unhandled_event_d, 1);
}
