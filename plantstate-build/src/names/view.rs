//! The V1 template view. Resolve identifiers and callback paths before rendering.

use std::collections::HashSet;

use plantstate_puml::Trigger;
use serde::Serialize;

use super::{Callbacks, MachineNames, Scope, payload_path, reserved, snake_case};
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
    user: String,
    user_import: String,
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
    dispatch: Dispatch<'src>,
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
struct Dispatch<'src> {
    transitions: Vec<Transition<'src>>,
    rejections: Vec<Pattern<'src>>,
}

#[derive(Serialize)]
struct Pattern<'src> {
    source: String,
    event: Option<&'src str>,
    payload: bool,
}

#[derive(Serialize)]
struct Transition<'src> {
    pattern: Pattern<'src>,
    unreachable: bool,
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
        let root = Machine::new(diagram, &diagram.root, names, diagram.name.into(), None);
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
        parent: Option<(&model::State, Callbacks)>,
    ) -> Self {
        let user = names.scope.allocate("user".into());
        let callbacks = Callbacks {
            user: &user,
            depth: parent.map_or(1, |(_, scope)| scope.depth + 1),
        };
        let user_import = match parent {
            Some((_, scope)) if scope.user != user => format!("{} as {user}", scope.user),
            _ => user.clone(),
        };
        let state = match parent {
            Some((source, _)) => State::new(diagram, source, names.ty, callbacks),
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
                        Some((source, callbacks)),
                    ));
                } else if let Some(ty) = names.markers.remove(source.name) {
                    variant.leaf = Some(State::new(diagram, source, ty, callbacks));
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
                dispatch: dispatch(diagram, region, &variants, callbacks),
                variants,
            });
        }
        Self {
            root_machine: parent.is_none(),
            user,
            user_import,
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
    fn new(
        diagram: &model::Diagram,
        state: &model::State,
        ty: String,
        callbacks: Callbacks,
    ) -> Self {
        let behaviors = |items: &[model::Behavior]| {
            items
                .iter()
                .map(|item| Behavior {
                    condition: item
                        .guard
                        .as_ref()
                        .map(|guard| condition(guard, "event", callbacks)),
                    actions: actions(&item.actions, callbacks),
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

fn dispatch<'src>(
    diagram: &model::Diagram<'src>,
    region: &model::Region<'src>,
    variants: &[Variant<'src>],
    callbacks: Callbacks,
) -> Dispatch<'src> {
    let pattern = |source: &str, trigger| Pattern {
        source: if variant(variants, source).composite.is_some() {
            format!("{source}(_)")
        } else {
            source.into()
        },
        event: match trigger {
            Trigger::Anonymous => Some(reserved::EVENT),
            Trigger::Named(path) => Some(event_name(path)),
            Trigger::Any => None,
        },
        payload: matches!(trigger, Trigger::Named(_)),
    };
    let mut covered = HashSet::new();
    let mut guarded = Vec::new();
    let mut transitions = Vec::new();
    for transition in region.state_transitions() {
        let source = transition.source;
        let trigger = transition.trigger;
        let unreachable = covers(&covered, source, trigger, &diagram.events);
        if !unreachable {
            if transition.guard.is_none() {
                covered.insert((source, trigger));
            } else if !guarded.contains(&(source, trigger)) {
                guarded.push((source, trigger));
            }
        }
        let pattern = pattern(source, trigger);
        let argument = if pattern.payload { "payload" } else { "event" };
        transitions.push(Transition {
            pattern,
            unreachable,
            line: transition.to_string(),
            condition: transition
                .guard
                .as_ref()
                .map(|guard| condition(guard, argument, callbacks)),
            actions: if transition.defers() {
                Vec::new()
            } else {
                actions(&transition.actions, callbacks)
            },
            argument,
            internal: transition.internal,
            deferred: transition.defers(),
            target: variant(variants, transition.target).constructor(),
        });
    }

    // Only reject after all guards have failed. One wildcard covers all named rejections.
    let mut rejections = Vec::new();
    for &(source, trigger) in &guarded {
        if matches!(trigger, Trigger::Named(_)) && guarded.contains(&(source, Trigger::Any)) {
            continue;
        }
        if !covers(&covered, source, trigger, &diagram.events) {
            rejections.push(pattern(source, trigger));
        }
    }
    Dispatch {
        transitions,
        rejections,
    }
}

fn covers<'src>(
    covered: &HashSet<(&'src str, Trigger<'src>)>,
    source: &'src str,
    trigger: Trigger<'src>,
    events: &[&'src str],
) -> bool {
    covered.contains(&(source, trigger))
        || match trigger {
            Trigger::Anonymous => false,
            Trigger::Named(_) => covered.contains(&(source, Trigger::Any)),
            Trigger::Any => events
                .iter()
                .all(|path| covered.contains(&(source, Trigger::Named(path)))),
        }
}

fn condition(guard: &plantstate_puml::Guard, argument: &str, callbacks: Callbacks) -> String {
    format_guard(guard, &|path| {
        let path = callbacks.resolve(path);
        format!("guard({path}, {argument}, frame)")
    })
}

fn actions(paths: &[&str], callbacks: Callbacks) -> Vec<String> {
    paths.iter().map(|path| callbacks.resolve(path)).collect()
}
