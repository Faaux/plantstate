//! Names and paths in the generated code.

/// Converts a name to snake case, keeping acronyms together: `CDLoaded` becomes `cd_loaded`.
pub fn to_module_name(name: &str) -> String {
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

/// Paths in the diagram are relative to the module of the user. `use super::*` takes care of most of
/// them, only `self` and `super` have another meaning within the generated modules.
///
/// `depth` is the number of modules between the generated code and the module of the user.
pub fn resolve(path: &str, depth: usize) -> String {
    let path = path.strip_prefix("self::").unwrap_or(path);
    if path.starts_with("super::") {
        "super::".repeat(depth) + path
    } else {
        path.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(to_module_name(name), expected);
        }
    }

    #[test]
    fn resolves_paths() {
        for (path, depth, expected) in [
            ("a", 2, "a"),
            ("a::b", 2, "a::b"),
            ("crate::a", 2, "crate::a"),
            ("self::a", 1, "a"),
            ("super::a", 1, "super::super::a"),
            ("self::super::super::a", 2, "super::super::super::super::a"),
        ] {
            assert_eq!(resolve(path, depth), expected);
        }
    }
}
