//! Validate Rust namespaces and resolve names and paths before rendering.

mod reserved;
mod view;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::GenerationError;
use crate::model::{self, event_name};

pub use view::{Diagram, Machine};

/// Check only names in the same public Rust namespace. Everything private can
/// be allocated around these names without changing what callers have to write.
pub fn validate(diagram: &model::Diagram) -> Result<MachineNames, GenerationError> {
    let mut flags = Scope::default();
    for flag in &diagram.flags {
        flags.require(flag, format!("flag `{flag}`"))?;
    }
    let mut caller = Scope::default();
    caller.require(diagram.name, "context type")?;
    let root = caller.module(diagram.name)?;
    let mut variants = Scope::default();
    variants.require(reserved::EVENT, "the built-in event")?;
    for path in &diagram.events {
        variants.require(event_name(path), format!("event `{path}`"))?;
        let path = path.strip_prefix("self::").unwrap_or(path);
        if !path.contains("::") && path != diagram.name {
            caller.require(path, "event type")?;
        }
    }
    MachineNames::validate(&diagram.root, root, true)
}

/// Keep the checked scopes so rendering never has to recheck or guess a name.
pub struct MachineNames {
    module: String,
    ty: String,
    scope: Scope,
    children: HashMap<String, MachineNames>,
    markers: HashMap<String, String>,
}

impl MachineNames {
    fn validate(
        machine: &model::Machine,
        module: String,
        root: bool,
    ) -> Result<Self, GenerationError> {
        let mut scope = Scope::default();
        scope.reserve_all(reserved::TYPES);
        let ty = if root {
            scope.reserve_all(reserved::ROOT);
            "Root".into()
        } else {
            scope.allocate_type(machine.name.into())
        };

        // Validate sibling modules independently of private helper allocation.
        let mut modules = Scope::default();
        let mut children = HashMap::new();
        for state in machine.regions.iter().flat_map(|r| &r.states) {
            if let Some(child) = &state.machine {
                let module = scope.allocate(modules.module(child.name)?);
                children.insert(child.name.into(), Self::validate(child, module, false)?);
            }
        }
        scope.reserve_all(reserved::VALUES);
        let mut markers = HashMap::new();
        for state in machine.regions.iter().flat_map(|r| &r.states) {
            if state.machine.is_none()
                && !(state.flags.is_empty() && state.entry.is_empty() && state.exit.is_empty())
            {
                markers.insert(state.name.into(), scope.allocate_type(state.name.into()));
            }
        }
        Ok(Self {
            module,
            ty,
            scope,
            children,
            markers,
        })
    }
}

/// One Rust namespace. Only public names need an origin for collision diagnostics.
#[derive(Default)]
struct Scope {
    taken: HashMap<String, String>,
}

impl Scope {
    fn reserve_all(&mut self, names: &[&str]) {
        for name in names {
            self.reserve(name);
        }
    }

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

/// Callback paths are relative to the module containing `include_machine!`.
#[derive(Clone, Copy)]
struct Callbacks<'a> {
    user: &'a str,
    depth: usize,
}

impl Callbacks<'_> {
    fn resolve(self, path: &str) -> String {
        let path = path.strip_prefix("self::").unwrap_or(path);
        if path.starts_with("::") || path.starts_with("crate::") {
            return path.into();
        }
        // Rust only allows `super` at the beginning of a path, not after an alias.
        if path.starts_with("super::") {
            return "super::".repeat(self.depth) + path;
        }
        format!("{}::{path}", self.user)
    }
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
        crate::validate::validate(&diagram).map(|_| ())
    }

    #[test]
    fn rejects_keywords_only_when_they_become_standalone_identifiers() {
        for (diagram, body, keyword) in [
            ("Match", "", "match"),
            ("Gen", "", "gen"),
            (
                "Player",
                "Idle -> Super : Go\nstate Super {\n[*] -> Off\n}",
                "super",
            ),
            (
                "Player",
                "Idle -> Type : Go\nstate Type {\n[*] -> Off\n}",
                "type",
            ),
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
        ] {
            assert!(
                matches!(check("Player", body), Err(GenerationError::PublicNameClash { name, .. }) if name == conflict)
            );
        }
        assert!(matches!(
            check("player", ""),
            Err(GenerationError::PublicNameClash { .. })
        ));
        let body = "Idle -> HttpReady : Go\nHttpReady -> HTTPReady : Next\n\
                    state HttpReady {\n[*] -> A\n}\nstate HTTPReady {\n[*] -> B\n}";
        assert_eq!(
            check("Player", body).unwrap_err().to_string(),
            "module for `HttpReady` and module for `HTTPReady` both require the public Rust name `http_ready` in the same scope"
        );
    }

    #[test]
    fn validation_resolves_reserved_names_in_their_own_scopes() {
        let source = "@startuml Player\n[*] -> Flags\nstate Flags {\n\
                      [*] -> event\nevent : flag Event\nevent -> Root : Go\nRoot : flag Root\n\
                      }\n@enduml";
        let diagram = crate::transform::transform(&plantstate_puml::parse(source).unwrap());
        let names = crate::validate::validate(&diagram).unwrap();
        let child = &names.children["Flags"];
        assert_eq!(child.module, "flags_2");
        assert_eq!(child.markers["event"], "event2");
        assert_eq!(child.markers["Root"], "Root2");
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
    fn flags_have_their_own_namespace() {
        check(
            "Player",
            "Idle -> Idle : self::PlayerQueue\nIdle : flag Event\nIdle : flag PlayerStates\n\
             Idle : flag HttpReady\nIdle : flag HTTPReady",
        )
        .unwrap();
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
            ("super::a", 1, "super::super::a"),
            ("self::super::super::a", 2, "super::super::super::super::a"),
        ] {
            assert_eq!(
                Callbacks {
                    user: "user",
                    depth
                }
                .resolve(path),
                expected
            );
        }
    }
}
