use std::collections::VecDeque;

use crate::__generated::v1::{Diagram, Flag};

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
pub struct CallbackContext<'dispatch, D: Diagram> {
    pub(crate) posted: &'dispatch mut VecDeque<D::Event>,
    pub(crate) flags: &'dispatch mut [usize],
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
