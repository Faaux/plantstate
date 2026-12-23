//! Backmp11Deferred.cpp

use std::mem::take;

use plantstate::Outcome;

use crate::support::fail_on_unhandled;

plantstate::include_machine!(ConditionallyDeferred);
plantstate::include_machine!(DeferInSubstate);
plantstate::include_machine!(DeferOnTwoLevels);
plantstate::include_machine!(ActionDeferred);

struct Event1 {
    id: usize,
}
struct Event2;
struct Event3 {
    marked_for_deferral: bool,
    id: usize,
}
struct FromDeferAllToDeferEvent1;
struct FromDeferEvent1ToHandleNone;
struct FromLowerMachineToHandleAll;
struct FromLowerMachineToDeferEvent1;
struct FromDeferEvent1ToHandleAll;

#[derive(Default)]
struct ConditionallyDeferred {
    log: Log,
}
#[derive(Default)]
struct DeferInSubstate {
    log: Log,
}
#[derive(Default)]
struct DeferOnTwoLevels {
    log: Log,
}
#[derive(Default)]
struct ActionDeferred {
    log: Log,
}

fail_on_unhandled!(ConditionallyDeferred, conditionally_deferred);
fail_on_unhandled!(DeferInSubstate, defer_in_substate);
fail_on_unhandled!(DeferOnTwoLevels, defer_on_two_levels);
fail_on_unhandled!(ActionDeferred, action_deferred);

/// What `action` was called with, shared by all state machines.
#[derive(Default)]
struct Log {
    event1_ids: Vec<usize>,
    event2_calls: u32,
    event3_ids: Vec<usize>,
}

impl AsMut<Log> for ConditionallyDeferred {
    fn as_mut(&mut self) -> &mut Log {
        &mut self.log
    }
}
impl AsMut<Log> for DeferInSubstate {
    fn as_mut(&mut self) -> &mut Log {
        &mut self.log
    }
}
impl AsMut<Log> for DeferOnTwoLevels {
    fn as_mut(&mut self) -> &mut Log {
        &mut self.log
    }
}
impl AsMut<Log> for ActionDeferred {
    fn as_mut(&mut self) -> &mut Log {
        &mut self.log
    }
}

trait Record {
    fn record(&self, log: &mut Log);
}
impl Record for Event1 {
    fn record(&self, log: &mut Log) {
        log.event1_ids.push(self.id);
    }
}
impl Record for Event2 {
    fn record(&self, log: &mut Log) {
        log.event2_calls += 1;
    }
}
impl Record for Event3 {
    fn record(&self, log: &mut Log) {
        log.event3_ids.push(self.id);
    }
}

fn action<C: AsMut<Log>, E: Record>(context: &mut C, event: &E) {
    event.record(context.as_mut());
}

fn is_marked_for_deferral(_: &ConditionallyDeferred, event: &Event3) -> bool {
    event.marked_for_deferral
}

/// The part of `property_deferred` which does not depend on the other regions.
#[test]
fn property_deferred() {
    let mut fsm = conditionally_deferred::Machine::new(ConditionallyDeferred::default());

    // The event gets conditionally deferred.
    let outcome = fsm.process_event(Event3 {
        marked_for_deferral: true,
        id: 1,
    });
    assert_eq!(outcome, Outcome::Deferred);
    assert_eq!(fsm.log.event3_ids, []);

    // The previous event stays conditionally deferred, the new event gets consumed.
    let outcome = fsm.process_event(Event3 {
        marked_for_deferral: false,
        id: 2,
    });
    assert_eq!(outcome, Outcome::Handled);
    assert_eq!(fsm.log.event3_ids, [2]);
}

#[test]
fn hierarchical_deferral_subsubstate() {
    let mut fsm = defer_in_substate::Machine::new(DeferInSubstate::default());

    assert_eq!(fsm.process_event(Event1 { id: 0 }), Outcome::Deferred);
    assert_eq!(fsm.log.event1_ids, []);

    fsm.process_event(FromLowerMachineToHandleAll);
    assert_eq!(fsm.log.event1_ids, [0]);
}

#[test]
fn hierarchical_deferral_fsm_parameter() {
    let mut fsm = defer_on_two_levels::Machine::new(DeferOnTwoLevels::default());

    assert_eq!(fsm.process_event(Event1 { id: 0 }), Outcome::Deferred);
    assert_eq!(fsm.log.event1_ids, []);

    // deferred again, now by the outer state
    fsm.process_event(FromLowerMachineToDeferEvent1);
    assert_eq!(fsm.log.event1_ids, []);

    assert_eq!(fsm.process_event(Event1 { id: 1 }), Outcome::Deferred);
    assert_eq!(fsm.log.event1_ids, []);

    fsm.process_event(FromDeferEvent1ToHandleAll);
    assert_eq!(fsm.log.event1_ids, [0, 1]);
}

#[test]
fn action_deferred() {
    let mut fsm = action_deferred::Machine::new(ActionDeferred::default());

    // One region handles the event while the other one defers it, so it is retried right away. Boost expects
    // only one action here and for `Event2`, as `backmp11` waits for the next event. The older back-ends do
    // the same as `plantstate`, see `orthogonal_deferred4`.
    fsm.process_event(Event1 { id: 0 });
    assert_eq!(take(&mut fsm.log.event1_ids).len(), 2);

    // `Event1` is handled once more.
    fsm.process_event(Event2);
    assert_eq!(take(&mut fsm.log.event1_ids).len(), 1);
    assert_eq!(take(&mut fsm.log.event2_calls), 2);

    // `Event2` is no longer deferred, `Event1` still is. Both are handled once more, and `Event1` once
    // again after `Event2`, as the retries start over then. Boost expects one call for each.
    fsm.process_event(FromDeferAllToDeferEvent1);
    assert_eq!(take(&mut fsm.log.event1_ids).len(), 2);
    assert_eq!(take(&mut fsm.log.event2_calls), 1);

    // `Event1` is no longer deferred either and handled one last time.
    fsm.process_event(FromDeferEvent1ToHandleNone);
    assert_eq!(take(&mut fsm.log.event1_ids).len(), 1);
}
