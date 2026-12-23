//! First public generator contract. Only the root describes the diagram.
use crate::{CallbackContext, Outcome, trace};

pub trait Diagram: State<Self> {
    type Context;
    type Event;
    type Counts: AsRef<[usize]> + AsMut<[usize]>;

    const NAME: &'static str;
    const NO_EVENT: Self::Event;
    fn event_name(event: &Self::Event) -> &'static str;
    fn empty_counts() -> Self::Counts;

    fn unhandled(_event: &Self::Event, _frame: &mut Frame<'_, Self>) {}
}

pub trait Flag<D: Diagram> {
    const INDEX: usize;
}

pub trait State<D: Diagram>: Sized {
    const INITIAL: Self;
    const FLAGS: &'static [usize] = &[];
    fn regions(&mut self) -> impl Regions<D> {}
    fn on_entry(_event: &D::Event, _frame: &mut Frame<'_, D>) {}
    fn on_exit(_event: &D::Event, _frame: &mut Frame<'_, D>) {}

    fn enter(&mut self, name: &'static str, event: &D::Event, frame: &mut Frame<'_, D>) {
        trace::enter(name);
        for &index in Self::FLAGS {
            frame.callback_context.flags[index] += 1;
        }
        Self::on_entry(event, frame);
        self.regions().enter(event, frame);
    }

    fn dispatch(&mut self, event: &D::Event, frame: &mut Frame<'_, D>) -> Reaction {
        self.regions().dispatch(event, frame)
    }

    fn exit(&mut self, name: &'static str, event: &D::Event, frame: &mut Frame<'_, D>) {
        self.regions().exit(event, frame);
        trace::exit(name);
        Self::on_exit(event, frame);
        for &index in Self::FLAGS {
            frame.callback_context.flags[index] -= 1;
        }
    }
}

/// The same active-state match serves entry, child dispatch and exit.
pub trait Visit<D: Diagram> {
    type Output;
    fn plain(self) -> Self::Output;
    fn state<S: State<D>>(self, state: &mut S) -> Self::Output;
}

struct Enter<'visit, 'dispatch, D: Diagram> {
    name: &'static str,
    event: &'visit D::Event,
    frame: &'visit mut Frame<'dispatch, D>,
}

struct Dispatch<'visit, 'dispatch, D: Diagram> {
    event: &'visit D::Event,
    frame: &'visit mut Frame<'dispatch, D>,
}

struct Exit<'visit, 'dispatch, D: Diagram> {
    name: &'static str,
    event: &'visit D::Event,
    frame: &'visit mut Frame<'dispatch, D>,
}

pub(crate) struct Count<'visit> {
    pub(crate) flags: &'visit mut [usize],
}

impl<D: Diagram> Visit<D> for Enter<'_, '_, D> {
    type Output = ();
    fn plain(self) {
        trace::enter(self.name);
    }
    fn state<S: State<D>>(self, state: &mut S) {
        state.enter(self.name, self.event, self.frame);
    }
}

impl<D: Diagram> Visit<D> for Dispatch<'_, '_, D> {
    type Output = Reaction;
    fn plain(self) -> Reaction {
        Reaction::unhandled()
    }
    fn state<S: State<D>>(self, state: &mut S) -> Reaction {
        state.dispatch(self.event, self.frame)
    }
}

impl<D: Diagram> Visit<D> for Exit<'_, '_, D> {
    type Output = ();
    fn plain(self) {
        trace::exit(self.name);
    }
    fn state<S: State<D>>(self, state: &mut S) {
        state.exit(self.name, self.event, self.frame);
    }
}

impl<D: Diagram> Visit<D> for Count<'_> {
    type Output = ();
    fn plain(self) {}
    fn state<S: State<D>>(self, state: &mut S) {
        for &index in S::FLAGS {
            self.flags[index] += 1;
        }
        state.regions().count_flags(self.flags);
    }
}

pub trait Region<D: Diagram>: Sized {
    fn name(&self) -> &'static str;

    fn active<V: Visit<D>>(&mut self, visit: V) -> V::Output {
        visit.plain()
    }

    fn dispatch_local(&mut self, event: &D::Event, frame: &mut Frame<'_, D>) -> Reaction;

    fn enter(&mut self, event: &D::Event, frame: &mut Frame<'_, D>) {
        self.active(Enter {
            name: self.name(),
            event,
            frame,
        });
    }

    fn exit(&mut self, event: &D::Event, frame: &mut Frame<'_, D>) {
        self.active(Exit {
            name: self.name(),
            event,
            frame,
        });
    }

    fn dispatch(&mut self, event: &D::Event, frame: &mut Frame<'_, D>) -> Reaction {
        let children = self.active(Dispatch { event, frame });
        if children.consumed() {
            return children;
        }
        children.merge(self.dispatch_local(event, frame))
    }

    fn transition(&mut self, target: Self, event: &D::Event, frame: &mut Frame<'_, D>) -> Reaction {
        self.transition_with(target, event, frame, |_| {})
    }

    fn transition_with(
        &mut self,
        mut target: Self,
        event: &D::Event,
        frame: &mut Frame<'_, D>,
        action: impl FnOnce(&mut Frame<'_, D>),
    ) -> Reaction {
        self.exit(event, frame);
        action(frame);
        target.enter(event, frame);
        *self = target;
        Reaction::handled()
    }
}

/// A temporary view of the fields, in diagram order. Only exit walks backwards.
pub trait Regions<D: Diagram>: Sized {
    fn enter(self, event: &D::Event, frame: &mut Frame<'_, D>);
    fn dispatch(self, event: &D::Event, frame: &mut Frame<'_, D>) -> Reaction;
    fn exit(self, event: &D::Event, frame: &mut Frame<'_, D>);
    fn count_flags(self, flags: &mut [usize]);

    fn and(self, next: &mut impl Region<D>) -> impl Regions<D> {
        (self, next)
    }
}

impl<D: Diagram> Regions<D> for () {
    fn enter(self, _: &D::Event, _: &mut Frame<'_, D>) {}
    fn dispatch(self, _: &D::Event, _: &mut Frame<'_, D>) -> Reaction {
        Reaction::unhandled()
    }
    fn exit(self, _: &D::Event, _: &mut Frame<'_, D>) {}
    fn count_flags(self, _: &mut [usize]) {}
}

pub fn regions<D: Diagram>(first: &mut impl Region<D>) -> impl Regions<D> {
    ((), first)
}

impl<D: Diagram, P: Regions<D>, R: Region<D>> Regions<D> for (P, &mut R) {
    fn enter(self, event: &D::Event, frame: &mut Frame<'_, D>) {
        self.0.enter(event, frame);
        self.1.enter(event, frame);
    }

    fn dispatch(self, event: &D::Event, frame: &mut Frame<'_, D>) -> Reaction {
        let previous = self.0.dispatch(event, frame);
        previous.merge(self.1.dispatch(event, frame))
    }

    fn exit(self, event: &D::Event, frame: &mut Frame<'_, D>) {
        self.1.exit(event, frame);
        self.0.exit(event, frame);
    }

    fn count_flags(self, flags: &mut [usize]) {
        self.0.count_flags(flags);
        self.1.active(Count { flags });
    }
}

// The event is borrowed separately: a matched payload can outlive a frame reborrow.
pub struct Frame<'dispatch, D: Diagram> {
    pub context: &'dispatch mut D::Context,
    pub callback_context: CallbackContext<'dispatch, D>,
}

// A single event can be handled in one region and deferred in another.
#[derive(Default)]
pub struct Reaction {
    pub(crate) handled: bool,
    pub(crate) deferred: bool,
    pub(crate) rejected: bool,
}

impl Reaction {
    pub(crate) fn outcome(&self) -> Outcome {
        match self {
            Self { handled: true, .. } => Outcome::Handled,
            Self { deferred: true, .. } => Outcome::Deferred,
            Self { rejected: true, .. } => Outcome::GuardRejected,
            _ => Outcome::Unhandled,
        }
    }

    pub fn handled() -> Self {
        Self {
            handled: true,
            ..Self::default()
        }
    }
    pub fn deferred() -> Self {
        Self {
            deferred: true,
            ..Self::default()
        }
    }
    pub fn rejected() -> Self {
        Self {
            rejected: true,
            ..Self::default()
        }
    }
    pub fn unhandled() -> Self {
        Self::default()
    }

    pub fn consumed(&self) -> bool {
        self.handled || self.deferred
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            handled: self.handled || other.handled,
            deferred: self.deferred || other.deferred,
            rejected: self.rejected || other.rejected,
        }
    }
}
