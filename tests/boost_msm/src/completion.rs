//! Backmp11Completion.cpp

use std::cell::Cell;

use plantstate::StateMachine;

use crate::support::*;
use completion::InState2;
use completion_regions::{InState1c, InState2c};

plantstate::include_machine!(Completion);
plantstate::include_machine!(CompletionComposite);
plantstate::include_machine!(CompletionRegions);

struct InternalTransition;
struct SelfTransition;

#[derive(Default)]
struct Completion {
    condition: bool,
    guard_calls: Cell<u32>,
}

#[derive(Default)]
struct CompletionComposite {
    upper_guard_calls: Cell<u32>,
}

struct CompletionRegions;

fail_on_unhandled!(Completion);
fail_on_unhandled!(CompletionComposite);
fail_on_unhandled!(CompletionRegions);

trait Condition {
    fn condition_is_true(&self) -> bool;
}

impl Condition for Completion {
    fn condition_is_true(&self) -> bool {
        self.guard_calls.update(|count| count + 1);
        self.condition
    }
}

impl Condition for CompletionComposite {
    fn condition_is_true(&self) -> bool {
        false
    }
}

fn condition_is_true<C: Condition, E>(context: &C, _: &E) -> bool {
    context.condition_is_true()
}

fn upper_condition_is_true(context: &CompletionComposite, _: &CompletionCompositeEvent) -> bool {
    context.upper_guard_calls.update(|count| count + 1);
    false
}

#[test]
fn simple_states() {
    let mut state_machine = StateMachine::new(Completion::default());
    assert_eq!(state_machine.guard_calls.take(), 1);

    // 0 in `backmp11`, which only tries anonymous transitions after a state was entered.
    // `plantstate` tries them after every handled event, like the older back-ends.
    state_machine.process_event(InternalTransition);
    assert_eq!(state_machine.guard_calls.take(), 1);

    state_machine.process_event(SelfTransition);
    assert_eq!(state_machine.guard_calls.take(), 1);

    state_machine.condition = true;
    state_machine.process_event(SelfTransition);
    assert_eq!(state_machine.guard_calls.take(), 1);
    assert!(state_machine.is_flag_set::<InState2>());
}

#[test]
fn composite_states() {
    let state_machine = StateMachine::new(CompletionComposite::default());
    // 0 in `backmp11`, which never takes anonymous transitions of a composite state.
    assert_eq!(state_machine.upper_guard_calls.get(), 1);
}

#[test]
fn orthogonal_regions() {
    let state_machine = StateMachine::new(CompletionRegions);
    assert!(state_machine.is_flag_set::<InState1c>());
    assert!(state_machine.is_flag_set::<InState2c>());
}
