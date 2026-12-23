//! The tests of [Boost.MSM 1.93](https://github.com/boostorg/msm/tree/boost-1.93.0/test), ported to
//! `plantstate`. `machines` has the diagrams, the modules have the tests.
//!
//! - States have no data in `plantstate`, so all counters are in the context.
//! - There is no way to ask for the current state, so there are flags like `InOpen` instead.
//! - Boost tries conflicting transitions from bottom to top and `plantstate` from top to bottom, so
//!   the diagrams have them in reverse order.
//! - Boost runs most tests with several back-ends, which do not always agree. Where `plantstate`
//!   differs from what a test expects, the test checks for the value of `plantstate` and a comment
//!   has the one of Boost.
//!
//! `retry_rules` is not from Boost. It checks a rule for deferred events which no test of Boost covers.
//!
//! # Not ported
//!
//! | Test | Reason |
//! |---|---|
//! | `History`, `Backmp11History`, `SerializeWithHistory` | no history |
//! | `StringTerminatePuml`, `Backmp11MachineState` | no terminate and interrupt states |
//! | `Entries`, `Backmp11EntryExit` (partly), `SetStates` | no transitions across the border of a composite state |
//! | `TestDeferAndMessageQueue3` | deferred events always come before posted ones |
//! | `Backmp11ManyDeferTransitions` (partly), `Backmp11Deferred` (partly) | other rules for deferred events |
//! | `EventQueue` | no direct access to the event queue |
//! | `Throwing` | no hook for panics |
//! | `TestConstructor` | no data in states |
//! | `Serialize`, `SerializeSimpleEuml`, `Backmp11Serialization` | no serialization |
//! | `Backmp11Visitor`, `Backmp11Observer`, `Backmp11StateMachineInterface` | no such API |
//! | `Backmp11FunctorApi`, `Backmp11BasicPolymorphic`, `Backmp11Constructor`, `Backmp11CopyMove` | specific to C++ |
//! | `puml_syntax`, `puml_syntax_2` | tests of the PlantUML parser in Boost |
//!
//! # License
//!
//! Copyright 2008-2024 Christophe Henry, 2016 Bogumił Chojnowski, 2025-2026 Christian Granzin. Distributed
//! under the Boost Software License, Version 1.0, see `LICENSE_1_0.txt`.
#![cfg(test)]
#![allow(
    clippy::module_inception,
    reason = "the module of a test, and the generated one in it, have the name of the diagram"
)]

mod player;
mod support;

pub mod anonymous;
pub mod anonymous_and_guard;
pub mod big_with_functors;
pub mod bistable_switch;
pub mod completion;
pub mod composite_euml;
pub mod composite_machine;
pub mod constructor;
pub mod defer_and_message_queue;
pub mod defer_and_message_queue2;
pub mod defer_in_two_regions;
pub mod deferred;
pub mod entry_exit;
pub mod exceptions;
pub mod heapless;
pub mod kleene_deferred;
pub mod many_defer_transitions;
#[allow(non_camel_case_types, non_snake_case)] // the diagram is the original one
pub mod only_string_puml;
pub mod orthogonal_deferred;
pub mod orthogonal_deferred3;
pub mod orthogonal_deferred4;
pub mod retry_rules;
pub mod root_sm;
pub mod simple_euml;
pub mod simple_internal;
pub mod simple_internal_functors;
pub mod simple_kleene;
pub mod simple_machine;
pub mod simple_with_functors;
pub mod transition_skipping;
pub mod transitions;
pub mod two_regions_anonymous;
