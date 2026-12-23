//! CompositeMachine.cpp and Back11CompositeMachine.cpp

use std::cell::Cell;

use crate::player::{
    CD, CdDetected, EndPause, NextSong, OpenClose, Pause, Play, PreviousSong, Stop,
};
use crate::support::{count_states, empty_actions, fail_on_unhandled};
use composite_machine::flags::{
    InEmpty, InOpen, InPaused, InPlaying, InSong1, InSong2, InSong3, InStopped,
};

plantstate::include_machine!(CompositeMachine);

#[derive(Default)]
struct CompositeMachine {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: Cell<u32>,
    start_next_song: u32,
    start_prev_song_guard: Cell<u32>,
    /// `test_upper` in Back11CompositeMachine.cpp
    action_next_song: u32,
}

fail_on_unhandled!(CompositeMachine, composite_machine);
count_states!(CompositeMachine: empty, open, stopped, playing, paused, song1, song2, song3);
empty_actions!(
    open_drawer,
    store_cd_info,
    stop_playback,
    pause_playback,
    resume_playback,
    stop_and_open,
    start_prev_song,
);

fn start_playback(player: &mut CompositeMachine, _: &Play) {
    player.start_playback += 1;
}

fn can_close_drawer(player: &CompositeMachine, _: &OpenClose) -> bool {
    player.can_close_drawer.update(|count| count + 1);
    true
}

fn start_next_song(player: &mut CompositeMachine, _: &NextSong) {
    player.start_next_song += 1;
}

fn action_next_song(player: &mut CompositeMachine, _: &NextSong) {
    player.action_next_song += 1;
}

fn start_prev_song_guard(player: &CompositeMachine, _: &PreviousSong) -> bool {
    player.start_prev_song_guard.update(|count| count + 1);
    true
}

#[test]
fn composite_machine_test() {
    let mut p = composite_machine::Machine::new(CompositeMachine::default());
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

    p.process_event(CD);
    assert!(p.is_flag_set::<InStopped>());
    assert_eq!(p.exited.empty, 2);
    assert_eq!(p.entered.stopped, 1);

    p.process_event(Play);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.stopped, 1);
    assert_eq!(p.entered.playing, 1);
    assert_eq!(p.start_playback, 1);
    assert!(p.is_flag_set::<InSong1>());
    assert_eq!(p.entered.song1, 1);

    p.process_event(NextSong);
    assert!(p.is_flag_set::<InPlaying>());
    assert!(p.is_flag_set::<InSong2>());
    assert_eq!(p.entered.song2, 1);
    assert_eq!(p.exited.song1, 1);
    assert_eq!(p.start_next_song, 0);
    assert_eq!(p.action_next_song, 1);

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
    assert_eq!(p.start_prev_song_guard.get(), 1);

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
