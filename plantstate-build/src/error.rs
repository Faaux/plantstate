use std::io;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum GenerationError {
    #[error("failed to read filepath")]
    IoError(#[from] io::Error),

    #[error("failed to read file contents")]
    ParseError(#[from] plantstate_puml::ParseError),

    #[error("there is more than one diagram called {0}")]
    DuplicateDiagram(String),

    #[error("state `{0}` is declared twice or referenced across a region or composite boundary")]
    NameClash(String),

    #[error("{origin} generates `{name}`, which is not a valid non-keyword Rust identifier")]
    InvalidIdentifier { name: String, origin: String },

    #[error("{first} and {second} both require the public Rust name `{name}` in the same scope")]
    PublicNameClash {
        name: String,
        first: String,
        second: String,
    },

    #[error("`{0}` is not a state of the region it is used in")]
    UnknownState(String),

    #[error("region {1} of `{0}` needs exactly one initial state, but has {2}")]
    InitialState(String, usize, usize),

    #[error(
        "region {region} of `{machine}` has states which cannot be reached from its initial state: {states}"
    )]
    UnreachableStates {
        machine: String,
        region: usize,
        states: String,
    },

    #[error("{0} not supported: `{1}`")]
    Unsupported(&'static str, String),
}
