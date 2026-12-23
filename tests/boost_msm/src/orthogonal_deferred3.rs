//! OrthogonalDeferred3.cpp and Back11OrthogonalDeferred3WithPuml.cpp

use std::cell::Cell;

use plantstate::Outcome;

use crate::player::{
    CD, CdDetected, EndPause, NextSong, OpenClose, Pause, Play, PreviousSong, Stop,
};
use crate::support::{count_states, empty_actions, fail_on_unhandled};
use orthogonal_deferred3::flags::{
    CDLoaded, FirstSongPlaying, InAllOk, InEmpty, InErrorMode, InErrorTerminate, InOpen, InPaused,
    InPlaying, InSong1, InSong2, InSong3, InStopped, PlayingPaused,
};

plantstate::include_machine!(OrthogonalDeferred3);

struct ErrorFound;
struct EndError;
struct DoTerminate;

#[derive(Default)]
struct OrthogonalDeferred3 {
    entered: StateCounters,
    exited: StateCounters,
    start_playback: u32,
    can_close_drawer: Cell<u32>,
    start_next_song: u32,
    start_prev_song_guard: Cell<u32>,
}

fail_on_unhandled!(OrthogonalDeferred3, orthogonal_deferred3);
count_states!(
    OrthogonalDeferred3: empty, open, stopped, playing, paused, song1, song2, song3, all_ok,
    error_mode, error_terminate,
);
empty_actions!(
    open_drawer,
    store_cd_info,
    stop_playback,
    pause_playback,
    resume_playback,
    stop_and_open,
    start_prev_song,
    report_error,
    report_end_error,
);

fn start_playback(player: &mut OrthogonalDeferred3, _: &Play) {
    player.start_playback += 1;
}

fn can_close_drawer(player: &OrthogonalDeferred3, _: &OpenClose) -> bool {
    player.can_close_drawer.update(|count| count + 1);
    true
}

fn start_next_song(player: &mut OrthogonalDeferred3, _: &NextSong) {
    player.start_next_song += 1;
}

fn start_prev_song_guard(player: &OrthogonalDeferred3, _: &PreviousSong) -> bool {
    player.start_prev_song_guard.update(|count| count + 1);
    true
}

fn is_play_event(_: &OrthogonalDeferred3, event: &orthogonal_deferred3::Event) -> bool {
    matches!(event, orthogonal_deferred3::Event::Play(_))
}

#[test]
fn orthogonal_deferred3_test() {
    let mut p = orthogonal_deferred3::Machine::new(OrthogonalDeferred3::default());

    // Deferred in Empty and Open, will only be handled after `CdDetected`.
    assert_eq!(p.process_event(Play), Outcome::Deferred);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.exited.open, 0);
    assert_eq!(p.entered.playing, 0);
    assert_eq!(p.entered.empty, 1);
    assert!(!p.is_flag_set::<CDLoaded>());

    p.process_event(OpenClose);
    assert!(p.is_flag_set::<InOpen>());
    assert_eq!(p.exited.empty, 1);
    assert_eq!(p.entered.open, 1);

    p.process_event(OpenClose);
    assert!(p.is_flag_set::<InEmpty>());
    assert_eq!(p.exited.open, 1);
    assert_eq!(p.entered.empty, 2);
    assert_eq!(p.can_close_drawer.get(), 1);

    // This also handles the deferred event.
    p.process_event(CD);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.empty, 2);
    assert_eq!(p.entered.stopped, 1);
    assert_eq!(p.exited.stopped, 1);
    assert_eq!(p.entered.playing, 1);
    assert_eq!(p.start_playback, 1);
    assert!(p.is_flag_set::<InSong1>());
    assert_eq!(p.entered.song1, 1);
    assert!(p.is_flag_set::<PlayingPaused>());
    assert!(p.is_flag_set::<FirstSongPlaying>());

    p.process_event(NextSong);
    assert!(p.is_flag_set::<InPlaying>());
    assert!(p.is_flag_set::<InSong2>());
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
    assert_eq!(p.start_prev_song_guard.get(), 1);
    assert!(p.is_flag_set::<PlayingPaused>());
    assert!(!p.is_flag_set::<FirstSongPlaying>());

    p.process_event(Pause);
    assert!(p.is_flag_set::<InPaused>());
    assert_eq!(p.exited.playing, 1);
    assert_eq!(p.entered.paused, 1);
    assert!(p.is_flag_set::<PlayingPaused>());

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
    assert!(!p.is_flag_set::<PlayingPaused>());
    assert!(p.is_flag_set::<CDLoaded>());

    p.process_event(Stop);
    assert!(p.is_flag_set::<InStopped>());
    assert_eq!(p.exited.stopped, 2);
    assert_eq!(p.entered.stopped, 3);

    // `ErrorMode` and `ErrorTerminate` block all other events in Boost. `plantstate` has no such
    // states, so the events which have to be blocked are missing here.
    assert!(p.is_flag_set::<InAllOk>());
    p.process_event(ErrorFound);
    assert!(p.is_flag_set::<InErrorMode>());
    assert_eq!(p.exited.all_ok, 1);
    assert_eq!(p.entered.error_mode, 1);

    p.process_event(EndError);
    assert!(p.is_flag_set::<InAllOk>());
    assert_eq!(p.exited.error_mode, 1);
    assert_eq!(p.entered.all_ok, 2);

    p.process_event(Play);
    assert!(p.is_flag_set::<InPlaying>());
    assert_eq!(p.exited.stopped, 3);
    assert_eq!(p.entered.playing, 3);

    assert!(p.is_flag_set::<InAllOk>());
    p.process_event(DoTerminate);
    assert!(p.is_flag_set::<InErrorTerminate>());
    assert_eq!(p.exited.all_ok, 2);
    assert_eq!(p.entered.error_terminate, 1);
}
