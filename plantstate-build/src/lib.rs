//! Generates Rust code from the PlantUML diagrams in a folder. Meant to be used in a build script.
//!
//! Call [`generate`] from `build.rs`:
//!
//! ```no_run
//! plantstate_build::generate(["src/machines"]);
//! ```
//!
//! The generated code is included with `plantstate::include_machine!` and runs on `plantstate`.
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
//! [`plantstate-build`]: crate
//! [`plantstate-puml`]: https://docs.rs/plantstate-puml
//!
//! # Phases
//!
//! Every diagram goes through five phases:
//!
//! 1. **Parse** the file into a syntax tree, see [`plantstate_puml`].
//! 2. **Transform** the syntax tree into a `model` of what the diagram means.
//! 3. **Validate** the model and its Rust namespaces.
//! 4. **Resolve names** and paths for the generated Rust.
//! 5. **Output** the code from the resolved diagram.

mod error;
mod model;
mod names;
mod output;
mod transform;
mod validate;

use std::collections::HashSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::{fs, io, process};

pub use error::GenerationError;

/// Generates the code for all `.puml` files in `folders` and their subfolders, to be included with
/// `plantstate::include_machine!`.
///
/// This has to be called from a build script, once and with all folders. It fails the build if
/// there is a problem with any of the diagrams.
pub fn generate<P: AsRef<Path>>(folders: impl IntoIterator<Item = P>) {
    output::clear();

    let mut names = HashSet::new();
    let mut failed = false;
    for folder in folders {
        let folder = folder.as_ref();
        println!("cargo::rerun-if-changed={}", folder.display());

        let mut diagrams = Vec::new();
        if let Err(error) = find_diagrams(folder, &mut diagrams) {
            report(folder, &error.into());
            failed = true;
        }
        diagrams.sort();

        for path in diagrams {
            if let Err(error) = generate_diagram(&path, &mut names) {
                report(&path, &error);
                failed = true;
            }
        }
    }

    if failed {
        process::exit(1);
    }
}

/// Generates the code for a single diagram.
pub fn generate_from_puml(path: &Path) -> Result<(), GenerationError> {
    generate_diagram(path, &mut HashSet::new())
}

/// `names` are the diagrams generated so far. The name of the file does not matter.
fn generate_diagram(path: &Path, names: &mut HashSet<String>) -> Result<(), GenerationError> {
    let source = fs::read_to_string(path)?;

    let syntax_tree = plantstate_puml::parse(&source)?;
    let diagram = transform::transform(&syntax_tree);
    let scopes = validate::validate(&diagram)?;
    if !names.insert(diagram.name.into()) {
        return Err(GenerationError::DuplicateDiagram(diagram.name.into()));
    }
    let resolved = names::Diagram::new(&diagram, scopes);
    output::write(&resolved)?;

    Ok(())
}

fn find_diagrams(folder: &Path, diagrams: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            find_diagrams(&path, diagrams)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "puml")
        {
            diagrams.push(path);
        }
    }
    Ok(())
}

/// Lets cargo show the error.
fn report(path: &Path, error: &GenerationError) {
    let path = path.display();
    match error.source() {
        Some(source) => println!("cargo::error={path}: {error}: {source}"),
        None => println!("cargo::error={path}: {error}"),
    }
}
