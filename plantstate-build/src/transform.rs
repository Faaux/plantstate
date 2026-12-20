//! Phase 2: turns the syntax tree into the model.
//!
//! This never fails, problems are left for the validation to find.

use std::collections::BTreeSet;

use plantstate_puml::{BehaviorKind, Endpoint, Statement, TransitionKind, Trigger};

use crate::model::{Behavior, Diagram, INITIAL_OR_FINAL, Machine, Region, State, Transition};

pub fn transform<'src>(syntax_tree: &plantstate_puml::Diagram<'src>) -> Diagram<'src> {
    let root = machine(syntax_tree.name, root_regions(syntax_tree));

    let mut events = BTreeSet::new();
    let mut flags = BTreeSet::new();
    collect_names(&root, &mut events, &mut flags);

    Diagram {
        name: syntax_tree.name,
        events: events.into_iter().collect(),
        flags: flags.into_iter().collect(),
        root,
    }
}

/// Returns the regions of the root. A single composite state around everything is folded away.
fn root_regions<'a, 'src>(
    syntax_tree: &'a plantstate_puml::Diagram<'src>,
) -> &'a [plantstate_puml::Region<'src>] {
    if let [region] = syntax_tree.regions.as_slice()
        && let [Statement::State(state)] = region.statements.as_slice()
        && !state.regions.is_empty()
    {
        &state.regions
    } else {
        &syntax_tree.regions
    }
}

fn machine<'src>(name: &'src str, regions: &[plantstate_puml::Region<'src>]) -> Machine<'src> {
    Machine {
        name,
        regions: regions.iter().map(region).collect(),
    }
}

fn region<'src>(region: &plantstate_puml::Region<'src>) -> Region<'src> {
    let mut states = Vec::new();
    let mut transitions = Vec::new();

    for statement in &region.statements {
        match statement {
            Statement::Transition(statement) => {
                let transition = transition(statement);
                for name in [transition.source, transition.target] {
                    if name != INITIAL_OR_FINAL {
                        find_or_add(&mut states, name).declared = true;
                    }
                }
                transitions.push(transition);
            }
            Statement::State(declaration) => declare_state(&mut states, declaration),
            Statement::Flag(_) | Statement::Behavior(_) | Statement::Description(_) => {}
        }
    }

    // Properties can be written before their state, so all states have to be known by now.
    for statement in &region.statements {
        match statement {
            Statement::Flag(flag) => {
                let state = find_or_add(&mut states, flag.state);
                if !state.flags.contains(&flag.name) {
                    state.flags.push(flag.name);
                }
            }
            Statement::Behavior(behavior) => {
                let state = find_or_add(&mut states, behavior.state);
                let behaviors = match behavior.kind {
                    BehaviorKind::Entry => &mut state.entry,
                    BehaviorKind::Exit => &mut state.exit,
                };
                behaviors.push(Behavior {
                    actions: behavior.actions.clone(),
                    guard: behavior.guard.clone(),
                });
            }
            Statement::Transition(_) | Statement::State(_) | Statement::Description(_) => {}
        }
    }

    Region {
        states,
        transitions,
    }
}

/// Returns the state with the given name, which is added if there is none yet.
fn find_or_add<'a, 'src>(states: &'a mut Vec<State<'src>>, name: &'src str) -> &'a mut State<'src> {
    let index = states.iter().position(|state| state.name == name);
    let index = index.unwrap_or_else(|| {
        states.push(State {
            name,
            ..State::default()
        });
        states.len() - 1
    });
    &mut states[index]
}

fn declare_state<'src>(states: &mut Vec<State<'src>>, declaration: &plantstate_puml::State<'src>) {
    let name = declaration.name;
    let state = find_or_add(states, name);
    state.declared = true;
    state.stereotypes.extend(declaration.stereotype);

    if declaration.regions.is_empty() {
        return;
    }
    let machine = Some(machine(name, &declaration.regions));
    if state.machine.is_none() {
        state.machine = machine;
    } else {
        // A second body is a second state, the validation rejects the name they share.
        states.push(State {
            name,
            declared: true,
            machine,
            ..State::default()
        });
    }
}

fn transition<'src>(transition: &plantstate_puml::Transition<'src>) -> Transition<'src> {
    let name = |endpoint| match endpoint {
        Endpoint::State(name) => name,
        Endpoint::InitialOrFinal => INITIAL_OR_FINAL,
    };
    Transition {
        source: name(transition.source),
        target: name(transition.target),
        internal: transition.kind == TransitionKind::Internal,
        trigger: transition.trigger,
        actions: transition.actions.clone(),
        guard: transition.guard.clone(),
    }
}

fn collect_names<'src>(
    machine: &Machine<'src>,
    events: &mut BTreeSet<&'src str>,
    flags: &mut BTreeSet<&'src str>,
) {
    for region in &machine.regions {
        for transition in &region.transitions {
            if let Trigger::Named(path) = transition.trigger {
                events.insert(path);
            }
        }
        for state in &region.states {
            flags.extend(&state.flags);
            if let Some(machine) = &state.machine {
                collect_names(machine, events, flags);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Transforms a diagram with the given content, which has to have a single region.
    fn region(body: &str, check: impl Fn(&Region)) {
        let source = format!("@startuml M\n{body}\n@enduml");
        let diagram = transform(&plantstate_puml::parse(&source).unwrap());
        assert_eq!(diagram.root.name, "M");
        assert_eq!(diagram.root.regions.len(), 1);
        check(&diagram.root.regions[0]);
    }

    fn state_names<'src>(region: &Region<'src>) -> Vec<&'src str> {
        region.states.iter().map(|state| state.name).collect()
    }

    #[test]
    fn folds_a_single_state() {
        let body = "[*] -> A\nA -> B : E";
        for body in [body, &format!("state M {{\n{body}\n}}")] {
            region(body, |region| {
                assert_eq!(state_names(region), ["A", "B"]);
                assert_eq!(region.transitions.len(), 2);
            });
        }
        // This is not the only statement.
        region(&format!("[*] -> X\nstate X {{\n{body}\n}}"), |region| {
            assert_eq!(state_names(region), ["X"]);
        });
    }

    #[test]
    fn properties_can_come_first() {
        region("B : flag F\nC : exit a\n[*] -> A\nA -> B : E", |region| {
            assert_eq!(state_names(region), ["A", "B", "C"]);
            assert_eq!(region.states[1].flags, ["F"]);
            assert_eq!(region.states[2].exit[0].actions, ["a"]);
            let declared: Vec<bool> = region.states.iter().map(|state| state.declared).collect();
            assert_eq!(declared, [true, true, false]);
        });
    }
}
