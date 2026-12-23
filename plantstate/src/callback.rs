//! Static adapters shared by transition, entry and exit callbacks.

use crate::__generated::v1::{Diagram, Frame};
use crate::CallbackContext;

pub fn guard<'call, D: Diagram, E, Args>(
    callback: impl Callback<&'call D::Context, E, CallbackContext<'call, D>, Args, bool>,
    event: &E,
    frame: &'call mut Frame<'_, D>,
) -> bool {
    // Pass by value so a generic `&E` always denotes the event.
    let cb = &mut frame.callback_context;
    callback.call(
        frame.context,
        event,
        CallbackContext {
            posted: cb.posted,
            flags: cb.flags,
        },
    )
}

pub fn action<'call, 'dispatch, D: Diagram, E, Args>(
    callback: impl Callback<
        &'call mut D::Context,
        E,
        &'call mut CallbackContext<'dispatch, D>,
        Args,
        (),
    >,
    event: &E,
    frame: &'call mut Frame<'dispatch, D>,
) {
    callback.call(frame.context, event, &mut frame.callback_context);
}

// The entry points fix both borrows and the result. Args distinguishes the
// otherwise overlapping implementations without inspecting function signatures.
pub trait Callback<C, E, H, Args, R> {
    fn call(self, context: C, event: &E, cb: H) -> R;
}

pub struct WithEvent;
pub struct WithCallbackContext;

// Each FnOnce bound describes a supported callback signature.
// Distinct Args markers keep the impls from overlapping!
impl<C, E, H, R, F: FnOnce(C) -> R> Callback<C, E, H, (), R> for F {
    fn call(self, context: C, _: &E, _: H) -> R {
        self(context)
    }
}

impl<C, E, H, R, F: FnOnce(C, &E) -> R> Callback<C, E, H, WithEvent, R> for F {
    fn call(self, context: C, event: &E, _: H) -> R {
        self(context, event)
    }
}

impl<C, E, H, R, F: FnOnce(C, H) -> R> Callback<C, E, H, WithCallbackContext, R> for F {
    fn call(self, context: C, _: &E, cb: H) -> R {
        self(context, cb)
    }
}

impl<C, E, H, R, F: FnOnce(C, &E, H) -> R> Callback<C, E, H, (WithEvent, WithCallbackContext), R>
    for F
{
    fn call(self, context: C, event: &E, cb: H) -> R {
        self(context, event, cb)
    }
}
