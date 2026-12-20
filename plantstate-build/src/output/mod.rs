//! Phase 4: generates the code for a valid model and writes it to a file.
//!
//! [`view`] prepares the data, the code itself is in the templates.

mod names;
mod view;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, io};

use handlebars::{Handlebars, handlebars_helper};

use crate::model::Diagram;

handlebars_helper!(module_name: |name: str| names::to_module_name(name));

const TEMPLATES: [(&str, &str); 5] = [
    // The whole file, rendered with a `view::Diagram`.
    ("diagram", include_str!("templates/diagram.hbs")),
    // The content of a module, rendered with a `view::Machine`. Used for the root and, recursively,
    // for all composite states.
    ("machine", include_str!("templates/machine.hbs")),
    // What happens once a transition is taken, rendered with a `Transition`.
    ("transition", include_str!("templates/transition.hbs")),
    // The body of `enter` and `exit`, rendered with a list of `Behavior`.
    ("behaviors", include_str!("templates/behaviors.hbs")),
    // The parameters of everything that can run an action. Used within a line.
    (
        "parameters",
        include_str!("templates/parameters.hbs").trim_ascii_end(),
    ),
];

pub fn render(diagram: &Diagram) -> String {
    let mut handlebars = Handlebars::new();
    handlebars.set_strict_mode(true);
    handlebars.register_escape_fn(|text| text.into());
    handlebars.register_helper("module_name", Box::new(module_name));
    for (name, template) in TEMPLATES {
        handlebars
            .register_template_string(name, template)
            .expect("the templates are valid");
    }
    handlebars
        .render("diagram", &view::Diagram::new(diagram))
        .expect("the templates match the data")
}

/// Writes the code to where `plantstate::include_machine!` looks for it.
pub fn write(name: &str, code: &str) -> io::Result<()> {
    let path = folder().join(format!("{name}.rs"));
    fs::create_dir_all(folder())?;
    fs::write(&path, code)?;

    // The code is fine without it, so this is allowed to fail, e.g. if there is no rustfmt.
    let _ = Command::new("rustfmt")
        .args(["--edition", "2024"])
        .arg(&path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    Ok(())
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

    const TEST: &str = r#"
    @startuml Player
    skinparam linetype polyline
    state Player{
        [*]-> Empty
        Stopped     -> Playing   : play
        Stopped     -> Open      : open_close    / open_drawer
        Stopped     -> Stopped   : stop

        Open        -> Empty     : open_close    / close_drawer               [can_close_drawer]
        Empty       --> Open     : open_close    / open_drawer
        Empty       ---> Stopped : cd_detected   / store_cd_info              [good_disk_format && always_true]
        Playing     --> Stopped  : stop          / stop_playback
        Playing     -> Paused    : pause
        Playing     --> Open     : open_close    / stop_playback, open_drawer
        Paused      -> Playing   : end_pause     / resume_playback
        Paused      --> Stopped  : stop          / stop_playback
        Paused      --> Open     : open_close    / stop_playback, open_drawer

        Playing : flag CDLoaded
        Playing : entry start_playback [always_true]
        Paused  : entry pause_playback
        Paused  : flag CDLoaded
        Stopped : flag CDLoaded
    }
    @enduml
    "#;

    /// Renders a diagram with the given content.
    fn render_body(body: &str) -> String {
        let source = format!("@startuml M\n{body}\n@enduml");
        render(&transform(&plantstate_puml::parse(&source).unwrap()))
    }

    #[test]
    fn foo() {
        let result = plantstate_puml::parse(TEST).unwrap();
        println!("{}", render(&transform(&result)));
    }

    #[test]
    fn any_event_keeps_its_position() {
        let code = render_body("[*] -> A\nA -> B : E [g]\nA -> C : *\nA -> D : E\nB -> A : F");

        let start = code.find("fn a_on_e(").unwrap();
        let positions = ["// A -> B : E [g]", "// A -> C : *", "guard: A -> D : E"]
            .map(|line| code[start..].find(line).unwrap());
        assert!(positions.is_sorted(), "{positions:?}");
        assert!(code.contains("fn a_on_f("));
        assert!(!code.contains("fn b_on_e("));
    }

    #[test]
    fn anonymous_transitions_have_no_payload() {
        let code = render_body("[*] -> A\nA -> B : / a [g]\nA -> A : *\nB -> A : E");

        assert!(code.contains("(Self::A(_), MEvent::NoEvent) =>"), "{code}");
        assert!(code.contains("if g(context, event) {"), "{code}");
        let start = code.find("fn a_on_no_event(").unwrap();
        let end = start + code[start..].find("Reaction::REJECTED").unwrap();
        assert!(!code[start..end].contains("payload"), "{code}");
        assert!(!code[start..end].contains("// A -> A : *"), "{code}");
    }

    #[test]
    fn renders_guards() {
        for (guard, expected) in [
            ("a", "a(context, payload)"),
            ("!a", "!a(context, payload)"),
            (
                "!(a && m::b) || c",
                "!(a(context, payload) && m::b(context, payload)) || c(context, payload)",
            ),
            (
                "(a || b) && c",
                "(a(context, payload) || b(context, payload)) && c(context, payload)",
            ),
        ] {
            let code = render_body(&format!("[*] -> A\nA -> A : E [{guard}]"));
            assert!(code.contains(&format!("if {expected} {{")), "{code}");
            assert!(code.contains(&format!("// A -> A : E [{guard}]")), "{code}");
        }
    }
}
