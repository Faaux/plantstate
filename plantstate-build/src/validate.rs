//! Phase 3: makes sure that code can be generated for the model.

use std::collections::HashSet;

use plantstate_puml::Trigger;

use crate::error::GenerationError;
use crate::model::{Diagram, INITIAL_OR_FINAL, Machine, Region, State, Transition};
use crate::names::{self, MachineNames};

pub fn validate(diagram: &Diagram) -> Result<MachineNames, GenerationError> {
    validate_machine(&diagram.root, &HashSet::new())?;
    names::validate(diagram)
}

/// A reference to an enclosing state would cross a composite boundary. Sibling
/// composites can independently contain a state with the same name.
fn validate_machine(machine: &Machine, outer_names: &HashSet<&str>) -> Result<(), GenerationError> {
    let mut names = outer_names.clone();
    for state in machine.regions.iter().flat_map(|region| &region.states) {
        if !state.declared {
            return Err(GenerationError::UnknownState(state.name.into()));
        }
        if state.name.contains('.') {
            return unsupported("references to nested states are", state.name);
        }
        if !names.insert(state.name) {
            return Err(GenerationError::NameClash(state.name.into()));
        }
    }

    for (index, region) in machine.regions.iter().enumerate() {
        validate_region(region, &names)?;

        let count = region.initial_transitions().count();
        if count != 1 {
            let name = machine.name.into();
            return Err(GenerationError::InitialState(name, index, count));
        }

        validate_reachability(machine, index, region)?;
    }
    Ok(())
}

fn validate_region(region: &Region, names: &HashSet<&str>) -> Result<(), GenerationError> {
    for transition in region.initial_transitions() {
        validate_initial_transition(transition)?;
    }
    for transition in region.state_transitions() {
        validate_transition(transition)?;
    }
    for state in &region.states {
        validate_state(state)?;
        if let Some(machine) = &state.machine {
            validate_machine(machine, names)?;
        }
    }
    Ok(())
}

/// Guards are ignored, a transition counts even if its guard never holds.
fn validate_reachability(
    machine: &Machine,
    index: usize,
    region: &Region,
) -> Result<(), GenerationError> {
    let mut reachable = HashSet::new();
    let mut pending = vec![INITIAL_OR_FINAL];
    while let Some(source) = pending.pop() {
        for transition in &region.transitions {
            if transition.source == source && reachable.insert(transition.target) {
                pending.push(transition.target);
            }
        }
    }

    let unreachable: Vec<String> = region
        .states
        .iter()
        .filter(|state| !reachable.contains(state.name))
        .map(|state| format!("`{}`", state.name))
        .collect();
    if unreachable.is_empty() {
        return Ok(());
    }

    Err(GenerationError::UnreachableStates {
        machine: machine.name.into(),
        region: index,
        states: unreachable.join(", "),
    })
}

fn validate_initial_transition(transition: &Transition) -> Result<(), GenerationError> {
    if transition.target == INITIAL_OR_FINAL {
        return unsupported("transitions without a state are", transition);
    }
    if transition.trigger != Trigger::Anonymous
        || transition.guard.is_some()
        || !transition.actions.is_empty()
    {
        return unsupported("events, guards and actions of `[*]` are", transition);
    }
    Ok(())
}

fn validate_transition(transition: &Transition) -> Result<(), GenerationError> {
    if transition.target == INITIAL_OR_FINAL {
        return unsupported("final states are", transition);
    }
    if transition.defers() {
        if transition.trigger == Trigger::Anonymous {
            return unsupported("`defer` without an event is", transition);
        }
        if !transition.internal || transition.actions.len() > 1 {
            let reason = "`defer` with a change of state or other actions is";
            return unsupported(reason, transition);
        }
    }
    Ok(())
}

fn validate_state(state: &State) -> Result<(), GenerationError> {
    /// Stereotypes with a meaning. All others are only used for styling.
    const PSEUDOSTATES: [&str; 12] = [
        "choice",
        "end",
        "entrypoint",
        "exitpoint",
        "expansioninput",
        "expansionoutput",
        "fork",
        "history",
        "history*",
        "inputpin",
        "join",
        "outputpin",
    ];
    for stereotype in &state.stereotypes {
        if PSEUDOSTATES.contains(&stereotype.trim().to_lowercase().as_str()) {
            let source = format!("state {} <<{stereotype}>>", state.name);
            return unsupported("pseudostates are", source);
        }
    }

    let mut behaviors = state.entry.iter().chain(&state.exit);
    if behaviors.any(|behavior| behavior.defers()) {
        return unsupported("`defer` on entry or exit is", state.name);
    }
    Ok(())
}

fn unsupported(reason: &'static str, source: impl ToString) -> Result<(), GenerationError> {
    Err(GenerationError::Unsupported(reason, source.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::transform;

    /// Validates a diagram with the given content.
    fn check(body: &str) -> Result<(), GenerationError> {
        let source = format!("@startuml M\n{body}\n@enduml");
        validate(&transform(&plantstate_puml::parse(&source).unwrap())).map(|_| ())
    }

    #[test]
    fn rejects_what_it_cannot_generate() {
        let nested = |line: &str| format!("[*] -> A\nstate A {{\n[*] -> B\n{line}\n}}");
        for (body, expected) in [
            (
                "A -> B : E",
                "region 0 of `M` needs exactly one initial state, but has 0",
            ),
            (
                "[*] -> A\n--\n[*] -> B\n[*] -> C",
                "region 1 of `M` needs exactly one initial state, but has 2",
            ),
            (
                "[*] -> A : / a",
                "events, guards and actions of `[*]` are not supported: `[*] -> A : / a`",
            ),
            (
                "[*] -> A\nA -> [*] : E",
                "final states are not supported: `A -> [*] : E`",
            ),
            (
                "[*] -> A\nA -> A : - / defer",
                "`defer` without an event is not supported: `A -> A : - / defer`",
            ),
            (
                "[*] -> A\nA -> B : E / defer",
                "`defer` with a change of state or other actions is not supported: `A -> B : E / defer`",
            ),
            (
                "[*] -> A\nA : entry defer",
                "`defer` on entry or exit is not supported: `A`",
            ),
            (
                "[*] -> A\nstate A <<choice>>",
                "pseudostates are not supported: `state A <<choice>>`",
            ),
            (
                "[*] -> A.B",
                "references to nested states are not supported: `A.B`",
            ),
            (
                "[*] -> A\nB : flag F",
                "`B` is not a state of the region it is used in",
            ),
            (
                "[*] -> A\nB : entry a",
                "`B` is not a state of the region it is used in",
            ),
        ] {
            assert_eq!(check(body).unwrap_err().to_string(), expected, "{body}");
        }
        for body in [
            "[*] -> A\n--\n[*] -> A",                                   // two regions
            "[*] -> A\nstate A {\n[*] -> B\n}\nstate A {\n[*] -> C\n}", // two bodies
            &nested("B -> A : E"), // leaves the composite state
            &format!("{}\nA -> B : E", nested("")), // enters a nested state
        ] {
            let error = check(body).unwrap_err();
            assert!(
                matches!(error, GenerationError::NameClash(_)),
                "{body}: {error}"
            );
        }
        // Siblings are fine.
        check("[*] -> A\nA -> B : E\nstate A {\n[*] -> Idle\n}\nstate B {\n[*] -> Idle\n}")
            .unwrap();
    }

    #[test]
    fn rejects_unreachable_states() {
        for (body, expected) in [
            (
                "[*] -> A\nA -> B : E\nb -> C : E",
                "region 0 of `M` has states which cannot be reached from its initial state: `b`, `C`",
            ),
            (
                "[*] -> A\nB -> C : E\nC -> B : E", // a cycle does not reach itself
                "region 0 of `M` has states which cannot be reached from its initial state: `B`, `C`",
            ),
            (
                "[*] -> A\nB -> A : E", // only the source of a transition
                "region 0 of `M` has states which cannot be reached from its initial state: `B`",
            ),
            (
                "[*] -> A\nstate A {\n[*] -> B\n--\n[*] -> C\nstate D\n}",
                "region 1 of `A` has states which cannot be reached from its initial state: `D`",
            ),
        ] {
            assert_eq!(check(body).unwrap_err().to_string(), expected, "{body}");
        }

        // The order of the transitions does not matter.
        check("C -> A : E\nB -> C : E\nA -> B : E [g]\n[*] -> A").unwrap();
    }
}
