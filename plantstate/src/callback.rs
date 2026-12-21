//! Callback signatures supported by the generated code.

use super::{Context, Queue};

/// A transition's access to the machine, without the ability to dispatch recursively.
///
/// Guards take `&C` and return `bool`. Actions take `&mut C`. Both can optionally
/// take `&E` and then `Machine<'_, C>`, omitting either or both. The machine is
/// passed by value so that even a generic `&E` always means the event.
///
/// ```ignore
/// use plantstate::Machine;
///
/// fn stop(_: &mut Player, _: &Skip, mut machine: Machine<'_, Player>) {
///     machine.post(Stop);
/// }
/// ```
pub struct Machine<'a, C: Context> {
    queue: &'a mut Queue<C::Event>,
}

impl<'a, C: Context> Machine<'a, C> {
    fn new(queue: &'a mut Queue<C::Event>) -> Self {
        Self { queue }
    }

    /// Queue an event for later processing, even if the current guard rejects.
    pub fn post(&mut self, event: impl Into<C::Event>) {
        self.queue.post(event);
    }
}

pub fn guard<'a, C: Context, E, Args>(
    callback: impl Transition<C, &'a C, E, Args, bool>,
    context: &'a C,
    event: &E,
    queue: &mut Queue<C::Event>,
) -> bool {
    callback.call(context, event, Machine::new(queue))
}

pub fn action<'a, C: Context, E, Args>(
    callback: impl Transition<C, &'a mut C, E, Args, ()>,
    context: &'a mut C,
    event: &E,
    queue: &mut Queue<C::Event>,
) {
    callback.call(context, event, Machine::new(queue))
}

// `Args` distinguishes otherwise overlapping implementations. The two entry
// points above fix `Borrow` and `Output` before Rust infers the argument list.
pub trait Transition<C: Context, Borrow, E, Args, Output> {
    fn call(self, context: Borrow, event: &E, machine: Machine<'_, C>) -> Output;
}

pub struct WithEvent;
pub struct WithMachine;
pub struct WithQueue;

impl<C: Context, B, E, R, F: FnOnce(B) -> R> Transition<C, B, E, (), R> for F {
    fn call(self, context: B, _: &E, _: Machine<'_, C>) -> R {
        self(context)
    }
}

impl<C: Context, B, E, R, F: FnOnce(B, &E) -> R> Transition<C, B, E, WithEvent, R> for F {
    fn call(self, context: B, event: &E, _: Machine<'_, C>) -> R {
        self(context, event)
    }
}

impl<C: Context, B, E, R, F: FnOnce(B, Machine<'_, C>) -> R> Transition<C, B, E, WithMachine, R>
    for F
{
    fn call(self, context: B, _: &E, machine: Machine<'_, C>) -> R {
        self(context, machine)
    }
}

impl<C: Context, B, E, R, F: FnOnce(B, &E, Machine<'_, C>) -> R>
    Transition<C, B, E, (WithEvent, WithMachine), R> for F
{
    fn call(self, context: B, event: &E, machine: Machine<'_, C>) -> R {
        self(context, event, machine)
    }
}

// Existing actions may still take the generated queue instead of the handle.
impl<'a, C: Context, E, F: FnOnce(&'a mut C, &E, &mut Queue<C::Event>)>
    Transition<C, &'a mut C, E, WithQueue, ()> for F
{
    fn call(self, context: &'a mut C, event: &E, machine: Machine<'_, C>) {
        self(context, event, machine.queue)
    }
}
