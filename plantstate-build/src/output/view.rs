//! The data for the templates. Everything that is easier to decide in Rust than in a template is
//! decided here, so the structs follow the generated code and not the diagram.

use plantstate_puml::{Guard, Trigger};
use serde::Serialize;

use super::names::resolve;
use crate::model::{self, event_name, format_guard};

#[derive(Serialize)]
pub struct Diagram<'src> {
    name: &'src str,
    all_events: Vec<Event<'src>>,
    all_flags: Vec<&'src str>,
    root: Machine<'src>,
}

#[derive(Serialize)]
struct Event<'src> {
    /// The name of the enum variant.
    name: &'src str,
    /// The path of the type.
    path: String,
}

/// The root or a composite state.
#[derive(Serialize)]
struct Machine<'src> {
    name: &'src str,
    /// All states without a body, the others are in `composites`.
    simple_states: Vec<State<'src>>,
    composites: Vec<Machine<'src>>,
    regions: Vec<Region<'src>>,
    /// The indices of the regions, bottom to top.
    exit_order: Vec<usize>,
    entry: Vec<Behavior>,
    exit: Vec<Behavior>,
    flags: Vec<MachineFlag<'src>>,
}

/// A flag of at least one state within a state machine.
#[derive(Serialize)]
struct MachineFlag<'src> {
    name: &'src str,
    /// The indices of all regions which have such a state.
    regions: Vec<usize>,
}

#[derive(Serialize)]
struct State<'src> {
    name: &'src str,
    entry: Vec<Behavior>,
    exit: Vec<Behavior>,
}

/// The strings in here are Rust code and not just parts of the diagram, so they have to be owned.
#[derive(Serialize)]
struct Behavior {
    condition: Option<String>,
    actions: Vec<String>,
}

#[derive(Serialize)]
struct Region<'src> {
    states: Vec<&'src str>,
    /// The subset of `states` which are machines themselves.
    composite_names: Vec<&'src str>,
    initial: &'src str,
    dispatch_entries: Vec<DispatchEntry<'src>>,
    flags: Vec<RegionFlag<'src>>,
}

#[derive(Serialize)]
struct RegionFlag<'src> {
    name: &'src str,
    /// States with this flag.
    states: Vec<&'src str>,
    /// Composite states which do not have this flag, but contain a state which does.
    composite_names: Vec<&'src str>,
}

/// An entry of the dispatch table: everything that can happen for one state and event.
#[derive(Serialize)]
struct DispatchEntry<'src> {
    state: &'src str,
    /// The name of the enum variant.
    event: &'src str,
    /// The path of the type within the variant. There is none for anonymous transitions.
    payload: Option<String>,
    /// In the order of the diagram. Only the last one can be without a condition.
    transitions: Vec<Transition<'src>>,
    /// Transitions after one without a condition.
    unreachable: Vec<String>,
    can_reject: bool,
}

#[derive(Serialize)]
struct Transition<'src> {
    /// The line in the diagram.
    diagram_line: String,
    condition: Option<String>,
    actions: Vec<String>,
    /// The variable passed to the actions.
    argument: &'static str,
    internal: bool,
    target: &'src str,
    reaction: &'static str,
}

impl<'src> Diagram<'src> {
    pub fn new(diagram: &model::Diagram<'src>) -> Self {
        let event = |path: &&'src str| Event {
            name: event_name(path),
            path: resolve(path, 1),
        };
        Self {
            name: diagram.name,
            all_events: diagram.events.iter().map(event).collect(),
            all_flags: diagram.flags.clone(),
            root: Machine::new(diagram, &diagram.root, 1),
        }
    }
}

impl<'src> Machine<'src> {
    /// `depth` is the number of modules between this state machine and the module of the user.
    fn new(diagram: &model::Diagram<'src>, machine: &model::Machine<'src>, depth: usize) -> Self {
        let mut simple_states = Vec::new();
        let mut composites = Vec::new();
        for state in machine.regions.iter().flat_map(|region| &region.states) {
            match &state.machine {
                Some(machine) => composites.push(Self {
                    entry: behaviors(&state.entry, depth + 1),
                    exit: behaviors(&state.exit, depth + 1),
                    ..Self::new(diagram, machine, depth + 1)
                }),
                None => simple_states.push(State {
                    name: state.name,
                    entry: behaviors(&state.entry, depth),
                    exit: behaviors(&state.exit, depth),
                }),
            }
        }

        let regions = machine.regions.iter();
        Self {
            name: machine.name,
            simple_states,
            composites,
            regions: regions
                .map(|region| Region::new(diagram, region, depth))
                .collect(),
            exit_order: (0..machine.regions.len()).rev().collect(),
            entry: Vec::new(),
            exit: Vec::new(),
            flags: machine_flags(diagram, machine),
        }
    }
}

impl<'src> Region<'src> {
    fn new(diagram: &model::Diagram<'src>, region: &model::Region<'src>, depth: usize) -> Self {
        let initial = region.initial_transitions().next();
        Self {
            states: names(region, |_| true),
            composite_names: names(region, |state| state.machine.is_some()),
            initial: initial.expect("the diagram has been validated").target,
            dispatch_entries: dispatch_entries(diagram, region, depth),
            flags: region_flags(diagram, region),
        }
    }
}

/// Returns the names of all states for which `filter` is true.
fn names<'src>(
    region: &model::Region<'src>,
    filter: impl Fn(&model::State) -> bool,
) -> Vec<&'src str> {
    let states = region.states.iter().filter(|state| filter(state));
    states.map(|state| state.name).collect()
}

fn machine_flags<'src>(
    diagram: &model::Diagram<'src>,
    machine: &model::Machine<'src>,
) -> Vec<MachineFlag<'src>> {
    let flags = diagram.flags.iter().map(|&name| MachineFlag {
        name,
        regions: (0..machine.regions.len())
            .filter(|&index| machine.regions[index].has_flag(name))
            .collect(),
    });
    flags.filter(|flag| !flag.regions.is_empty()).collect()
}

fn region_flags<'src>(
    diagram: &model::Diagram<'src>,
    region: &model::Region<'src>,
) -> Vec<RegionFlag<'src>> {
    let flags = diagram.flags.iter().filter(|name| region.has_flag(name));
    flags
        .map(|&name| RegionFlag {
            name,
            states: names(region, |state| state.flags.contains(&name)),
            composite_names: names(region, |state| {
                !state.flags.contains(&name) && state.contains_flag(name)
            }),
        })
        .collect()
}

/// Builds the dispatch table.
fn dispatch_entries<'src>(
    diagram: &model::Diagram<'src>,
    region: &model::Region<'src>,
    depth: usize,
) -> Vec<DispatchEntry<'src>> {
    let mut dispatch_entries = Vec::new();
    for transition in region.state_transitions() {
        // Without a single type of event, guards and actions get the enum instead of its payload.
        let (paths, argument) = match &transition.trigger {
            Trigger::Anonymous => {
                let dispatch_entry =
                    find_or_add(&mut dispatch_entries, transition.source, "NoEvent", None);
                dispatch_entry.add(transition, "event", depth);
                continue;
            }
            Trigger::Any => (diagram.events.as_slice(), "event"),
            Trigger::Named(path) => (std::slice::from_ref(path), "payload"),
        };
        for path in paths {
            let payload = Some(resolve(path, depth));
            let dispatch_entry = find_or_add(
                &mut dispatch_entries,
                transition.source,
                event_name(path),
                payload,
            );
            dispatch_entry.add(transition, argument, depth);
        }
    }
    dispatch_entries
}

/// Returns the entry for the state and event, which is added if there is none yet.
fn find_or_add<'a, 'src>(
    dispatch_entries: &'a mut Vec<DispatchEntry<'src>>,
    state: &'src str,
    event: &'src str,
    payload: Option<String>,
) -> &'a mut DispatchEntry<'src> {
    let index = dispatch_entries
        .iter()
        .position(|dispatch_entry| dispatch_entry.state == state && dispatch_entry.event == event);
    let index = index.unwrap_or_else(|| {
        dispatch_entries.push(DispatchEntry {
            state,
            event,
            payload,
            transitions: Vec::new(),
            unreachable: Vec::new(),
            can_reject: true,
        });
        dispatch_entries.len() - 1
    });
    &mut dispatch_entries[index]
}

impl<'src> DispatchEntry<'src> {
    fn add(&mut self, transition: &model::Transition<'src>, argument: &'static str, depth: usize) {
        if !self.can_reject {
            self.unreachable.push(transition.to_string());
            return;
        }
        self.can_reject = transition.guard.is_some();

        let (actions, reaction) = if transition.defers() {
            (Vec::new(), "DEFERRED")
        } else {
            (resolve_all(&transition.actions, depth), "HANDLED")
        };
        self.transitions.push(Transition {
            diagram_line: transition.to_string(),
            condition: condition(transition.guard.as_ref(), argument, depth),
            actions,
            argument,
            internal: transition.internal,
            target: transition.target,
            reaction,
        });
    }
}

fn behaviors(behaviors: &[model::Behavior], depth: usize) -> Vec<Behavior> {
    let behaviors = behaviors.iter().map(|behavior| Behavior {
        condition: condition(behavior.guard.as_ref(), "event", depth),
        actions: resolve_all(&behavior.actions, depth),
    });
    behaviors.collect()
}

fn resolve_all(paths: &[&str], depth: usize) -> Vec<String> {
    paths.iter().map(|path| resolve(path, depth)).collect()
}

/// Returns the Rust expression for a guard. `argument` is the variable passed to all functions in it.
fn condition(guard: Option<&Guard>, argument: &str, depth: usize) -> Option<String> {
    let call = |path: &str| format!("{}(context, {argument})", resolve(path, depth));
    guard.map(|guard| format_guard(guard, &call))
}
