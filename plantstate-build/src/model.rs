//! What a diagram means, independent of both its syntax and the generated code.
//!
//! The model can hold invalid diagrams. Everything after the validation relies on it being valid.

use std::fmt::{self, Display, Formatter};

use plantstate_puml::{Guard, Trigger};

/// Takes the place of a state in initial and final transitions. No state can have this name.
pub const INITIAL_OR_FINAL: &str = "[*]";

pub struct Diagram<'src> {
    pub name: &'src str,
    /// The paths of all events, sorted.
    pub events: Vec<&'src str>,
    /// The names of all flags, sorted.
    pub flags: Vec<&'src str>,
    pub root: Machine<'src>,
}

/// Anything with a current state: the root or a composite state.
pub struct Machine<'src> {
    pub name: &'src str,
    pub regions: Vec<Region<'src>>,
}

pub struct Region<'src> {
    /// In the order of their first appearance.
    pub states: Vec<State<'src>>,
    /// In the order of the diagram, including the initial ones.
    pub transitions: Vec<Transition<'src>>,
}

#[derive(Default)]
pub struct State<'src> {
    pub name: &'src str,
    /// Whether the state is declared or part of a transition. Otherwise, it is only known from a
    /// property like a flag, which is most likely a typo.
    pub declared: bool,
    pub stereotypes: Vec<&'src str>,
    pub flags: Vec<&'src str>,
    pub entry: Vec<Behavior<'src>>,
    pub exit: Vec<Behavior<'src>>,
    /// The content of a composite state.
    pub machine: Option<Machine<'src>>,
}

/// The actions of a single `entry` or `exit` line.
pub struct Behavior<'src> {
    pub actions: Vec<&'src str>,
    pub guard: Option<Guard<'src>>,
}

pub struct Transition<'src> {
    /// The name of a state or [`INITIAL_OR_FINAL`].
    pub source: &'src str,
    /// The name of a state or [`INITIAL_OR_FINAL`].
    pub target: &'src str,
    /// Whether the state stays active, without running its entry and exit actions.
    pub internal: bool,
    pub trigger: Trigger<'src>,
    pub actions: Vec<&'src str>,
    pub guard: Option<Guard<'src>>,
}

impl Machine<'_> {
    /// Whether any state in here has the flag, no matter how deeply nested it is.
    pub fn has_flag(&self, flag: &str) -> bool {
        self.regions.iter().any(|region| region.has_flag(flag))
    }
}

impl<'src> Region<'src> {
    /// Whether any state in here has the flag, no matter how deeply nested it is.
    pub fn has_flag(&self, flag: &str) -> bool {
        self.states
            .iter()
            .any(|state| state.flags.contains(&flag) || state.contains_flag(flag))
    }

    /// The transitions which lead to the initial state. A valid region has exactly one.
    pub fn initial_transitions(&self) -> impl Iterator<Item = &Transition<'src>> {
        let is_initial = |transition: &&Transition| transition.source == INITIAL_OR_FINAL;
        self.transitions.iter().filter(is_initial)
    }

    /// All transitions which are not initial.
    pub fn state_transitions(&self) -> impl Iterator<Item = &Transition<'src>> {
        let has_source = |transition: &&Transition| transition.source != INITIAL_OR_FINAL;
        self.transitions.iter().filter(has_source)
    }
}

impl State<'_> {
    /// Whether this is a composite state with a state in it that has the flag.
    pub fn contains_flag(&self, flag: &str) -> bool {
        self.machine
            .as_ref()
            .is_some_and(|machine| machine.has_flag(flag))
    }
}

impl Behavior<'_> {
    pub fn defers(&self) -> bool {
        self.actions.contains(&"defer")
    }
}

impl Transition<'_> {
    /// `defer` is not an action of the user, but tells the state machine to keep the event.
    pub fn defers(&self) -> bool {
        self.actions.contains(&"defer")
    }
}

/// Writes the transition as in the diagram, but without its formatting.
impl Display for Transition<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let mut label = String::new();
        if self.internal {
            label += "-";
        }
        label += match self.trigger {
            Trigger::Anonymous => "",
            Trigger::Any => "*",
            Trigger::Named(path) => path,
        };
        if !self.actions.is_empty() {
            label += &format!(" / {}", self.actions.join(", "));
        }
        if let Some(guard) = &self.guard {
            label += &format!(" [{}]", format_guard(guard, &|name| name.into()));
        }

        write!(formatter, "{} -> {}", self.source, self.target)?;
        match label.trim() {
            "" => Ok(()),
            label => write!(formatter, " : {label}"),
        }
    }
}

/// Formats a guard with the operators of PlantUML, which are the same in Rust. `name` is used for all
/// names in it.
pub fn format_guard(guard: &Guard, name: &dyn Fn(&str) -> String) -> String {
    let operand = |guard: &Guard, needs_parentheses: bool| {
        let operand = format_guard(guard, name);
        if needs_parentheses {
            format!("({operand})")
        } else {
            operand
        }
    };
    let join = |guards: &[Guard], operator: &str, needs_parentheses: fn(&Guard) -> bool| {
        let operands: Vec<String> = guards
            .iter()
            .map(|guard| operand(guard, needs_parentheses(guard)))
            .collect();
        operands.join(operator)
    };
    match guard {
        Guard::Named(path) => name(path),
        Guard::Not(guard) => {
            let needs_parentheses = matches!(**guard, Guard::And(_) | Guard::Or(_));
            format!("!{}", operand(guard, needs_parentheses))
        }
        Guard::And(guards) => join(guards, " && ", |guard| matches!(guard, Guard::Or(_))),
        Guard::Or(guards) => join(guards, " || ", |_| false),
    }
}

/// The last part of the path of an event, e.g. `Play` for `events::Play`.
pub fn event_name(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}
