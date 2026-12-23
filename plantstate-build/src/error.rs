use std::io;

use thiserror::Error;

/// A failure while reading, validating, or generating a state machine.
#[derive(Error, Debug)]
pub enum GenerationError {
    /// A filesystem operation failed.
    #[error("failed to read filepath")]
    IoError(#[from] io::Error),

    /// The input is not a valid PlantUML state diagram.
    #[error("failed to read file contents")]
    ParseError(#[from] plantstate_puml::ParseError),

    /// Two diagrams share the given name.
    #[error("there is more than one diagram called {0}")]
    DuplicateDiagram(String),

    /// A state name is ambiguous across declarations or region boundaries.
    #[error("state `{0}` is declared twice or referenced across a region or composite boundary")]
    NameClash(String),

    /// A diagram element would produce an invalid Rust identifier.
    #[error("{origin} generates `{name}`, which is not a valid non-keyword Rust identifier")]
    InvalidIdentifier {
        /// The proposed Rust identifier.
        name: String,
        /// The diagram element that supplied the name.
        origin: String,
    },

    /// Two diagram elements require the same public identifier in one scope.
    #[error("{first} and {second} both require the public Rust name `{name}` in the same scope")]
    PublicNameClash {
        /// The conflicting Rust identifier.
        name: String,
        /// The first element to claim the name.
        first: String,
        /// The other element that needs the name.
        second: String,
    },

    /// The named state is not declared in the referencing region.
    #[error("`{0}` is not a state of the region it is used in")]
    UnknownState(String),

    /// The machine, zero-based region index, and number of initial transitions found.
    #[error("region {1} of `{0}` needs exactly one initial state, but has {2}")]
    InitialState(String, usize, usize),

    /// Some states have no path from the region's initial state.
    #[error(
        "region {region} of `{machine}` has states which cannot be reached from its initial state: {states}"
    )]
    UnreachableStates {
        /// The diagram or composite state containing the region.
        machine: String,
        /// The zero-based region index.
        region: usize,
        /// The names of the unreachable states.
        states: String,
    },

    /// An unsupported feature and the diagram fragment that uses it.
    #[error("{0} not supported: `{1}`")]
    Unsupported(&'static str, String),
}
