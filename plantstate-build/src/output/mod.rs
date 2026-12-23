//! Phase 5: render a fully named diagram and write it to a file.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use handlebars::{Handlebars, handlebars_helper};

use crate::names::{Diagram, Machine};

handlebars_helper!(string_literal: |text: str| format!("{text:?}"));

const TEMPLATES: [(&str, &str); 5] = [
    ("diagram", include_str!("templates/diagram.hbs")),
    ("machine", include_str!("templates/machine.hbs")),
    ("hooks", include_str!("templates/hooks.hbs")),
    ("transition", include_str!("templates/transition.hbs")),
    ("behaviors", include_str!("templates/behaviors.hbs")),
];

fn templates() -> Handlebars<'static> {
    let mut handlebars = Handlebars::new();
    handlebars.set_strict_mode(true);
    handlebars.register_escape_fn(|text| text.into());
    handlebars.register_helper("string_literal", Box::new(string_literal));
    for (name, template) in TEMPLATES {
        handlebars
            .register_template_string(name, template)
            .expect("the templates are valid");
    }
    handlebars
}

/// The root keeps the path expected by `include_machine!`.
pub fn write(diagram: &Diagram) -> io::Result<()> {
    let templates = templates();
    let code = templates
        .render("diagram", diagram)
        .expect("valid diagram template");
    write_machine(&templates, &diagram.root, code)
}

fn write_machine(templates: &Handlebars, machine: &Machine, code: String) -> io::Result<()> {
    let path = folder().join(format!("{}.rs", machine.path));
    let parent = path
        .parent()
        .expect("a generated .rs file has a parent directory");
    fs::create_dir_all(parent)?;
    fs::write(path, format(&code))?;
    for child in &machine.children {
        let code = templates
            .render("machine", child)
            .expect("valid composite template");
        write_machine(templates, child, code)?;
    }
    Ok(())
}

/// Formats the code with prettyplease. Plain comments do not survive this, so the templates use doc
/// comments, apart from the header at the top of the file, which is kept as it is.
///
/// Code which does not parse stays as it is, so that rustc reports the error in it.
fn format(code: &str) -> String {
    let Ok(file) = syn::parse_file(code) else {
        return code.to_owned();
    };
    let header: String = code
        .lines()
        .take_while(|line| line.starts_with("//"))
        .map(|line| format!("{line}\n"))
        .collect();
    format!("{header}\n{}", prettyplease::unparse(&file))
}

/// Removes the code of all diagrams, as some of them may be gone by now.
pub fn clear() {
    // There is nothing to remove the first time.
    let _ = fs::remove_dir_all(folder());
}

fn folder() -> PathBuf {
    let out_dir = env::var_os("OUT_DIR").expect("this has to be called from a build script");
    Path::new(&out_dir).join("plantstate")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::transform;

    /// Renders a diagram with the given content.
    fn render_body(body: &str) -> String {
        let source = format!("@startuml M\n{body}\n@enduml");
        let diagram = transform(&plantstate_puml::parse(&source).unwrap());
        let scopes = crate::validate::validate(&diagram).unwrap();
        let code = templates()
            .render("diagram", &Diagram::new(&diagram, scopes))
            .unwrap();
        syn::parse_file(&code).unwrap_or_else(|error| panic!("{error}\n{code}"));
        code
    }

    #[test]
    fn embeds_the_build_crate_version_in_the_runtime_check() {
        let code = render_body("[*] -> Idle");
        let version = env!("CARGO_PKG_VERSION");
        assert!(code.contains(&format!(
            "::core::matches!(::plantstate::__generated::VERSION.as_bytes(), b\"{version}\")"
        )));
    }

    #[test]
    fn uses_the_initial_target_and_only_visits_states_with_behavior() {
        let code = render_body(
            "Idle -> Active : Go\n[*] -> Active\nActive -> Idle : Stop\n\
             state Active {\n[*] -> Child\n}\n--\n[*] -> Healthy",
        );
        assert!(code.contains("active_region: ActiveRegion::Active(active::Active::INITIAL)"));
        assert!(
            code.contains("self.transition(Self::Active(active::Active::INITIAL), event, frame)")
        );
        assert_eq!(code.matches("fn active<").count(), 1);
        assert!(code.contains("Self::Idle => visit.plain()"));
        assert!(code.contains("Self::Active(state) => visit.state(state)"));
    }

    #[test]
    fn any_event_keeps_its_position() {
        let code = render_body("[*] -> A\nA -> B : E [g]\nA -> C : *\nA -> D : E\nB -> A : F");

        let positions = [
            "/// A -> B : E [g]\n",
            "/// A -> C : *\n",
            "/// Never taken: A -> D : E\n",
        ]
        .map(|line| code.find(line).unwrap());
        assert!(positions.is_sorted(), "{positions:?}");
        assert_eq!(code.matches("/// A -> C : *").count(), 1);
        assert_eq!(code.matches("(Self::A, _)").count(), 1);
        assert!(!code.contains("(Self::A, Event::F(payload))"));
        assert!(!code.contains("(Self::B, Event::E(payload))"));
        assert!(!code.contains("self.transition(Self::D,"));
    }

    #[test]
    fn guarded_wildcard_shares_one_fallback_with_named_guards() {
        let code = render_body(
            "[*] -> A\nA -> B : Stop\nA -> A : -* / refuse [g || h]\n\
             A -> B : Go [ready]\nB -> A : Reset",
        );
        assert_eq!(code.matches("/// A -> A : -* / refuse").count(), 1);
        assert_eq!(
            code.matches("action(super::refuse, event, frame)").count(),
            1
        );
        assert_eq!(code.matches("Reaction::rejected()").count(), 1);
        let positions = [
            "(Self::A, Event::Stop(payload))",
            "&& (guard(super::g, event, frame) || guard(super::h, event, frame))",
            "(Self::A, Event::Go(payload))",
            "(Self::A, _) if !::core::matches!(event, Event::NoEvent) => Reaction::rejected()",
        ]
        .map(|line| code.find(line).unwrap());
        assert!(positions.is_sorted(), "{code}");
    }

    #[test]
    fn wildcard_is_unreachable_when_all_named_events_are_covered() {
        let code = render_body("[*] -> A\nA -> B : E\nA -> B : F\nA -> C : * [g]");
        assert_eq!(code.matches("/// Never taken: A -> C : * [g]").count(), 1);
        assert!(!code.contains("guard(super::g"));
        assert!(!code.contains("Reaction::rejected()"));
    }

    #[test]
    fn formatting_keeps_the_header_and_the_diagram_lines() {
        let code = format(&render_body("[*] -> A\nA -> B : E [g]"));

        assert!(
            code.starts_with("// Generated by plantstate-build from the diagram `M`"),
            "{code}"
        );
        let line = code.find("/// A -> B : E [g]\n").unwrap();
        let lines: Vec<_> = code[line..].lines().map(str::trim).take(3).collect();
        assert_eq!(
            lines,
            [
                "/// A -> B : E [g]",
                "/// ```",
                "fn dispatch_local(&mut self, event: &Event, frame: &mut Frame<'_>) -> Reaction {"
            ]
        );
        assert_eq!(format("fn broken("), "fn broken(");
    }

    #[test]
    fn anonymous_transitions_have_no_payload() {
        let code = render_body("[*] -> A\nA -> B : / a [g]\nA -> A : *\nB -> A : E");

        assert!(
            code.contains("if guard(super::g, event, frame) =>"),
            "{code}"
        );
        let start = code.find("(Self::A, Event::NoEvent)").unwrap();
        let end = code
            .find("(Self::A, _) if !::core::matches!(event, Event::NoEvent)")
            .unwrap();
        assert!(!code[start..end].contains("payload"), "{code}");
        assert!(code.contains("(Self::A, Event::NoEvent) => Reaction::rejected()"));
    }

    #[test]
    fn renders_guards() {
        let call = |path: &str| format!("guard(super::{path}, payload, frame)");
        let (a, b, c) = (call("a"), call("m::b"), call("c"));
        for (guard, expected) in [
            ("a", a.clone()),
            ("!a", format!("!{a}")),
            ("!(a && m::b) || c", format!("!({a} && {b}) || {c}")),
            ("(a || m::b) && c", format!("({a} || {b}) && {c}")),
        ] {
            let code = render_body(&format!("[*] -> A\nA -> A : E [{guard}]"));
            assert!(code.contains(&format!("if {expected} =>")), "{code}");
            assert!(
                code.contains(&format!("/// A -> A : E [{guard}]\n")),
                "{code}"
            );
        }
    }
}
