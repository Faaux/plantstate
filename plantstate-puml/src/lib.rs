//! A parser for the state machine subset of [PlantUML](https://plantuml.com/state-diagram).
//!
//! [`parse`] turns the source of a diagram into a [`Diagram`], a syntax tree which borrows all
//! names from the source. The tree mirrors what was written: references are not resolved, so
//! checking that a state exists or that a region has a single initial state is up to the caller.
//!
//! # Crates
//!
//! plantstate is made of three crates:
//!
//! | Crate | What it does | In `Cargo.toml` |
//! |---|---|---|
//! | [`plantstate`] | Runtime for the generated code: `RootMachine`, `CallbackContext`, `Outcome`, `Hooks` | `[dependencies]` |
//! | [`plantstate-build`] | Finds the diagrams and generates the code, from `build.rs` | `[build-dependencies]` |
//! | [`plantstate-puml`] | Parses the diagrams, for `plantstate-build` | Only to parse diagrams yourself |
//!
//! [`plantstate`]: https://docs.rs/plantstate
//! [`plantstate-build`]: https://docs.rs/plantstate-build
//! [`plantstate-puml`]: crate
//!
//! # Syntax
//!
//! | Syntax                                         | Meaning                                    |
//! |------------------------------------------------|--------------------------------------------|
//! | `@startuml Name`                               | Start of the diagram; the name is required |
//! | `[*] -> State`                                 | Transition from the initial pseudostate    |
//! | `State -> [*]`                                 | Transition to the final pseudostate        |
//! | `A -> B : event / action1, action2 [guard]`    | Transition with a transition label         |
//! | `A -> B`                                       | Anonymous transition                       |
//! | `A -> B : *`                                   | Transition on any event                    |
//! | `A -> A : -event / action`                     | Internal transition                        |
//! | `A : flag name`                                | Flag                                       |
//! | `A : entry action1, action2 [guard]`           | Entry behavior; `exit` works the same way  |
//! | `A : any other text`                           | Description                                |
//! | `state A { ... }`                              | Composite state                            |
//! | `state "Some label" as A <<stereotype>>`       | State label and stereotype                 |
//! | `--` or <code>\|\|</code> on a line of its own | Separator between orthogonal regions       |
//!
//! Names use Rust identifiers, so keywords are not allowed. Events, actions and guards can use
//! Rust paths like `module::name`.
//!
//! To nest `Inner` inside `Outer`, declare `state Inner` inside the body of `state Outer`.
//! The parser preserves a qualified state name like `Outer.Inner` without resolving it.
//! `plantstate-build` rejects such dotted references rather than translating them to Rust.
//!
//! A transition label can include a trigger, an action list after `/`, and a guard in brackets.
//! Each part is optional. The trigger is an event path, `*` for any event, or anonymous if omitted.
//!
//! Guards are built from names, `!`, `&&`, `||` and parentheses, in decreasing order of precedence.
//! Deferring an event is not special syntax: it is an action called `defer`.
//!
//! Comments and anything that only affects the layout (the length, direction and style of arrows,
//! colors, `skinparam`, `hide`, `scale`, `title`, ...) are accepted and dropped. Everything else is
//! an error.
//!
//! # Examples
//!
//! ```
//! use plantstate_puml::{Trigger, Statement};
//!
//! let source = "
//! @startuml Player
//! [*] -> Stopped
//! Stopped --> Playing : play / start_motor [has_disc && !is_locked]
//! @enduml
//! ";
//! let diagram = plantstate_puml::parse(source)?;
//!
//! assert_eq!(diagram.name, "Player");
//! let Statement::Transition(transition) = &diagram.regions[0].statements[1] else {
//!     panic!("expected a transition");
//! };
//! assert_eq!(transition.trigger, Trigger::Named("play"));
//! assert_eq!(transition.actions, ["start_motor"]);
//! # Ok::<(), plantstate_puml::ParseError>(())
//! ```

#![warn(missing_docs)]

mod diagram;
mod parse_error;
mod parser;

pub use diagram::{
    Behavior, BehaviorKind, Description, Diagram, Endpoint, Flag, Guard, Region, State, Statement,
    Transition, TransitionKind, Trigger,
};
pub use parse_error::ParseError;
pub use parser::{is_valid_rust_identifier, parse};
