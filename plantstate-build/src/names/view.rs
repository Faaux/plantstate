//! The data for the templates. Everything that is easier to decide in Rust than in a template is
//! decided here, so the structs follow the generated code and not the diagram.

use plantstate_puml::Trigger;
use serde::Serialize;

use super::{
    Api, Scope, ancestor, dispatch_method, flag_method, payload_path, region_field,
    resolve_function,
};
use crate::GenerationError;
use crate::model::{self, event_name, format_guard};

#[derive(Serialize)]
pub struct Diagram<'src> {
    name: &'src str,
    api: Api,
    api_module: String,
    payloads: String,
    all_events: Vec<Event<'src>>,
    all_flags: Vec<Flag<'src>>,
    flag_count: usize,
    root: Machine<'src>,
}

#[derive(Serialize)]
struct Flag<'src> {
    name: &'src str,
    method: String,
}

#[derive(Serialize)]
struct Event<'src> {
    /// The name of the enum variant.
    name: &'src str,
    /// The path of the type.
    path: String,
    alias: String,
}

struct Symbols<'a, 'src> {
    events: &'a [Event<'src>],
    flags: &'a [Flag<'src>],
}

/// The root or a composite state.
#[derive(Serialize)]
struct Machine<'src> {
    name: &'src str,
    module: String,
    internal: String,
    diagram_path: String,
    user_path: String,
    states_type: String,
    /// All states without a body, the others are in `composites`.
    simple_states: Vec<State<'src>>,
    composites: Vec<Machine<'src>>,
    regions: Vec<Region<'src>>,
    exit_order: Vec<String>,
    entry: Vec<Behavior>,
    exit: Vec<Behavior>,
    own_flags: Vec<usize>,
    flags: Vec<MachineFlag>,
}

/// A flag of at least one state within a state machine.
#[derive(Serialize)]
struct MachineFlag {
    method: String,
    regions: Vec<String>,
}

#[derive(Serialize)]
struct State<'src> {
    name: &'src str,
    entry: Vec<Behavior>,
    exit: Vec<Behavior>,
    own_flags: Vec<usize>,
}

/// The strings in here are Rust code and not just parts of the diagram, so they have to be owned.
#[derive(Serialize)]
struct Behavior {
    condition: Option<String>,
    actions: Vec<String>,
}

#[derive(Serialize)]
struct Region<'src> {
    region_type: String,
    field: String,
    states: Vec<&'src str>,
    /// The subset of `states` which are machines themselves.
    composite_names: Vec<&'src str>,
    initial: &'src str,
    dispatch_entries: Vec<DispatchEntry<'src>>,
    flags: Vec<RegionFlag<'src>>,
}

#[derive(Serialize)]
struct RegionFlag<'src> {
    method: String,
    /// States with this flag.
    states: Vec<&'src str>,
    /// Composite states which do not have this flag, but contain a state which does.
    composite_names: Vec<&'src str>,
}

/// An entry of the dispatch table: everything that can happen for one state and event.
#[derive(Serialize)]
struct DispatchEntry<'src> {
    method: String,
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
    pub(super) fn new(
        diagram: &model::Diagram<'src>,
        api: Api,
        module: String,
        mut scope: Scope,
    ) -> Result<Self, GenerationError> {
        let mut aliases = Scope::default();
        for path in &diagram.events {
            aliases.reserve(path.split("::").next().unwrap());
        }
        let all_events: Vec<_> = diagram
            .events
            .iter()
            .map(|&path| {
                let name = event_name(path);
                Event {
                    name,
                    path: payload_path(path),
                    alias: aliases.allocate_type(format!("{name}Payload")),
                }
            })
            .collect();
        // A flag's method must have the same name in every machine that propagates it.
        let mut methods = Scope::default();
        let mut all_flags = Vec::new();
        for &name in &diagram.flags {
            let method = flag_method(name);
            methods.require(&method, format!("accessor for flag `{name}`"))?;
            all_flags.push(Flag { name, method });
        }
        let symbols = Symbols {
            events: &all_events,
            flags: &all_flags,
        };
        let root = Machine::new(&symbols, &diagram.root, module, &mut scope, 1)?;
        Ok(Self {
            name: diagram.name,
            api,
            // Private helpers yield to public composite modules such as `Api`.
            api_module: scope.allocate("api".into()),
            payloads: scope.allocate("payloads".into()),
            all_events,
            root,
            flag_count: all_flags.len(),
            all_flags,
        })
    }
}

impl<'src> Machine<'src> {
    /// `depth` counts public machine modules, excluding the private implementation module.
    fn new(
        symbols: &Symbols<'_, 'src>,
        machine: &model::Machine<'src>,
        module: String,
        scope: &mut Scope,
        depth: usize,
    ) -> Result<Self, GenerationError> {
        let states_type = format!("{}States", machine.name);
        scope.require(&states_type, "generated states type")?;
        let mut simple_states = Vec::new();
        let mut composites = Vec::new();
        for state in machine.regions.iter().flat_map(|region| &region.states) {
            let own_flags = symbols
                .flags
                .iter()
                .enumerate()
                .filter_map(|(index, flag)| state.flags.contains(&flag.name).then_some(index))
                .collect();
            match &state.machine {
                Some(machine) => composites.push(Self {
                    entry: behaviors(&state.entry, depth + 1),
                    exit: behaviors(&state.exit, depth + 1),
                    own_flags,
                    ..Self::new(
                        symbols,
                        machine,
                        scope.module(machine.name)?,
                        &mut Scope::default(),
                        depth + 1,
                    )?
                }),
                None => simple_states.push(State {
                    name: state.name,
                    entry: behaviors(&state.entry, depth),
                    exit: behaviors(&state.exit, depth),
                    own_flags,
                }),
            }
        }

        let regions = machine.regions.iter();
        Ok(Self {
            name: machine.name,
            module,
            internal: scope.allocate("internal".into()),
            diagram_path: ancestor(depth),
            user_path: ancestor(depth + 1),
            states_type,
            simple_states,
            composites,
            regions: regions
                .enumerate()
                .map(|(index, region)| Region::new(symbols, machine.name, index, region, depth))
                .collect(),
            exit_order: (0..machine.regions.len()).rev().map(region_field).collect(),
            entry: Vec::new(),
            exit: Vec::new(),
            own_flags: Vec::new(),
            flags: machine_flags(symbols.flags, machine),
        })
    }
}

impl<'src> Region<'src> {
    fn new(
        symbols: &Symbols<'_, 'src>,
        machine: &str,
        index: usize,
        region: &model::Region<'src>,
        depth: usize,
    ) -> Self {
        let initial = region.initial_transitions().next();
        let flags = region_flags(symbols.flags, region);
        let mut methods = Scope::default();
        for flag in &flags {
            methods.reserve(&flag.method);
        }
        Self {
            region_type: format!("{machine}Region{index}"),
            field: region_field(index),
            states: names(region, |_| true),
            composite_names: names(region, |state| state.machine.is_some()),
            initial: initial.expect("the diagram has been validated").target,
            dispatch_entries: dispatch_entries(symbols.events, region, depth, methods),
            flags,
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

fn machine_flags(flags: &[Flag], machine: &model::Machine) -> Vec<MachineFlag> {
    let flags = flags.iter().map(|flag| MachineFlag {
        method: flag.method.clone(),
        regions: (0..machine.regions.len())
            .filter(|&index| machine.regions[index].has_flag(flag.name))
            .map(region_field)
            .collect(),
    });
    flags.filter(|flag| !flag.regions.is_empty()).collect()
}

fn region_flags<'src>(flags: &[Flag], region: &model::Region<'src>) -> Vec<RegionFlag<'src>> {
    let flags = flags.iter().filter(|flag| region.has_flag(flag.name));
    flags
        .map(|flag| RegionFlag {
            method: flag.method.clone(),
            states: names(region, |state| state.flags.contains(&flag.name)),
            composite_names: names(region, |state| {
                !state.flags.contains(&flag.name) && state.contains_flag(flag.name)
            }),
        })
        .collect()
}

/// Builds the dispatch table.
fn dispatch_entries<'src>(
    events: &[Event<'src>],
    region: &model::Region<'src>,
    depth: usize,
    mut methods: Scope,
) -> Vec<DispatchEntry<'src>> {
    let mut dispatch_entries = Vec::new();
    for transition in region.state_transitions() {
        // Without a single type of event, guards and actions get the enum instead of its payload.
        let (matching, argument) = match &transition.trigger {
            Trigger::Anonymous => {
                let dispatch_entry = find_or_add(
                    &mut dispatch_entries,
                    &mut methods,
                    transition.source,
                    "NoEvent",
                    None,
                );
                dispatch_entry.add(transition, "event", depth);
                continue;
            }
            Trigger::Any => (events, "event"),
            Trigger::Named(path) => {
                let name = event_name(path);
                let event = events
                    .iter()
                    .find(|event| event.name == name)
                    .expect("all events are collected");
                (std::slice::from_ref(event), "payload")
            }
        };
        for event in matching {
            let dispatch_entry = find_or_add(
                &mut dispatch_entries,
                &mut methods,
                transition.source,
                event.name,
                Some(event.alias.clone()),
            );
            dispatch_entry.add(transition, argument, depth);
        }
    }
    dispatch_entries
}

/// Returns the entry for the state and event, which is added if there is none yet.
fn find_or_add<'a, 'src>(
    dispatch_entries: &'a mut Vec<DispatchEntry<'src>>,
    methods: &mut Scope,
    state: &'src str,
    event: &'src str,
    payload: Option<String>,
) -> &'a mut DispatchEntry<'src> {
    let index = dispatch_entries
        .iter()
        .position(|dispatch_entry| dispatch_entry.state == state && dispatch_entry.event == event);
    let index = index.unwrap_or_else(|| {
        dispatch_entries.push(DispatchEntry {
            method: methods.allocate(dispatch_method(state, event)),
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
            condition: transition.guard.as_ref().map(|guard| {
                format_guard(guard, &|path| {
                    let path = resolve_function(path, depth);
                    format!("callback::guard({path}, context, {argument}, queue, flags)")
                })
            }),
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
        condition: behavior.guard.as_ref().map(|guard| {
            format_guard(guard, &|path| {
                let path = resolve_function(path, depth);
                format!("callback::StateGuard::test({path}, context, event, flags)")
            })
        }),
        actions: resolve_all(&behavior.actions, depth),
    });
    behaviors.collect()
}

fn resolve_all(paths: &[&str], depth: usize) -> Vec<String> {
    paths
        .iter()
        .map(|path| resolve_function(path, depth))
        .collect()
}
