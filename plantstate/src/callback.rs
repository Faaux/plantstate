//! Static adapters shared by transition, entry and exit callbacks.

use crate::{
    __generated::v1::{Diagram, Frame},
    CallbackContext,
};

pub fn guard<'a, D: Diagram, E, Args>(
    callback: impl Callback<&'a D::Context, E, CallbackContext<'a, D>, Args, bool>,
    event: &E,
    frame: &'a mut Frame<'_, D>,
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

pub fn action<'a, 'f, D: Diagram, E, Args>(
    callback: impl Callback<&'a mut D::Context, E, &'a mut CallbackContext<'f, D>, Args, ()>,
    event: &E,
    frame: &'a mut Frame<'f, D>,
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
