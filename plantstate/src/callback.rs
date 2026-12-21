//! Callback signatures supported by the generated code.

use super::{Context, Flag, Flags, Queue};

/// A transition's access to the machine, without the ability to dispatch recursively.
///
/// Guards take `&C` and return `bool`. Actions take `&mut C`. Both can optionally
/// take `&E` and then `Machine<'_, C>`, omitting either or both. The machine is
/// passed by value so that even a generic `&E` always means the event.
///
/// ```ignore
/// use plantstate::Machine;
///
/// fn spinning(_: &Player, machine: Machine<'_, Player>) -> bool {
///     machine.is_flag_set::<player::Spinning>()
/// }
///
/// fn stop(_: &mut Player, _: &Skip, mut machine: Machine<'_, Player>) {
///     machine.post(Stop);
/// }
/// ```
pub struct Machine<'a, C: Context> {
    queue: &'a mut Queue<C::Event>,
    flags: Flags<'a, C>,
}

impl<'a, C: Context> Machine<'a, C> {
    fn new(queue: &'a mut Queue<C::Event>, counts: &'a [usize]) -> Self {
        Self {
            queue,
            flags: Flags::new(counts),
        }
    }

    /// Queue an event for later processing, even if the current guard rejects.
    pub fn post(&mut self, event: impl Into<C::Event>) {
        self.queue.post(event);
    }

    /// Whether any active state, including parents and other regions, has `F`.
    /// Guards see the source. External actions run between exit and entry;
    /// internal actions keep the source active.
    pub fn is_flag_set<F: Flag<C>>(&self) -> bool {
        self.flags.is_flag_set::<F>()
    }
}

pub fn guard<'a, C: Context, E, Args>(
    callback: impl Transition<C, &'a C, E, Args, bool>,
    context: &'a C,
    event: &E,
    queue: &mut Queue<C::Event>,
    counts: &[usize],
) -> bool {
    callback.call(context, event, Machine::new(queue, counts))
}

pub fn action<'a, C: Context, E, Args>(
    callback: impl Transition<C, &'a mut C, E, Args, ()>,
    context: &'a mut C,
    event: &E,
    queue: &mut Queue<C::Event>,
    counts: &[usize],
) {
    callback.call(context, event, Machine::new(queue, counts))
}

// `Args` distinguishes otherwise overlapping implementations. The two entry
// points above fix `Borrow` and `Output` before Rust infers the argument list.
pub trait Transition<C: Context, Borrow, E, Args, Output> {
    fn call(self, context: Borrow, event: &E, machine: Machine<'_, C>) -> Output;
}

pub struct WithEvent;
pub struct WithMachine;
pub struct WithQueue;
pub struct WithFlags;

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

pub trait StateGuard<C, E, Args> {
    fn test(self, context: &C, event: &E, counts: &[usize]) -> bool;
}

impl<C, E, F: FnOnce(&C, &E) -> bool> StateGuard<C, E, ()> for F {
    fn test(self, context: &C, event: &E, _: &[usize]) -> bool {
        self(context, event)
    }
}

impl<C: Context, E, F: FnOnce(&C, &E, Flags<'_, C>) -> bool> StateGuard<C, E, WithFlags> for F {
    fn test(self, context: &C, event: &E, counts: &[usize]) -> bool {
        self(context, event, Flags::new(counts))
    }
}

pub trait StateAction<C: Context, E, Args> {
    fn run(self, context: &mut C, event: &E, queue: &mut Queue<C::Event>, counts: &[usize]);
}

impl<C: Context, E, F: FnOnce(&mut C, &E, &mut Queue<C::Event>)> StateAction<C, E, ()> for F {
    fn run(self, context: &mut C, event: &E, queue: &mut Queue<C::Event>, _: &[usize]) {
        self(context, event, queue)
    }
}

impl<C: Context, E, F: FnOnce(&mut C, &E, &mut Queue<C::Event>, Flags<'_, C>)>
    StateAction<C, E, WithFlags> for F
{
    fn run(self, context: &mut C, event: &E, queue: &mut Queue<C::Event>, counts: &[usize]) {
        self(context, event, queue, Flags::new(counts))
    }
}
