//! The V1 template view. Resolve identifiers and callback paths before rendering.

use plantstate_puml::Trigger;
use serde::Serialize;

use super::{MachineNames, Scope, payload_path, reserved, resolve_function, snake_case};
use crate::model::{self, event_name, format_guard};

#[derive(Serialize)]
pub struct Diagram<'src> {
    name: &'src str,
    version: &'static str,
    payloads: String,
    events: Vec<Event<'src>>,
    flags: &'src [&'src str],
    flag_count: usize,
    pub root: Machine<'src>,
}

#[derive(Serialize)]
struct Event<'src> {
    name: &'src str,
    path: String,
    alias: String,
}

#[derive(Serialize)]
pub struct Machine<'src> {
    root_machine: bool,
    module: String,
    pub path: String,
    pub children: Vec<Machine<'src>>,
    state: State,
    regions: Vec<Region<'src>>,
}

#[derive(Serialize, Default)]
struct State {
    ty: String,
    flags: Vec<usize>,
    entry: Vec<Behavior>,
    exit: Vec<Behavior>,
}

#[derive(Serialize)]
struct Behavior {
    condition: Option<String>,
    actions: Vec<String>,
}

#[derive(Serialize)]
struct Region<'src> {
    ty: String,
    field: String,
    variants: Vec<Variant<'src>>,
    initial: String,
    visit: bool,
    entries: Vec<Entry<'src>>,
}

#[derive(Serialize)]
struct Variant<'src> {
    name: &'src str,
    composite: Option<String>,
    leaf: Option<State>,
}

impl Variant<'_> {
    fn constructor(&self) -> String {
        match &self.composite {
            Some(ty) => format!("{}({ty}::INITIAL)", self.name),
            None => self.name.into(),
        }
    }
}

#[derive(Serialize)]
struct Entry<'src> {
    source: String,
    event: &'src str,
    payload: bool,
    transitions: Vec<Transition>,
    can_reject: bool,
    unreachable: Vec<String>,
}

#[derive(Serialize)]
struct Transition {
    line: String,
    condition: Option<String>,
    actions: Vec<String>,
    argument: &'static str,
    internal: bool,
    deferred: bool,
    target: String,
}

impl<'src> Diagram<'src> {
    pub fn new(diagram: &'src model::Diagram<'src>, mut names: MachineNames) -> Self {
        let mut aliases = Scope::default();
        for path in &diagram.events {
            let first = path.split_once("::").map_or(*path, |(first, _)| first);
            aliases.reserve(first);
        }
        let events = diagram
            .events
            .iter()
            .map(|path| {
                let name = event_name(path);
                Event {
                    name,
                    path: payload_path(path),
                    alias: aliases.allocate_type(format!("{name}Payload")),
                }
            })
            .collect();
        let payloads = names.scope.allocate("payloads".into());
        let root = Machine::new(diagram, &diagram.root, names, diagram.name.into(), None, 1);
        Self {
            name: diagram.name,
            version: env!("CARGO_PKG_VERSION"),
            payloads,
            events,
            flags: &diagram.flags,
            flag_count: diagram.flags.len(),
            root,
        }
    }
}

impl<'src> Machine<'src> {
    fn new(
        diagram: &model::Diagram<'src>,
        machine: &model::Machine<'src>,
        mut names: MachineNames,
        path: String,
        source: Option<&model::State>,
        depth: usize,
    ) -> Self {
        let state = match source {
            Some(source) => State::new(diagram, source, names.ty, depth),
            None => State {
                ty: names.ty,
                ..State::default()
            },
        };
        let mut children = Vec::new();
        let mut regions = Vec::new();
        let mut fields = Scope::default();
        for region in &machine.regions {
            let mut variants = Vec::new();
            for source in &region.states {
                let mut variant = Variant {
                    name: source.name,
                    composite: None,
                    leaf: None,
                };
                if let Some(child) = &source.machine {
                    let child_names = names
                        .children
                        .remove(child.name)
                        .expect("validated composite");
                    variant.composite = Some(format!("{}::{}", child_names.module, child_names.ty));
                    let child_path = format!("{path}/{}", child_names.module);
                    children.push(Self::new(
                        diagram,
                        child,
                        child_names,
                        child_path,
                        Some(source),
                        depth + 1,
                    ));
                } else if let Some(ty) = names.markers.remove(source.name) {
                    variant.leaf = Some(State::new(diagram, source, ty, depth));
                }
                variants.push(variant);
            }
            let initial = region
                .initial_transitions()
                .next()
                .expect("validated initial state")
                .target;
            let ty = names.scope.allocate_type(format!("{initial}Region"));
            regions.push(Region {
                field: fields.allocate(snake_case(&ty)),
                ty,
                initial: variant(&variants, initial).constructor(),
                visit: variants
                    .iter()
                    .any(|v| v.composite.is_some() || v.leaf.is_some()),
                entries: entries(diagram, region, &variants, depth),
                variants,
            });
        }
        Self {
            root_machine: depth == 1,
            module: names.module,
            path,
            children,
            state,
            regions,
        }
    }
}

fn variant<'a, 'src>(variants: &'a [Variant<'src>], name: &str) -> &'a Variant<'src> {
    variants
        .iter()
        .find(|v| v.name == name)
        .expect("validated state")
}

impl State {
    fn new(diagram: &model::Diagram, state: &model::State, ty: String, depth: usize) -> Self {
        let behaviors = |items: &[model::Behavior]| {
            items
                .iter()
                .map(|item| Behavior {
                    condition: item
                        .guard
                        .as_ref()
                        .map(|guard| condition(guard, "event", depth)),
                    actions: actions(&item.actions, depth),
                })
                .collect()
        };
        Self {
            ty,
            flags: diagram
                .flags
                .iter()
                .enumerate()
                .filter_map(|(i, flag)| state.flags.contains(flag).then_some(i))
                .collect(),
            entry: behaviors(&state.entry),
            exit: behaviors(&state.exit),
        }
    }
}

/// Expand wildcards in place so named and wildcard guards retain diagram priority.
fn entries<'src>(
    diagram: &model::Diagram<'src>,
    region: &model::Region<'src>,
    variants: &[Variant<'src>],
    depth: usize,
) -> Vec<Entry<'src>> {
    let mut entries = Vec::<Entry>::new();
    for transition in region.state_transitions() {
        let mut add = |event, argument| {
            let source = transition.source;
            let index = entries
                .iter()
                .position(|item| item.source == source && item.event == event)
                .unwrap_or_else(|| {
                    entries.push(Entry {
                        source: source.into(),
                        event,
                        payload: event != reserved::EVENT,
                        transitions: Vec::new(),
                        can_reject: true,
                        unreachable: Vec::new(),
                    });
                    entries.len() - 1
                });
            let entry = &mut entries[index];
            if !entry.can_reject {
                entry.unreachable.push(transition.to_string());
                return;
            }
            entry.can_reject = transition.guard.is_some();
            entry.transitions.push(Transition {
                line: transition.to_string(),
                condition: transition
                    .guard
                    .as_ref()
                    .map(|guard| condition(guard, argument, depth)),
                actions: if transition.defers() {
                    Vec::new()
                } else {
                    actions(&transition.actions, depth)
                },
                argument,
                internal: transition.internal,
                deferred: transition.defers(),
                target: variant(variants, transition.target).constructor(),
            });
        };
        match transition.trigger {
            Trigger::Anonymous => add(reserved::EVENT, "event"),
            Trigger::Named(path) => add(event_name(path), "payload"),
            Trigger::Any => {
                for path in &diagram.events {
                    add(event_name(path), "event");
                }
            }
        }
    }
    for entry in &mut entries {
        if variant(variants, &entry.source).composite.is_some() {
            entry.source.push_str("(_)");
        }
    }
    entries
}

fn condition(guard: &plantstate_puml::Guard, argument: &str, depth: usize) -> String {
    format_guard(guard, &|path| {
        let path = resolve_function(path, depth);
        format!("guard({path}, {argument}, frame)")
    })
}

fn actions(paths: &[&str], depth: usize) -> Vec<String> {
    paths
        .iter()
        .map(|path| resolve_function(path, depth))
        .collect()
}
