//! SimpleInternalFunctors.cpp, SimpleInternalWithPuml.cpp and SimpleInternalEuml.cpp

use std::cell::Cell;

use plantstate::Outcome;

use crate::player::{
    CD, CdDetected, DVD, EndPause, OpenClose, Pause, Play, Stop, good_disk_format,
};
use crate::support::{count_states, empty_actions, fail_on_unhandled};
use simple_internal_functors::flags::{InEmpty, InOpen, InPaused, InPlaying, InStopped};

plantstate::include_machine!(SimpleInternalFunctors);

struct InternalEvent;
struct ToIgnore;

#[derive(Default)]
struct SimpleInternalFunctors {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: Cell<u32>,
    internal_action: u32,
    internal_guard: Cell<u32>,
    empty_internal_action: u32,
    empty_internal_guard: Cell<u32>,
}

fail_on_unhandled!(SimpleInternalFunctors, simple_internal_functors);
count_states!(SimpleInternalFunctors: empty, open, stopped, playing, paused);
empty_actions!(
    open_drawer,
    store_cd_info,
    stop_playback,
    pause_playback,
    resume_playback,
    stop_and_open,
);

fn start_playback(player: &mut SimpleInternalFunctors, _: &Play) {
    player.start_playback += 1;
}

fn can_close_drawer(player: &SimpleInternalFunctors, _: &OpenClose) -> bool {
    player.can_close_drawer.update(|count| count + 1);
    true
}

fn internal_action(player: &mut SimpleInternalFunctors, _: &InternalEvent) {
    player.internal_action += 1;
}

fn internal_action_fct(player: &mut SimpleInternalFunctors, _: &InternalEvent) {
    player.empty_internal_action += 1;
}

fn internal_guard_fct(player: &SimpleInternalFunctors, _: &InternalEvent) -> bool {
    player.empty_internal_guard.update(|count| count + 1);
    false
}

fn internal_guard(player: &SimpleInternalFunctors, _: &CdDetected) -> bool {
    player.internal_guard.update(|count| count + 1);
    false
}

fn internal_guard2(player: &SimpleInternalFunctors, _: &InternalEvent) -> bool {
    player.internal_guard.update(|count| count + 1);
    true
}

#[test]
fn simple_internal_functors_test() {
    let mut p = simple_internal_functors::Machine::new(SimpleInternalFunctors::default());
    assert_eq!(p.entered.empty, 1);

    // internal events
    p.process_event(ToIgnore);
    p.process_event(InternalEvent);
    assert_eq!(p.internal_action, 1);
    assert_eq!(p.internal_guard.get(), 1);
    assert_eq!(p.empty_internal_action, 0);
    assert_eq!(p.empty_internal_guard.get(), 1);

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
    assert_eq!(p.internal_guard.get(), 2);

    p.process_event(CD);
    assert!(p.is_flag_set::<InStopped>());
    assert_eq!(p.exited.empty, 2);
    assert_eq!(p.entered.stopped, 1);
    assert_eq!(p.internal_guard.get(), 3);

    p.process_event(Play);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.stopped, 1);
    assert_eq!(p.entered.playing, 1);
    assert_eq!(p.start_playback, 1);

    p.process_event(Pause);
    assert!(p.is_flag_set::<InPaused>());
    assert_eq!(p.exited.playing, 1);
    assert_eq!(p.entered.paused, 1);

    // go back to Playing
    p.process_event(EndPause);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.paused, 1);
    assert_eq!(p.entered.playing, 2);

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
