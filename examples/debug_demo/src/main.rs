//! Example for `plantstate`, the diagram is in `machines/player.puml`.

use plantstate::{Hooks, Outcome, StateMachine};

// Brings in `PlayerEvent`, `PlayerQueue`, `PlayerMachine` and `mod player`.
plantstate::include_machine!(Player);

// --- Context -------------------------------------------------------------------------------------

struct Player {
    disc: Option<String>,
    skipped: u32,
    demo: bool,
}

impl Hooks for Player {
    fn on_unhandled(&mut self, _event: &PlayerEvent, _queue: &mut PlayerQueue) {
        eprintln!("unhandled event");
    }
}

// --- Events --------------------------------------------------------------------------------------

struct Play;
struct Stop;
struct Pause;
struct Mute;
struct Next {
    count: u32,
}
struct Fault {
    code: i32,
}

// --- Guards --------------------------------------------------------------------------------------

fn has_disc(player: &Player, _event: &Play) -> bool {
    player.disc.is_some()
}

fn is_demo(player: &Player, _event: &Play) -> bool {
    player.demo
}

// --- Actions -------------------------------------------------------------------------------------

fn start_motor(_player: &mut Player, _event: &Play, _queue: &mut PlayerQueue) {}

fn stop_motor(_player: &mut Player, _event: &Stop, _queue: &mut PlayerQueue) {}

mod actions {
    use super::*;

    pub fn skip(player: &mut Player, event: &Next, _queue: &mut PlayerQueue) {
        player.skipped += event.count;
    }

    pub fn stop_player(_player: &mut Player, event: &Fault, queue: &mut PlayerQueue) {
        eprintln!("fault {}", event.code);
        queue.post(Stop);
    }

    // Works with any event.
    pub fn log<E>(_player: &mut Player, _event: &E, _queue: &mut PlayerQueue) {}
}

// --- Entry and exit ------------------------------------------------------------------------------

fn dim_display(_player: &mut Player, event: &PlayerEvent, _queue: &mut PlayerQueue) {
    if let PlayerEvent::Pause(_) = event {
        println!("paused by the user");
    }
}

fn light_display(_player: &mut Player, _event: &PlayerEvent, _queue: &mut PlayerQueue) {}

// --- Usage ---------------------------------------------------------------------------------------

fn main() {
    let mut player = StateMachine::new(Player {
        disc: None,
        skipped: 0,
        demo: false,
    });
    assert_eq!(player.process_event(Play), Outcome::GuardRejected);

    // The context is reachable directly.
    player.disc = Some("Abbey Road".into());
    assert_eq!(player.process_event(Play), Outcome::Handled);
    assert!(player.is_flag_set::<player::DiscLoaded>());

    // Deferred while paused, handled as soon as we are playing again.
    player.process_event(Pause);
    assert_eq!(player.process_event(Next { count: 1 }), Outcome::Deferred);
    player.process_event(Play);
    assert_eq!(player.skipped, 1);

    // `stop_player` posts `Stop`, which is processed before `process_event` returns.
    player.process_event(Fault { code: 7 });
    assert!(!player.is_flag_set::<player::DiscLoaded>());

    // Only `Playing` knows about `Mute`, so this calls `on_unhandled`.
    assert_eq!(player.process_event(Mute), Outcome::Unhandled);
}
