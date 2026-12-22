use std::ops::Range;
use std::path::Path;

use flux_fs::validate_name;

use crate::project::model::file_tree::EditTarget;

// --- Pure logic ---

pub(in crate::project) fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// What to select when renaming: the name without its extension (as in Finder); for a directory, or
/// for a name that starts with a dot (`.gitignore`), the whole name. In characters.
pub(in crate::project) fn stem_range(name: &str, is_dir: bool) -> Range<usize> {
    let len = name.chars().count();
    match name.rfind('.') {
        Some(dot) if dot > 0 && !is_dir => 0..name[..dot].chars().count(),
        _ => 0..len,
    }
}

/// Validates a name before the operation. The new name may be a path: `src/new/mod.rs` also creates
/// the directories, so every part is checked.
pub(in crate::project) fn check_name(target: &EditTarget, name: &str) -> Result<(), String> {
    let check = |part: &str| validate_name(part).map_err(|error| error.to_string());
    match target {
        EditTarget::Rename { .. } => check(name),
        EditTarget::New { .. } => {
            if name.trim_matches('/').is_empty() {
                return check("");
            }
            name.split('/')
                .filter(|part| !part.is_empty())
                .try_for_each(check)
        }
    }
}

/// Path relative to the root, with `/` separators; the root itself is `.`.
pub(in crate::project) fn relative_path(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rest) if rest.as_os_str().is_empty() => ".".into(),
        Ok(rest) => rest
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_fs::EntryKind;
    use std::path::PathBuf;

    #[test]
    fn display_name_uses_the_last_component_or_the_whole_path() {
        assert_eq!(display_name(Path::new("/p/main.rs")), "main.rs");
        assert_eq!(display_name(Path::new("/")), "/");
    }

    #[test]
    fn rename_selects_the_name_without_extension() {
        assert_eq!(stem_range("main.rs", false), 0..4);
        assert_eq!(stem_range("archive.tar.gz", false), 0..11);
        assert_eq!(stem_range(".gitignore", false), 0..10);
        assert_eq!(stem_range("Makefile", false), 0..8);
        assert_eq!(stem_range("заметки.md", false), 0..7);
        assert_eq!(stem_range("v1.2", true), 0..4);
    }

    #[test]
    fn new_names_may_be_paths_but_every_part_is_checked() {
        let new = EditTarget::New {
            dir: PathBuf::from("/p"),
            kind: EntryKind::File,
        };
        let rename = EditTarget::Rename {
            path: PathBuf::from("/p/a.rs"),
        };
        assert!(check_name(&new, "src/new/mod.rs").is_ok());
        assert!(check_name(&new, "/").is_err());
        assert!(check_name(&new, "").is_err());
        assert!(check_name(&new, "a/../b").is_err());
        assert!(check_name(&rename, "b.rs").is_ok());
        assert!(check_name(&rename, "dir/b.rs").is_err());
    }

    #[test]
    fn relative_paths_use_slashes() {
        let root = Path::new("/p");
        assert_eq!(
            relative_path(root, Path::new("/p/src/main.rs")),
            "src/main.rs"
        );
        assert_eq!(relative_path(root, root), ".");
        assert_eq!(relative_path(root, Path::new("/q/x")), "/q/x");
    }
}
