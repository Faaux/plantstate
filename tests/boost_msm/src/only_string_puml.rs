//! OnlyStringPuml.cpp

use std::cell::Cell;

use plantstate::{Outcome, StateMachine};

use crate::player::DiskType;
use crate::support::*;
use only_string_puml::{CDLoaded, InEmpty, InOpen, InPaused, InPlaying, InStopped};

plantstate::include_machine!(OnlyStringPuml);

struct play;
struct end_pause;
struct stop_;
struct pause_;
struct open_close_;
struct cd_detected {
    disk_type: DiskType,
}

#[derive(Default)]
struct OnlyStringPuml {
    entry: u32,
    exit: u32,
    start_playback: u32,
    can_close_drawer: Cell<u32>,
    test_fct: u32,
}

fail_on_unhandled!(OnlyStringPuml);
empty_actions!(
    open_drawer,
    close_drawer,
    stop_playback,
    pause_playback,
    resume_playback2,
    stop_and_open,
);

fn TestFct(player: &mut OnlyStringPuml, _: &play, _: &mut OnlyStringPumlQueue) {
    player.test_fct += 1;
}

fn start_playback(player: &mut OnlyStringPuml, _: &play, _: &mut OnlyStringPumlQueue) {
    player.start_playback += 1;
}

fn store_cd_info2(_: &mut OnlyStringPuml, _: &cd_detected, queue: &mut OnlyStringPumlQueue) {
    queue.post(play);
}

fn increment_entry(
    player: &mut OnlyStringPuml,
    _: &OnlyStringPumlEvent,
    _: &mut OnlyStringPumlQueue,
) {
    player.entry += 1;
}

fn increment_exit(
    player: &mut OnlyStringPuml,
    _: &OnlyStringPumlEvent,
    _: &mut OnlyStringPumlQueue,
) {
    player.exit += 1;
}

fn DummyGuard(_: &OnlyStringPuml, _: &play) -> bool {
    true
}

fn always_true<E>(_: &OnlyStringPuml, _: &E) -> bool {
    true
}

fn good_disk_format(_: &OnlyStringPuml, event: &cd_detected) -> bool {
    event.disk_type == DiskType::Cd
}

fn can_close_drawer(player: &OnlyStringPuml, _: &open_close_) -> bool {
    player.can_close_drawer.update(|count| count + 1);
    true
}

#[test]
fn only_string_puml_test() {
    let mut p = StateMachine::new(OnlyStringPuml::default());

    p.process_event(open_close_);
    assert!(p.is_flag_set::<InOpen>());
    assert!(!p.is_flag_set::<CDLoaded>());

    p.process_event(open_close_);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.can_close_drawer.get(), 1);

    let outcome = p.process_event(cd_detected {
        disk_type: DiskType::Dvd,
    });
    assert_eq!(outcome, Outcome::GuardRejected);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.entry, 0);
    assert_eq!(p.exit, 0);

    // the action posts `play`
    p.process_event(cd_detected {
        disk_type: DiskType::Cd,
    });
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.start_playback, 1);
    assert_eq!(p.test_fct, 1);
    assert!(p.is_flag_set::<CDLoaded>());
    assert_eq!(p.entry, 1);
    assert_eq!(p.exit, 0);

    p.process_event(pause_);
    assert!(p.is_flag_set::<InPaused>());
    assert!(p.is_flag_set::<CDLoaded>());
    assert_eq!(p.entry, 1);
    assert_eq!(p.exit, 1);

    // go back to Playing
    p.process_event(end_pause);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.entry, 2);
    assert_eq!(p.exit, 1);

    p.process_event(pause_);
    assert!(p.is_flag_set::<InPaused>());
    assert_eq!(p.entry, 2);
    assert_eq!(p.exit, 2);

    p.process_event(stop_);
    assert!(p.is_flag_set::<InStopped>());
    assert!(p.is_flag_set::<CDLoaded>());

    p.process_event(stop_);
    assert!(p.is_flag_set::<InStopped>());
}
