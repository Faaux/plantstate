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
//! | [`plantstate`] | Runtime for the generated code: `StateMachine`, `Queue`, `Outcome`, `Hooks` | `[dependencies]` |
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
//! use plantstate::{Hooks, Outcome, StateMachine};
//!
//! plantstate::include_machine!(Player);
//!
//! // Context: your data, named after the diagram
//! struct Player {
//!     disc: Option<String>,
//! }
//! impl Hooks for Player {}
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
//!     let mut player = StateMachine::new(Player { disc: None });
//!     assert_eq!(player.process_event(Play), Outcome::GuardRejected);
//!
//!     player.disc = Some("Abbey Road".into());
//!     assert_eq!(player.process_event(Play), Outcome::Handled);
//!     assert!(player.is_flag_set::<player::Spinning>());
//! }
//! ```
//!
//! [`include_machine!`] brings in `PlayerEvent`, the enum of all events, `PlayerQueue`,
//! `PlayerMachine`, the trait with `process_event`, and the module `player` with the flags.
//!
//! # Contents
//!
//! - [`StateMachine`] owns the context and the active states, and derefs to the context. The
//!   generated `PlayerMachine` adds `process_event` to it. Dropping it exits the active states.
//! - [`Outcome`] is what happened to the event passed to `process_event`.
//! - [`Hooks`] has to be implemented for the context, but every function in it is optional.
//! - [`Machine`] lets transition guards and actions post events and read active flags.
//!   After the context they can take the event, the machine, both in that order, or neither.
//! - [`Queue`] and [`Flags`] give entry and exit callbacks access to posted events and flags.
//! - [`include_machine!`] includes the generated code.
//!
//! [`Context`], [`Reaction`] and [`Flag`] are for the generated code.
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
    marker::PhantomData,
    ops::{Deref, DerefMut},
};

#[doc(hidden)]
pub mod callback;
pub use callback::Machine;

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

pub struct Reaction {
    handled: bool,
    deferred: bool,
    rejected: bool,
}

impl Reaction {
    pub const UNHANDLED: Self = Self {
        handled: false,
        deferred: false,
        rejected: false,
    };
    pub const HANDLED: Self = Self {
        handled: true,
        ..Self::UNHANDLED
    };
    pub const DEFERRED: Self = Self {
        deferred: true,
        ..Self::UNHANDLED
    };
    pub const REJECTED: Self = Self {
        rejected: true,
        ..Self::UNHANDLED
    };

    /// Whether the parent state still gets to see the event.
    pub fn is_consumed(&self) -> bool {
        self.handled || self.deferred
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            handled: self.handled || other.handled,
            deferred: self.deferred || other.deferred,
            rejected: self.rejected || other.rejected,
        }
    }

    fn outcome(&self) -> Outcome {
        match self {
            Self { handled: true, .. } => Outcome::Handled,
            Self { deferred: true, .. } => Outcome::Deferred,
            Self { rejected: true, .. } => Outcome::GuardRejected,
            _ => Outcome::Unhandled,
        }
    }
}

pub trait Context: Sized {
    type States;
    type Event;

    const NO_EVENT: Self::Event;

    /// The name of the diagram, for logging.
    const NAME: &'static str;

    /// The name of the event, for logging.
    fn event_name(event: &Self::Event) -> &'static str;

    /// Starts the statemachine
    fn enter(&mut self, event: &Self::Event, queue: &mut Queue<Self::Event>) -> Self::States;

    fn dispatch(
        &mut self,
        states: &mut Self::States,
        event: &Self::Event,
        queue: &mut Queue<Self::Event>,
    ) -> Reaction;

    /// Exits the active states, when the state machine is dropped.
    fn exit(
        &mut self,
        states: &mut Self::States,
        event: &Self::Event,
        queue: &mut Queue<Self::Event>,
    );

    fn unhandled(&mut self, event: &Self::Event, queue: &mut Queue<Self::Event>);
}

pub trait Hooks: Context {
    fn on_unhandled(&mut self, _event: &Self::Event, _queue: &mut Queue<Self::Event>) {}
}

pub struct Queue<E> {
    events: VecDeque<E>,
}

impl<E> Queue<E> {
    pub fn post(&mut self, event: impl Into<E>) {
        self.events.push_back(event.into());
    }
}

pub trait Flag<C: Context> {
    const INDEX: usize;

    fn is_set(states: &C::States) -> bool;
}

/// Optional last argument of entry and exit guards and actions.
/// For transition callbacks use [`Machine`] instead.
///
/// A state contributes its flags from just before its entry actions until just after
/// its exit actions, including on startup and drop. An external transition's actions
/// run between exit and entry. Earlier regions' changes are visible immediately.
pub struct Flags<'a, C> {
    counts: &'a [usize],
    context: PhantomData<fn() -> C>,
}

impl<'a, C: Context> Flags<'a, C> {
    fn new(counts: &'a [usize]) -> Self {
        Self {
            counts,
            context: PhantomData,
        }
    }

    /// True if at least one active state has `F`, including parents and other regions.
    pub fn is_flag_set<F: Flag<C>>(&self) -> bool {
        self.counts[F::INDEX] != 0
    }
}

pub struct StateMachine<C: Context> {
    context: C,
    states: C::States,
    posted: Queue<C::Event>,
    deferred: VecDeque<C::Event>,
}

impl<C: Context> StateMachine<C> {
    pub fn new(mut context: C) -> Self {
        #[cfg(feature = "tracing")]
        let _span = tracing::debug_span!(target: TARGET, "start", machine = %C::NAME).entered();

        let mut posted = Queue {
            events: VecDeque::new(),
        };
        let states = context.enter(&C::NO_EVENT, &mut posted);
        let mut machine = Self {
            context,
            states,
            posted,
            deferred: VecDeque::new(),
        };
        machine.process_anonymous();
        machine.process_posted(); // the initial entry actions may have posted something
        machine
    }

    /// Called by the generated `process_event`. Same order as Boost MSM: the event itself, then
    /// anonymous transitions, then deferred events, then posted events.
    pub fn run(&mut self, event: C::Event) -> Outcome {
        #[cfg(feature = "tracing")]
        let _span = tracing::debug_span!(
            target: TARGET,
            "process_event",
            machine = %C::NAME,
            event = %C::event_name(&event),
        )
        .entered();

        let reaction = self.process_one(event);
        self.process_posted();
        reaction.outcome()
    }

    /// Events posted in here end up in the same queue, so this may loop forever.
    fn process_posted(&mut self) {
        while let Some(event) = self.posted.events.pop_front() {
            #[cfg(feature = "tracing")]
            let _span =
                tracing::debug_span!(target: TARGET, "posted", event = %C::event_name(&event))
                    .entered();
            self.process_one(event);
        }
    }

    fn process_one(&mut self, event: C::Event) -> Reaction {
        let reaction = self.dispatch(event);
        if reaction.handled {
            self.retry_deferred();
        }
        reaction
    }

    fn dispatch(&mut self, event: C::Event) -> Reaction {
        let reaction = self
            .context
            .dispatch(&mut self.states, &event, &mut self.posted);
        #[cfg(feature = "tracing")]
        trace_reaction(&reaction);

        if reaction.deferred {
            self.deferred.push_back(event);
        } else if reaction.outcome() == Outcome::Unhandled {
            self.context.unhandled(&event, &mut self.posted);
        }
        if reaction.handled {
            self.process_anonymous();
        }
        reaction
    }

    /// Takes anonymous transitions until there is none left, so a cycle of them loops forever.
    fn process_anonymous(&mut self) {
        while self
            .context
            .dispatch(&mut self.states, &C::NO_EVENT, &mut self.posted)
            .handled
        {}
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
                    tracing::debug_span!(target: TARGET, "retry", event = %C::event_name(&event))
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

    pub fn is_flag_set<F: Flag<C>>(&self) -> bool {
        F::is_set(&self.states)
    }
}

/// Exits the active states, inner to outer. Events posted by exit actions are dropped.
impl<C: Context> Drop for StateMachine<C> {
    fn drop(&mut self) {
        #[cfg(feature = "tracing")]
        let _span = tracing::debug_span!(target: TARGET, "stop", machine = %C::NAME).entered();

        self.context
            .exit(&mut self.states, &C::NO_EVENT, &mut self.posted);
    }
}

impl<C: Context> Deref for StateMachine<C> {
    type Target = C;
    fn deref(&self) -> &C {
        &self.context
    }
}

impl<C: Context> DerefMut for StateMachine<C> {
    fn deref_mut(&mut self) -> &mut C {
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
