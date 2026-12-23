//! SimpleInternal.cpp

use std::cell::Cell;

use plantstate::Outcome;

use crate::player::{
    CD, CdDetected, DVD, EndPause, OpenClose, Pause, Play, Stop, good_disk_format,
};
use crate::support::{count_states, empty_actions, fail_on_unhandled};
use simple_internal::flags::{InEmpty, InOpen, InPaused, InPlaying, InStopped};

plantstate::include_machine!(SimpleInternal);

struct InternalEvent;
struct ToIgnore;

#[derive(Default)]
struct SimpleInternal {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: Cell<u32>,
    internal_action: u32,
    internal_guard: Cell<u32>,
}

fail_on_unhandled!(SimpleInternal, simple_internal);
count_states!(SimpleInternal: empty, open, stopped, playing, paused);
empty_actions!(
    open_drawer,
    store_cd_info,
    stop_playback,
    pause_playback,
    resume_playback,
    stop_and_open,
);

fn start_playback(player: &mut SimpleInternal, _: &Play) {
    player.start_playback += 1;
}

fn can_close_drawer(player: &SimpleInternal, _: &OpenClose) -> bool {
    player.can_close_drawer.update(|count| count + 1);
    true
}

fn internal_action(player: &mut SimpleInternal, _: &InternalEvent) {
    player.internal_action += 1;
}

fn internal_guard(player: &SimpleInternal, _: &CdDetected) -> bool {
    player.internal_guard.update(|count| count + 1);
    false
}

fn internal_guard2(player: &SimpleInternal, _: &InternalEvent) -> bool {
    player.internal_guard.update(|count| count + 1);
    true
}

#[test]
fn simple_internal_test() {
    let mut p = simple_internal::Machine::new(SimpleInternal::default());
    assert_eq!(p.entered.empty, 1);

    // internal events
    p.process_event(ToIgnore);
    p.process_event(InternalEvent);
    assert_eq!(p.internal_action, 1);
    assert_eq!(p.internal_guard.get(), 1);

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
