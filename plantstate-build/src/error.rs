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

    #[error(
        "`{0}` is not unique: either two states, events or flags share this name, or a transition \
         leaves its region or composite state"
    )]
    NameClash(String),

    #[error("`{0}` is not a state of the region it is used in")]
    UnknownState(String),

    #[error("region {1} of `{0}` needs exactly one initial state, but has {2}")]
    InitialState(String, usize, usize),

    #[error("{0} not supported: `{1}`")]
    Unsupported(&'static str, String),
}
