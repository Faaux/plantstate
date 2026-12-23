use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};

use crate::__generated::v1::{Count, Diagram, Flag, Frame, Reaction, Visit};
use crate::CallbackContext;
#[cfg(feature = "tracing")]
use crate::TARGET;

/// Result of dispatching one event. The first applicable variant wins across regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// At least one region took a transition, even if another deferred the event.
    Handled,
    /// No region handled the event, but at least one queued it for a retry.
    Deferred,
    /// A guard rejected the event and no region handled or deferred it.
    GuardRejected,
    /// No region handled, deferred, or rejected the event.
    Unhandled,
}

impl<'dispatch, D: Diagram> Frame<'dispatch, D> {
    fn new(
        context: &'dispatch mut D::Context,
        posted: &'dispatch mut VecDeque<D::Event>,
        flags: &'dispatch mut [usize],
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
        let reaction = RecoverFlags { machine: self }.dispatch(&event);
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
        while (RecoverFlags { machine: self })
            .dispatch(&D::NO_EVENT)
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

    /// Borrow the application context owned by this machine.
    pub fn context(&self) -> &D::Context {
        &self.context
    }

    /// Mutably borrow the application context without dispatching an event.
    pub fn context_mut(&mut self) -> &mut D::Context {
        &mut self.context
    }
}

// A transition commits only after target entry, but callbacks see incremental
// flag changes. On unwind, recount committed states (including prior siblings)
// without replaying hooks or rolling back application data.
struct RecoverFlags<'dispatch, D: Diagram> {
    machine: &'dispatch mut RootMachine<D>,
}

impl<D: Diagram> RecoverFlags<'_, D> {
    fn dispatch(self, event: &D::Event) -> Reaction {
        let (root, mut frame) = self.machine.parts();
        root.dispatch(event, &mut frame)
    }
}

impl<D: Diagram> Drop for RecoverFlags<'_, D> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let flags = self.machine.flags.as_mut();
            flags.fill(0);
            Visit::<D>::state(Count { flags }, &mut self.machine.root);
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
