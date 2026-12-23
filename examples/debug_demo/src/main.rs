//! Example for `plantstate`, the diagram is in `machines/player.puml`.

use plantstate::{Hooks, Outcome};
use tracing_subscriber::EnvFilter;

// Generates the `player` module.
plantstate::include_machine!(Player);

// --- Context -------------------------------------------------------------------------------------

struct Player {
    disc: Option<String>,
    skipped: u32,
    demo: bool,
}

impl Hooks<player::Root> for Player {
    fn on_unhandled(&mut self, _event: &player::Event, _cb: &mut player::CallbackContext<'_>) {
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

fn start_motor(_player: &mut Player) {}

fn stop_motor(_player: &mut Player) {}

mod actions {
    use super::*;

    pub fn skip(player: &mut Player, event: &Next) {
        player.skipped += event.count;
    }

    pub fn stop_player(_player: &mut Player, event: &Fault, cb: &mut player::CallbackContext<'_>) {
        eprintln!("fault {}", event.code);
        cb.post(Stop);
    }

    // Works with any event.
    pub fn log<E>(_player: &mut Player, _event: &E) {}
}

// --- Entry and exit ------------------------------------------------------------------------------

fn dim_display(_player: &mut Player, event: &player::Event) {
    if let player::Event::Pause(_) = event {
        println!("paused by the user");
    }
}

fn light_display(_player: &mut Player) {}

// --- Usage ---------------------------------------------------------------------------------------

fn main() {
    // Shows what the state machine does, e.g. with `RUST_LOG=plantstate=trace`.
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let mut player = player::Machine::new(Player {
        disc: None,
        skipped: 0,
        demo: false,
    });
    assert_eq!(player.process_event(Play), Outcome::GuardRejected);

    // The context is reachable directly.
    player.disc = Some("Abbey Road".into());
    assert_eq!(player.process_event(Play), Outcome::Handled);
    assert!(player.is_flag_set::<player::flags::DiscLoaded>());

    // Deferred while paused, handled as soon as we are playing again.
    player.process_event(Pause);
    assert_eq!(player.process_event(Next { count: 1 }), Outcome::Deferred);
    player.process_event(Play);
    assert_eq!(player.skipped, 1);

    // `stop_player` posts `Stop`, which is processed before `process_event` returns.
    player.process_event(Fault { code: 7 });
    assert!(!player.is_flag_set::<player::flags::DiscLoaded>());

    // Only `Playing` knows about `Mute`, so this calls `on_unhandled`.
    assert_eq!(player.process_event(Mute), Outcome::Unhandled);
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::{Arc, Mutex};

    use tracing_subscriber::util::SubscriberInitExt;

    use super::*;

    /// Collects what is logged.
    #[derive(Clone, Default)]
    struct Log {
        bytes: Arc<Mutex<Vec<u8>>>,
    }

    impl io::Write for Log {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.bytes.lock().unwrap().write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Runs `f` and returns what it logs with `filter`.
    fn log(filter: &str, f: impl FnOnce()) -> String {
        let log = Log::default();
        let writer = log.clone();
        let _guard = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .without_time()
            .set_default();
        f();
        String::from_utf8(log.bytes.lock().unwrap().clone()).unwrap()
    }

    fn player() -> player::Machine {
        player::Machine::new(Player {
            disc: None,
            skipped: 0,
            demo: false,
        })
    }

    #[test]
    fn logs_transitions_and_what_happens_to_events() {
        let output = log("plantstate=debug", || {
            let mut player = player();
            player.process_event(Play);
            player.disc = Some("Abbey Road".into());
            player.process_event(Play);
            player.process_event(Pause);
            player.process_event(Next { count: 1 });
            player.process_event(Play);
            player.process_event(Fault { code: 7 });
            player.process_event(Mute);
        });

        // Every event passed to `process_event` gets a span, posted and retried ones one within it.
        let span = |event| format!("DEBUG process_event{{machine=Player event={event}}}");
        let expected = [
            format!("{}: plantstate: rejected by a guard", span("Play")),
            format!(
                "{}: plantstate: Stopped -> Playing : Play / start_motor [has_disc]",
                span("Play")
            ),
            format!("{}: plantstate: Playing -> Paused : Pause", span("Pause")),
            format!(
                "{}: plantstate: Paused -> Paused : -Next / defer",
                span("Next")
            ),
            format!("{}: plantstate: deferred", span("Next")),
            format!("{}: plantstate: Paused -> Playing : Play", span("Play")),
            format!(
                "{}:retry{{event=Next}}: plantstate: FirstTrack -> SecondTrack : Next / \
                 actions::skip",
                span("Play")
            ),
            format!(
                "{}: plantstate: Healthy -> Broken : Fault / actions::log, actions::stop_player",
                span("Fault")
            ),
            format!(
                "{}:posted{{event=Stop}}: plantstate: Playing -> Stopped : Stop / stop_motor",
                span("Fault")
            ),
            format!("{}: plantstate: unhandled", span("Mute")),
        ];
        assert_eq!(output.lines().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn traces_each_state_once_in_lifecycle_order() {
        let output = log("plantstate=trace", || {
            let mut player = player();
            player.demo = true;
            player.process_event(Play);
            player.process_event(Pause);
        });
        let lifecycle: Vec<_> = output
            .lines()
            .filter_map(|line| line.split_once("plantstate: ").map(|(_, message)| message))
            .filter(|message| message.starts_with("enter ") || message.starts_with("exit "))
            .collect();
        assert_eq!(
            lifecycle,
            [
                "enter Player",
                "enter Stopped",
                "enter Healthy",
                "exit Stopped",
                "enter Playing",
                "enter FirstTrack",
                "enter Audible",
                "exit Audible",
                "exit FirstTrack",
                "exit Playing",
                "enter Paused",
                "exit Healthy",
                "exit Paused",
                "exit Player",
            ]
        );
    }

    #[test]
    fn filters_by_machine() {
        let run = || {
            let mut player = player();
            player.disc = Some("Abbey Road".into());
            player.process_event(Play);
        };

        let output = log("plantstate[{machine=Player}]=trace", run);
        assert!(output.contains("plantstate: enter Playing\n"), "{output}");
        assert!(output.contains("plantstate: exit Stopped\n"), "{output}");
        assert_eq!(log("plantstate[{machine=Other}]=trace", run), "");
    }
}
