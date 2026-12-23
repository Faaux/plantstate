//! Names introduced by the V1 templates, grouped by Rust namespace.

pub(super) const EVENT: &str = "NoEvent";
pub(super) const ROOT: &[&str] = &["Machine", "CallbackContext", "flags"];
pub(super) const TYPES: &[&str] = &[
    "Root", "Event", "Frame", "State", "Region", "Regions", "Visit", "Reaction", "usize", "str",
];

// Unit state constructors share the value namespace with bindings and functions.
pub(super) const VALUES: &[&str] = &[
    "event",
    "frame",
    "state",
    "visit",
    "payload",
    "regions",
    "action",
    "guard",
    "trace_transition",
];
