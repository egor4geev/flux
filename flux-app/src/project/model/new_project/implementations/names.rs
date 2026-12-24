use crate::project::model::new_project::NameError;

/// The longest name in bytes: the limit of APFS and of most file systems.
const MAX_BYTES: usize = 255;

/// Whether a new project's folder may have this name, trimmed at the edges by the caller.
pub(crate) fn check_name(name: &str) -> Result<(), NameError> {
    if name.trim().is_empty() {
        return Err(NameError::Empty);
    }
    if name == "." || name == ".." {
        return Err(NameError::Dots);
    }
    if name.contains(['/', '\\']) {
        return Err(NameError::Separator);
    }
    let refused = |c: &char| c.is_control() || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*');
    if let Some(c) = name.chars().find(refused) {
        return Err(NameError::Character(c));
    }
    if reserved_on_windows(name) {
        return Err(NameError::Reserved);
    }
    if name.ends_with(['.', ' ']) {
        return Err(NameError::Ending);
    }
    if name.len() > MAX_BYTES {
        return Err(NameError::TooLong);
    }
    Ok(())
}

/// The devices of Windows: `con`, and `con.txt` too.
pub(super) fn reserved_on_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_lowercase();
    if matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") {
        return true;
    }
    ["com", "lpt"].iter().any(|device| {
        stem.strip_prefix(device)
            .is_some_and(|port| matches!(port.as_bytes(), [b'1'..=b'9']))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_names_are_fine_in_any_language() {
        for name in [
            "atlas",
            "Мой проект",
            "it's & co",
            "проект 2",
            ".config",
            "v1.2",
            "日本",
            "🦀",
            "common",
            "com10",
            "console",
        ] {
            assert_eq!(check_name(name), Ok(()), "{name}");
        }
    }

    #[test]
    fn names_no_folder_can_have() {
        for (name, error) in [
            ("", NameError::Empty),
            ("  ", NameError::Empty),
            (".", NameError::Dots),
            ("..", NameError::Dots),
            ("a/b", NameError::Separator),
            ("/tmp/a", NameError::Separator),
            ("..\\a", NameError::Separator),
            ("C:", NameError::Character(':')),
            ("a\tb", NameError::Character('\t')),
            ("what?", NameError::Character('?')),
            ("CON", NameError::Reserved),
            ("aux.txt", NameError::Reserved),
            ("LPT1", NameError::Reserved),
            ("atlas.", NameError::Ending),
        ] {
            assert_eq!(check_name(name), Err(error), "{name:?}");
        }
        // The limit is in bytes: 128 Cyrillic letters are 256 of them.
        assert_eq!(check_name(&"я".repeat(128)), Err(NameError::TooLong));
        assert_eq!(check_name(&"я".repeat(127)), Ok(()));
    }
}
