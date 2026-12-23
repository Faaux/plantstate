//! CompositeEuml.cpp

use plantstate::Outcome;

use crate::player::{
    CD, CdDetected, DVD, DiskType, EndPause, NextSong, OpenClose, Pause, Play, PreviousSong, Stop,
    good_disk_format,
};
use crate::support::{count_states, fail_on_unhandled};
use composite_euml::flags::{
    InEmpty, InOpen, InPaused, InPlaying, InRegion2State1, InSong1, InSong2, InSong3, InStopped,
};

plantstate::include_machine!(CompositeEuml);

struct Region2Event;

#[derive(Default)]
struct CompositeEuml {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: u32,
    test_fct: u32,
    start_next_song: u32,
    start_prev_song_guard: u32,
}

fail_on_unhandled!(CompositeEuml, composite_euml);
count_states!(
    CompositeEuml: empty, open, stopped, playing, paused, song1, song2, song3, region2_state1,
    region2_state2,
);

fn start_playback(player: &mut CompositeEuml, _: &Play) {
    player.start_playback += 1;
}

fn test_fct(player: &mut CompositeEuml, _: &Play) {
    player.test_fct += 1;
}

/// An action, despite its name.
fn can_close_drawer(player: &mut CompositeEuml, _: &OpenClose) {
    player.can_close_drawer += 1;
}

fn process_play(
    _: &mut CompositeEuml,
    _: &CdDetected,
    cb: &mut composite_euml::CallbackContext<'_>,
) {
    cb.post(Play);
}

fn is_cd(_: &CompositeEuml, event: &CdDetected) -> bool {
    event.disk_type == DiskType::Cd
}

fn start_next_song(player: &mut CompositeEuml, _: &NextSong) {
    player.start_next_song += 1;
}

/// An action, despite its name.
fn start_prev_song_guard(player: &mut CompositeEuml, _: &PreviousSong) {
    player.start_prev_song_guard += 1;
}

fn always_true(_: &CompositeEuml, _: &PreviousSong) -> bool {
    true
}

#[test]
fn composite_euml_test() {
    let mut p = composite_euml::Machine::new(CompositeEuml::default());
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
    assert!(p.is_flag_set::<InSong1>()); // not checked in Boost

    p.process_event(NextSong);
    assert!(p.is_flag_set::<InPlaying>());
    assert!(p.is_flag_set::<InSong2>());
    assert!(p.is_flag_set::<InRegion2State1>());
    assert_eq!(p.entered.region2_state1, 1);
    assert_eq!(p.entered.song2, 1);
    assert_eq!(p.exited.song1, 1);
    assert_eq!(p.start_next_song, 0);

    p.process_event(NextSong);
    assert!(p.is_flag_set::<InPlaying>());
    assert!(p.is_flag_set::<InSong3>());
    assert_eq!(p.entered.song3, 1);
    assert_eq!(p.exited.song2, 1);
    assert_eq!(p.start_next_song, 1);

    p.process_event(PreviousSong);
    assert!(p.is_flag_set::<InPlaying>());
    assert!(p.is_flag_set::<InSong2>());
    assert_eq!(p.entered.song2, 2);
    assert_eq!(p.exited.song3, 1);
    assert_eq!(p.start_prev_song_guard, 1);
    assert_eq!(p.entered.region2_state2, 0);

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
