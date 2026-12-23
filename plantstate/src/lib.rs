//! State machines drawn in [PlantUML](https://plantuml.com/state-diagram), turned into Rust code at
//! build time.
//!
//! The diagram defines the states and transitions. You write the context, events, guards and
//! actions in plain Rust. The behavior follows
//! [Boost.MSM](https://www.boost.org/doc/libs/release/libs/msm/): nested states, orthogonal regions,
//! deferred events, anonymous transitions and flags.
//!
//! This crate is the small runtime which the generated code runs on.
//!
//! # Crates
//!
//! plantstate is made of three crates:
//!
//! | Crate | What it does | In `Cargo.toml` |
//! |---|---|---|
//! | [`plantstate`] | Runtime for the generated code: `RootMachine`, `CallbackContext`, `Outcome`, `Hooks` | `[dependencies]` |
//! | [`plantstate-build`] | Finds the diagrams and generates the code, from `build.rs` | `[build-dependencies]` |
//! | [`plantstate-puml`] | Parses the diagrams, for `plantstate-build` | Only to parse diagrams yourself |
//!
//! [`plantstate`]: crate
//! [`plantstate-build`]: https://docs.rs/plantstate-build
//! [`plantstate-puml`]: https://docs.rs/plantstate-puml
//!
//! # Example
//!
//! The diagram, in `src/machines/player.puml`:
//!
//! ```text
//! @startuml Player
//!     [*]     -> Stopped
//!     Stopped -> Playing : Play / start_motor [has_disc]
//!     Playing -> Stopped : Stop
//!     Playing : flag Spinning
//! @enduml
//! ```
//!
//! `build.rs`:
//!
//! ```ignore
//! fn main() {
//!     plantstate_build::generate(["src/machines"]);
//! }
//! ```
//!
//! The code you write:
//!
//! ```ignore
//! use plantstate::{Hooks, Outcome};
//!
//! plantstate::include_machine!(Player);
//!
//! // Context: your data, named after the diagram
//! struct Player {
//!     disc: Option<String>,
//! }
//! impl Hooks<player::Root> for Player {}
//!
//! // Events
//! struct Play;
//! struct Stop;
//!
//! // Guard
//! fn has_disc(player: &Player) -> bool {
//!     player.disc.is_some()
//! }
//!
//! // Action
//! fn start_motor(_player: &mut Player) {}
//!
//! fn main() {
//!     let mut player = player::Machine::new(Player { disc: None });
//!     assert_eq!(player.process_event(Play), Outcome::GuardRejected);
//!
//!     player.disc = Some("Abbey Road".into());
//!     assert_eq!(player.process_event(Play), Outcome::Handled);
//!     assert!(player.is_flag_set::<player::flags::Spinning>());
//! }
//! ```
//!
//! [`include_machine!`] defines a module with the diagram's `Machine`, `Event`,
//! `CallbackContext`, `Root` and `flags`.
//!
//! # Contents
//!
//! - [`RootMachine`] owns the context and the active states, and derefs to the context.
//!   Dropping it exits the active states.
//! - [`Outcome`] is what happened to the event passed to `process_event`.
//! - [`Hooks`] has to be implemented for the context, but every function in it is optional.
//! - [`CallbackContext`] lets guards and actions post events and read active flags.
//! - [`include_machine!`] includes the generated code.
//!
//! # Features
//!
//! - `tracing`: logs every transition, and every event which is deferred, rejected by a guard or
//!   unhandled, with [tracing](https://docs.rs/tracing). The target is always `plantstate`, so
//!   `RUST_LOG=plantstate=debug` turns it on.
//!
//! The [diagram syntax](https://github.com/Faaux/plantstate#diagram-syntax) and the
//! [rules for processing events](https://github.com/Faaux/plantstate#behavior) are in the README.

use std::{
    collections::VecDeque,
    ops::{Deref, DerefMut},
};

#[doc(hidden)]
pub mod callback;

#[doc(hidden)]
pub mod __generated {
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");

    pub mod v1;
}

use __generated::v1::{Count, Diagram, Flag, Frame, Reaction, Visit};

/// The target of everything logged with the feature `tracing`, whichever module the state machine
/// is in. `RUST_LOG=plantstate=debug` turns it on.
#[cfg(feature = "tracing")]
const TARGET: &str = "plantstate";

/// What the user gets to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Handled,
    Deferred,
    GuardRejected,
    Unhandled,
}

/// Implement `Hooks<player::Root>` on the context of a `Player` diagram.
pub trait Hooks<D: Diagram> {
    /// Called only when no region handled, deferred or rejected the event.
    fn on_unhandled(&mut self, _event: &D::Event, _cb: &mut CallbackContext<'_, D>) {}
}

/// Access to the queue and flags without recursive dispatch.
///
/// Guards take `&Context` and return `bool`; actions take `&mut Context`.
/// Both may also take an event reference and then a callback context, omitting
/// either or both. Guards take `player::CallbackContext<'_>` by value and
/// actions take `&mut player::CallbackContext<'_>`. Named transitions receive
/// the event payload; state hooks receive the generated event enum.
///
/// A state contributes its flags from just before its entry actions until just after
/// its exit actions, including on startup and drop. An external transition's actions
/// run between exit and entry. Earlier regions' changes are visible immediately.
pub struct CallbackContext<'a, D: Diagram> {
    posted: &'a mut VecDeque<D::Event>,
    flags: &'a mut [usize],
}

impl<D: Diagram> CallbackContext<'_, D> {
    /// Queue an event for later processing, even if the current guard rejects.
    pub fn post(&mut self, event: impl Into<D::Event>) {
        self.posted.push_back(event.into());
    }

    /// True if at least one active state has `F`, including parents and other regions.
    pub fn is_flag_set<F: Flag<D>>(&self) -> bool {
        self.flags[F::INDEX] != 0
    }
}

impl<'a, D: Diagram> Frame<'a, D> {
    fn new(
        context: &'a mut D::Context,
        posted: &'a mut VecDeque<D::Event>,
        flags: &'a mut [usize],
    ) -> Self {
        Self {
            context,
            callback_context: CallbackContext { posted, flags },
        }
    }
}

/// A running diagram. Use the generated alias, e.g. `player::Machine`.
pub struct RootMachine<D: Diagram> {
    context: D::Context,
    root: D,
    posted: VecDeque<D::Event>,
    deferred: VecDeque<D::Event>,
    flags: D::Counts,
}

impl<D: Diagram> RootMachine<D> {
    /// Enter the initial configuration, then run anonymous and posted events.
    pub fn new(mut context: D::Context) -> Self {
        #[cfg(feature = "tracing")]
        let _span = tracing::debug_span!(target: TARGET, "start", machine = %D::NAME).entered();

        // Install the machine's Drop handler only after initial entry succeeds.
        let mut root = D::INITIAL;
        let mut posted = VecDeque::new();
        let mut flags = D::empty_counts();
        root.enter(
            D::NAME,
            &D::NO_EVENT,
            &mut Frame::new(&mut context, &mut posted, flags.as_mut()),
        );
        let mut machine = Self {
            context,
            root,
            posted,
            deferred: VecDeque::new(),
            flags,
        };
        machine.process_anonymous();
        machine.process_posted(); // the initial entry actions may have posted something
        machine
    }

    /// Process the event, anonymous transitions, deferred retries, then posted
    /// events. The outcome describes only the event supplied here.
    pub fn process_event(&mut self, event: impl Into<D::Event>) -> Outcome {
        let event = event.into();
        #[cfg(feature = "tracing")]
        let _span = tracing::debug_span!(
            target: TARGET,
            "process_event",
            machine = %D::NAME,
            event = %D::event_name(&event),
        )
        .entered();

        let reaction = self.process_one(event);
        self.process_posted();
        reaction.outcome()
    }

    /// Events posted in here end up in the same queue, so this may loop forever.
    fn process_posted(&mut self) {
        while let Some(event) = self.posted.pop_front() {
            #[cfg(feature = "tracing")]
            let _span =
                tracing::debug_span!(target: TARGET, "posted", event = %D::event_name(&event))
                    .entered();
            self.process_one(event);
        }
    }

    fn process_one(&mut self, event: D::Event) -> Reaction {
        let reaction = self.dispatch(event);
        if reaction.handled {
            self.retry_deferred();
        }
        reaction
    }

    fn parts(&mut self) -> (&mut D, Frame<'_, D>) {
        (
            &mut self.root,
            Frame::new(&mut self.context, &mut self.posted, self.flags.as_mut()),
        )
    }

    fn dispatch(&mut self, event: D::Event) -> Reaction {
        let reaction = RecoverFlags(self).dispatch(&event);
        #[cfg(feature = "tracing")]
        trace_reaction(&reaction);

        if reaction.deferred {
            self.deferred.push_back(event);
        } else if reaction.outcome() == Outcome::Unhandled {
            D::unhandled(&event, &mut self.parts().1);
        }
        if reaction.handled {
            self.process_anonymous();
        }
        reaction
    }

    /// Takes anonymous transitions until there is none left, so a cycle of them loops forever.
    fn process_anonymous(&mut self) {
        while RecoverFlags(self).dispatch(&D::NO_EVENT).handled {}
    }

    /// Like `do_handle_deferred` in the `back11` back-end of Boost MSM 1.93: every deferred event
    /// is retried once, oldest first. As soon as one of them is handled or rejected instead of
    /// deferred again, the others go back to their original order and are retried from the start,
    /// as the new state may handle more of them. Each round removes an event, so this ends.
    fn retry_deferred(&mut self) {
        'round: loop {
            let mut deferred_again = 0;
            for _ in 0..self.deferred.len() {
                let Some(event) = self.deferred.pop_front() else {
                    break;
                };
                #[cfg(feature = "tracing")]
                let _span =
                    tracing::debug_span!(target: TARGET, "retry", event = %D::event_name(&event))
                        .entered();
                let reaction = self.dispatch(event);
                if reaction.deferred {
                    deferred_again += 1; // `dispatch` put it at the back
                } else if reaction.handled || reaction.rejected {
                    // The events deferred again come before the ones not tried yet.
                    self.deferred.rotate_right(deferred_again);
                    continue 'round;
                }
            }
            return;
        }
    }

    /// True if at least one active state has `F`.
    pub fn is_flag_set<F: Flag<D>>(&self) -> bool {
        self.flags.as_ref()[F::INDEX] != 0
    }

    pub fn context(&self) -> &D::Context {
        &self.context
    }

    pub fn context_mut(&mut self) -> &mut D::Context {
        &mut self.context
    }
}

// A transition commits only after target entry, but callbacks see incremental
// flag changes. On unwind, recount committed states (including prior siblings)
// without replaying hooks or rolling back application data.
struct RecoverFlags<'a, D: Diagram>(&'a mut RootMachine<D>);

impl<D: Diagram> RecoverFlags<'_, D> {
    fn dispatch(self, event: &D::Event) -> Reaction {
        let (root, mut frame) = self.0.parts();
        root.dispatch(event, &mut frame)
    }
}

impl<D: Diagram> Drop for RecoverFlags<'_, D> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let flags = self.0.flags.as_mut();
            flags.fill(0);
            Visit::<D>::state(Count(flags), &mut self.0.root);
        }
    }
}

/// Exits the active states, inner to outer. Events posted by exit actions are dropped.
impl<D: Diagram> Drop for RootMachine<D> {
    fn drop(&mut self) {
        #[cfg(feature = "tracing")]
        let _span = tracing::debug_span!(target: TARGET, "stop", machine = %D::NAME).entered();

        let (root, mut frame) = self.parts();
        root.exit(D::NAME, &D::NO_EVENT, &mut frame);
    }
}

impl<D: Diagram> Deref for RootMachine<D> {
    type Target = D::Context;
    fn deref(&self) -> &D::Context {
        &self.context
    }
}

impl<D: Diagram> DerefMut for RootMachine<D> {
    fn deref_mut(&mut self) -> &mut D::Context {
        &mut self.context
    }
}

/// Logs what happened to an event, unless a transition was taken: the generated code logs that.
#[cfg(feature = "tracing")]
fn trace_reaction(reaction: &Reaction) {
    if reaction.deferred {
        tracing::debug!(target: TARGET, "deferred");
    }
    match reaction.outcome() {
        Outcome::GuardRejected => tracing::debug!(target: TARGET, "rejected by a guard"),
        Outcome::Unhandled => tracing::debug!(target: TARGET, "unhandled"),
        Outcome::Handled | Outcome::Deferred => {}
    }
}

/// Called by the generated code to log what it does. Does nothing without the feature `tracing`.
#[doc(hidden)]
#[cfg_attr(not(feature = "tracing"), allow(unused_variables))]
pub mod trace {
    #[inline(always)]
    pub fn transition(diagram_line: &'static str) {
        #[cfg(feature = "tracing")]
        tracing::debug!(target: super::TARGET, "{diagram_line}");
    }

    #[inline(always)]
    pub fn enter(state: &'static str) {
        #[cfg(feature = "tracing")]
        tracing::trace!(target: super::TARGET, "enter {state}");
    }

    #[inline(always)]
    pub fn exit(state: &'static str) {
        #[cfg(feature = "tracing")]
        tracing::trace!(target: super::TARGET, "exit {state}");
    }
}

#[macro_export]
macro_rules! include_machine {
    ($name:ident) => {
        include!(concat!(
            env!("OUT_DIR"),
            "/plantstate/",
            stringify!($name),
            ".rs"
        ));
    };
}
