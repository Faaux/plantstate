//! The syntax tree of a state machine diagram.

/// A state machine, i.e. everything between `@startuml` and `@enduml`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagram<'src> {
    /// The identifier following `@startuml`.
    pub name: &'src str,
    /// The orthogonal regions of the diagram. There is always at least one.
    pub regions: Vec<Region<'src>>,
}

/// One of the orthogonal regions of a state machine or of a composite state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Region<'src> {
    /// The statements in source order.
    pub statements: Vec<Statement<'src>>,
}

/// A single statement within a [`Region`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Statement<'src> {
    /// `A -> B : event / action [guard]`
    Transition(Transition<'src>),
    /// `state A`
    State(State<'src>),
    /// `A : flag name`
    Flag(Flag<'src>),
    /// `A : entry action [guard]`
    Behavior(Behavior<'src>),
    /// `A : text`
    Description(Description<'src>),
}

/// A transition between two vertices.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Transition<'src> {
    /// Where the transition starts. [`Endpoint::InitialOrFinal`] marks `target` as an initial state.
    pub source: Endpoint<'src>,
    /// Where the transition ends. [`Endpoint::InitialOrFinal`] marks `source` as a terminal state.
    pub target: Endpoint<'src>,
    /// Whether the transition leaves its source state.
    pub kind: TransitionKind,
    /// What triggers the transition.
    pub trigger: Trigger<'src>,
    /// The paths of the actions to run, in order.
    pub actions: Vec<&'src str>,
    /// The condition under which the transition is taken.
    pub guard: Option<Guard<'src>>,
}

/// One end of a [`Transition`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Endpoint<'src> {
    /// `[*]`, the initial or final pseudostate depending on the side of the arrow.
    InitialOrFinal,
    /// The name of a state.
    State(&'src str),
}

/// Whether a [`Transition`] leaves its source state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransitionKind {
    /// The source state is exited and the target state is entered.
    External,
    /// No state is exited or entered. Source and target are always the same state.
    Internal,
}

/// The trigger of a [`Transition`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trigger<'src> {
    /// No event is given.
    Anonymous,
    /// `*`, which matches every event.
    Any,
    /// The path of an event, e.g. `module::Event`.
    Named(&'src str),
}

/// A guard condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Guard<'src> {
    /// The path of a guard, e.g. `module::guard`.
    Named(&'src str),
    /// `!guard`
    Not(Box<Guard<'src>>),
    /// `guard && guard`, with at least two operands.
    And(Vec<Guard<'src>>),
    /// `guard || guard`, with at least two operands.
    Or(Vec<Guard<'src>>),
}

/// An explicit declaration of a state.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct State<'src> {
    /// The name by which other statements refer to the state.
    pub name: &'src str,
    /// The quoted text in `state "label" as name`.
    pub label: Option<&'src str>,
    /// The text within `<<` and `>>`.
    pub stereotype: Option<&'src str>,
    /// The orthogonal regions of a composite state. This is empty for a state without a body.
    pub regions: Vec<Region<'src>>,
}

/// A flag attached to a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Flag<'src> {
    /// The name of the state.
    pub state: &'src str,
    /// The name of the flag.
    pub name: &'src str,
}

/// Actions to run whenever a state is entered or exited.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Behavior<'src> {
    /// The name of the state.
    pub state: &'src str,
    /// When the actions are run.
    pub kind: BehaviorKind,
    /// The paths of the actions to run, in order. There is always at least one.
    pub actions: Vec<&'src str>,
    /// The condition under which the actions are run.
    pub guard: Option<Guard<'src>>,
}

/// When the actions of a [`Behavior`] are run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BehaviorKind {
    /// When the state is entered.
    Entry,
    /// When the state is exited.
    Exit,
}

/// Free-form text attached to a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Description<'src> {
    /// The name of the state.
    pub state: &'src str,
    /// The text without surrounding whitespace.
    pub text: &'src str,
}
