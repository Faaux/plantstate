//! Phase 4: resolve names and paths before rendering any Rust.

mod view;

use std::collections::{HashMap, hash_map::Entry};

use serde::Serialize;

use crate::GenerationError;
use crate::model::{self, event_name};

pub use view::Diagram;

/// Check only names in the same public Rust namespace. Everything private can
/// be allocated around these names without changing what callers have to write.
pub fn resolve<'src>(diagram: &model::Diagram<'src>) -> Result<Diagram<'src>, GenerationError> {
    let mut module = Scope::default();
    for flag in &diagram.flags {
        module.require(flag, format!("flag `{flag}`"))?;
    }
    let api = Api::new(diagram.name);
    let mut caller = Scope::default();
    caller.require(diagram.name, "context type")?;
    let root = caller.module(diagram.name)?;
    for export in [&api.event, &api.queue, &api.machine] {
        module.require(export, "generated API")?;
        caller.require(export, "generated API")?;
    }
    let mut variants = Scope::default();
    variants.require("NoEvent", "the built-in event")?;
    for path in &diagram.events {
        variants.require(event_name(path), format!("event `{path}`"))?;
        let path = path.strip_prefix("self::").unwrap_or(path);
        if !path.contains("::") && path != diagram.name {
            caller.require(path, "event type")?;
        }
    }
    Diagram::new(diagram, api, root, module)
}

/// One Rust namespace. Only public names need an origin for collision diagnostics.
#[derive(Default)]
struct Scope {
    taken: HashMap<String, String>,
}

impl Scope {
    fn module(&mut self, source: &str) -> Result<String, GenerationError> {
        let name = snake_case(source);
        self.require(&name, format!("module for `{source}`"))?;
        Ok(name)
    }

    fn require(&mut self, name: &str, origin: impl Into<String>) -> Result<(), GenerationError> {
        if !plantstate_puml::is_valid_rust_identifier(name) {
            return Err(GenerationError::InvalidIdentifier {
                name: name.into(),
                origin: origin.into(),
            });
        }
        match self.taken.entry(name.into()) {
            Entry::Vacant(entry) => {
                entry.insert(origin.into());
                Ok(())
            }
            Entry::Occupied(entry) => Err(GenerationError::PublicNameClash {
                name: name.into(),
                first: entry.get().clone(),
                second: origin.into(),
            }),
        }
    }

    fn reserve(&mut self, name: &str) -> bool {
        if let Entry::Vacant(entry) = self.taken.entry(name.into()) {
            entry.insert("private helper".into());
            true
        } else {
            false
        }
    }

    fn allocate(&mut self, preferred: String) -> String {
        self.allocate_with(preferred, "_")
    }

    fn allocate_type(&mut self, preferred: String) -> String {
        self.allocate_with(preferred, "")
    }

    fn allocate_with(&mut self, preferred: String, separator: &str) -> String {
        let mut candidate = preferred.clone();
        let mut suffix = 2;
        while !self.reserve(&candidate) {
            candidate = format!("{preferred}{separator}{suffix}");
            suffix += 1;
        }
        candidate
    }
}

#[derive(Serialize)]
struct Api {
    event: String,
    queue: String,
    machine: String,
}

impl Api {
    fn new(name: &str) -> Self {
        Self {
            event: format!("{name}Event"),
            queue: format!("{name}Queue"),
            machine: format!("{name}Machine"),
        }
    }
}

fn flag_method(name: &str) -> String {
    format!("is_{}", snake_case(name))
}

fn dispatch_method(state: &str, event: &str) -> String {
    format!("{}_on_{}", snake_case(state), snake_case(event))
}

fn region_field(index: usize) -> String {
    format!("region_{index}")
}

/// Converts a name to snake case, keeping acronyms together: `CDLoaded` becomes `cd_loaded`.
fn snake_case(name: &str) -> String {
    let mut output = String::with_capacity(name.len());
    let mut previous: Option<char> = None;
    let mut chars = name.chars().peekable();

    while let Some(c) = chars.next() {
        if c.is_uppercase()
            && let Some(previous) = previous
        {
            let ends_word = previous.is_lowercase() || previous.is_numeric();
            let ends_acronym =
                previous.is_uppercase() && chars.peek().is_some_and(|next| next.is_lowercase());
            if ends_word || ends_acronym {
                output.push('_');
            }
        }
        output.extend(c.to_lowercase());
        previous = Some(c);
    }

    output
}

fn ancestor(depth: usize) -> String {
    "super::".repeat(depth - 1) + "super"
}

/// `user` re-exports the module containing `include_machine!`. Rust only allows `super`
/// at the start of a path, so an explicit parent needs the full path instead.
fn resolve_function(path: &str, depth: usize) -> String {
    let path = path.strip_prefix("self::").unwrap_or(path);
    if path.starts_with("super::") {
        return "super::".repeat(depth + 1) + path;
    }
    if path.starts_with("::") || path.starts_with("crate::") {
        return path.into();
    }
    format!("user::{path}")
}

/// Unrooted event types may come from the prelude or an external crate.
fn payload_path(path: &str) -> String {
    if path.starts_with("self::") || path.starts_with("super::") {
        return "super::super::".to_owned() + path.strip_prefix("self::").unwrap_or(path);
    }
    path.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, body: &str) -> Result<(), GenerationError> {
        let source = format!("@startuml {name}\n[*] -> Idle\n{body}\n@enduml");
        let diagram = crate::transform::transform(&plantstate_puml::parse(&source).unwrap());
        resolve(&diagram).map(|_| ())
    }

    #[test]
    fn rejects_keywords_only_when_they_become_standalone_identifiers() {
        for (diagram, body, keyword) in [
            ("Match", "", "match"),
            ("Gen", "", "gen"),
            ("Player", "state Super {\n[*] -> Off\n}", "super"),
            ("Player", "state Type {\n[*] -> Off\n}", "type"),
        ] {
            assert!(matches!(
                check(diagram, body),
                Err(GenerationError::InvalidIdentifier { name, .. }) if name == keyword
            ));
        }
        check("Player", "Idle -> Type : Match\nType : flag Final").unwrap();
    }

    #[test]
    fn rejects_conflicting_public_names() {
        for (body, conflict) in [
            ("Idle -> Idle : Go\nIdle -> Idle : other::Go", "Go"),
            ("Idle -> Idle : events::NoEvent", "NoEvent"),
            ("Idle -> Idle : self::PlayerQueue", "PlayerQueue"),
            ("Idle : flag PlayerEvent", "PlayerEvent"),
            ("Idle : flag PlayerStates", "PlayerStates"),
            (
                "Idle : flag HttpReady\nIdle : flag HTTPReady",
                "is_http_ready",
            ),
        ] {
            assert!(
                matches!(check("Player", body), Err(GenerationError::PublicNameClash { name, .. }) if name == conflict)
            );
        }
        assert!(matches!(
            check("player", ""),
            Err(GenerationError::PublicNameClash { .. })
        ));
        let body = "state HttpReady {\n[*] -> A\n}\nstate HTTPReady {\n[*] -> B\n}";
        assert_eq!(
            check("Player", body).unwrap_err().to_string(),
            "module for `HttpReady` and module for `HTTPReady` both require the public Rust name `http_ready` in the same scope"
        );
    }

    #[test]
    fn allocation_is_unique_and_repeatable_within_each_scope() {
        let allocate = || {
            let mut scope = Scope::default();
            ["read", "read_2", "read", "read", "read_3"].map(|name| scope.allocate(name.into()))
        };
        let names = allocate();
        assert_eq!(names, allocate());
        assert_eq!(names, ["read", "read_2", "read_3", "read_4", "read_3_2"]);
    }

    #[test]
    fn private_dispatch_methods_are_distinct_rust_identifiers() {
        let inputs = ["HttpReady", "HTTPReady", "Match", "Über", "状態"];
        let mut scope = Scope::default();
        let mut seen = std::collections::HashSet::new();
        for input in inputs.iter().cycle().take(100) {
            let name = scope.allocate(dispatch_method(input, "Go"));
            assert!(plantstate_puml::is_valid_rust_identifier(&name), "{name}");
            assert!(seen.insert(name));
        }
    }

    #[test]
    fn module_names() {
        for (name, expected) in [
            ("Player", "player"),
            ("FastForward", "fast_forward"),
            ("CDLoaded", "cd_loaded"),
            ("LoadedCD", "loaded_cd"),
            ("Track2Playing", "track2_playing"),
            ("already_snake", "already_snake"),
            ("Mixed_Case", "mixed_case"),
        ] {
            assert_eq!(snake_case(name), expected);
        }
    }

    #[test]
    fn resolves_paths() {
        for (path, depth, expected) in [
            ("a", 2, "user::a"),
            ("a::b", 2, "user::a::b"),
            ("crate::a", 2, "crate::a"),
            ("::a::b", 2, "::a::b"),
            ("self::a", 1, "user::a"),
            ("super::a", 1, "super::super::super::a"),
            (
                "self::super::super::a",
                2,
                "super::super::super::super::super::a",
            ),
        ] {
            assert_eq!(resolve_function(path, depth), expected);
        }
    }
}
