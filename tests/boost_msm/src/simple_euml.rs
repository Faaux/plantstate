//! SimpleEuml.cpp and SimpleEuml2.cpp

use plantstate::{Outcome, StateMachine};

use crate::player::*;
use crate::support::*;
use simple_euml::{InEmpty, InOpen, InPaused, InPlaying, InStopped};

plantstate::include_machine!(SimpleEuml);

#[derive(Default)]
struct SimpleEuml {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: u32,
    test_fct: u32,
}

fail_on_unhandled!(SimpleEuml);
count_states!(SimpleEuml: empty, open, stopped, playing, paused);

fn start_playback(player: &mut SimpleEuml, _: &Play, _: &mut SimpleEumlQueue) {
    player.start_playback += 1;
}

fn test_fct(player: &mut SimpleEuml, _: &Play, _: &mut SimpleEumlQueue) {
    player.test_fct += 1;
}

/// An action, despite its name.
fn can_close_drawer(player: &mut SimpleEuml, _: &OpenClose, _: &mut SimpleEumlQueue) {
    player.can_close_drawer += 1;
}

fn process_play(_: &mut SimpleEuml, _: &CdDetected, queue: &mut SimpleEumlQueue) {
    queue.post(Play);
}

fn is_cd(_: &SimpleEuml, event: &CdDetected) -> bool {
    event.disk_type == DiskType::Cd
}

#[test]
fn simple_euml_test() {
    let mut p = StateMachine::new(SimpleEuml::default());
    assert_eq!(p.entered.empty, 1);

    p.process_event(OpenClose);
    assert!(p.is_flag_set::<InOpen>());
    assert_eq!(p.exited.empty, 1);
    assert_eq!(p.entered.open, 1);

    p.process_event(OpenClose);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.exited.open, 1);
    assert_eq!(p.entered.empty, 2);
    assert_eq!(p.can_close_drawer, 1);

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
