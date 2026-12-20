//! SimpleWithFunctors.cpp and SimpleWithPuml.cpp

use std::cell::Cell;

use plantstate::{Outcome, StateMachine};

use crate::player::{CD, CdDetected, DVD, OpenClose, Pause, Stop, good_disk_format};
use crate::support::*;
use simple_with_functors::{InEmpty, InOpen, InPaused, InPlaying, InStopped};

plantstate::include_machine!(SimpleWithFunctors);

/// The actions change these events. They only get a reference, which is a `const_cast` in Boost.
#[derive(Default)]
struct Play {
    counter: Cell<u32>,
}
#[derive(Default)]
struct EndPause {
    counter: Cell<u32>,
}

#[derive(Default)]
struct SimpleWithFunctors {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: Cell<u32>,
    test_fct: u32,
    /// The counter of the event which led to `Playing`.
    event_counter: u32,
}

fail_on_unhandled!(SimpleWithFunctors);
count_states!(SimpleWithFunctors: empty, open, stopped, playing, paused);
empty_actions!(
    open_drawer,
    close_drawer,
    stop_playback,
    pause_playback,
    stop_and_open,
);

fn test_fct(player: &mut SimpleWithFunctors, event: &Play, _: &mut SimpleWithFunctorsQueue) {
    event.counter.update(|count| count + 1);
    player.test_fct += 1;
}

fn start_playback(player: &mut SimpleWithFunctors, _: &Play, _: &mut SimpleWithFunctorsQueue) {
    player.start_playback += 1;
}

fn store_cd_info(_: &mut SimpleWithFunctors, _: &CdDetected, queue: &mut SimpleWithFunctorsQueue) {
    queue.post(Play::default());
}

fn resume_playback(_: &mut SimpleWithFunctors, event: &EndPause, _: &mut SimpleWithFunctorsQueue) {
    event.counter.update(|count| count + 1);
}

fn store_event_counter(
    player: &mut SimpleWithFunctors,
    event: &SimpleWithFunctorsEvent,
    _: &mut SimpleWithFunctorsQueue,
) {
    player.event_counter = match event {
        SimpleWithFunctorsEvent::Play(play) => play.counter.get(),
        SimpleWithFunctorsEvent::EndPause(end_pause) => end_pause.counter.get(),
        _ => panic!("no other event leads to `Playing`"),
    };
}

fn dummy_guard(_: &SimpleWithFunctors, _: &Play) -> bool {
    true
}

fn always_true(_: &SimpleWithFunctors, _: &CdDetected) -> bool {
    true
}

fn can_close_drawer(player: &SimpleWithFunctors, _: &OpenClose) -> bool {
    player.can_close_drawer.update(|count| count + 1);
    true
}

#[test]
fn simple_with_functors_test() {
    let mut p = StateMachine::new(SimpleWithFunctors::default());
    assert_eq!(p.entered.empty, 1);

    p.process_event(OpenClose);
    assert!(p.is_flag_set::<InOpen>());
    assert_eq!(p.exited.empty, 1);
    assert_eq!(p.entered.open, 1);

    p.process_event(OpenClose);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.exited.open, 1);
    assert_eq!(p.entered.empty, 2);
    assert_eq!(p.can_close_drawer.get(), 1);

    assert_eq!(p.process_event(DVD), Outcome::GuardRejected);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.exited.open, 1);
    assert_eq!(p.entered.empty, 2);

    // the action posts `Play`
    p.process_event(CD);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.empty, 2);
    assert_eq!(p.entered.stopped, 1);
    assert_eq!(p.exited.stopped, 1);
    assert_eq!(p.entered.playing, 1);
    assert_eq!(p.start_playback, 1);
    assert_eq!(p.test_fct, 1);

    p.process_event(Pause);
    assert!(p.is_flag_set::<InPaused>());
    assert_eq!(p.exited.playing, 1);
    assert_eq!(p.entered.paused, 1);

    // go back to Playing
    p.event_counter = 0; // not in Boost, where it is already 1 here
    p.process_event(EndPause::default());
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.paused, 1);
    assert_eq!(p.entered.playing, 2);
    assert_eq!(p.event_counter, 1);

    p.process_event(Pause);
    assert!(p.is_flag_set::<InPaused>());
    assert_eq!(p.exited.playing, 2);
    assert_eq!(p.entered.paused, 2);

    p.process_event(Stop);
    assert!(p.is_flag_set::<InStopped>());
    assert_eq!(p.exited.paused, 2);
    assert_eq!(p.entered.stopped, 2);

    p.process_event(Stop);
    assert!(p.is_flag_set::<InStopped>());
    assert_eq!(p.exited.stopped, 2);
    assert_eq!(p.entered.stopped, 3);
}
