//! File paths in terminal output resolved on disk: what a [`Link`](crate::Link)'s path opens.

use std::path::{Component, Path, PathBuf};

use flux_platform::PathStyle;

/// A path from the output resolved to an existing file or directory: absolute, `~/…`, relative to
/// `cwd` (the shell's directory), then relative to `root` (the project). git's `a/` and `b/`
/// prefixes (`git diff`) are dropped if the path as written doesn't exist.
pub fn resolve(path: &str, cwd: Option<&Path>, root: Option<&Path>) -> Option<PathBuf> {
    let find = |path: &str| {
        let path = expand_home(path)?;
        if path.is_absolute() {
            return existing(&path);
        }
        [cwd, root]
            .into_iter()
            .flatten()
            .find_map(|base| existing(&base.join(&path)))
    };
    find(path).or_else(|| {
        let stripped = path
            .strip_prefix("a/")
            .or_else(|| path.strip_prefix("b/"))?;
        find(stripped)
    })
}

/// `~` and `~/…` (on Windows `~\…` too) in the home directory.
fn expand_home(path: &str) -> Option<PathBuf> {
    let separator = |c| PathStyle::NATIVE.is_separator(c);
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(separator) => {
            let home = flux_platform::paths::home().map(std::ffi::OsString::from)?;
            Some(PathBuf::from(home).join(rest.trim_start_matches(separator)))
        }
        _ => Some(PathBuf::from(path)),
    }
}

/// The path without `.` and `..` (lexically, symlinks stay), if something exists there.
fn existing(path: &Path) -> Option<PathBuf> {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normal.pop() {
                    normal.push(component);
                }
            }
            other => normal.push(other),
        }
    }
    normal.exists().then_some(normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_finds_existing_paths_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        let cwd = root.join("crates/app");
        std::fs::create_dir_all(cwd.join("src")).unwrap();
        std::fs::write(cwd.join("src/main.rs"), "").unwrap();
        std::fs::write(root.join("Cargo.toml"), "").unwrap();

        let cwd = Some(cwd.as_path());
        let root = Some(root.as_path());
        let found = |path: &str| resolve(path, cwd, root);
        let expected = dir.path().join("project/crates/app/src/main.rs");
        assert_eq!(found("src/main.rs"), Some(expected.clone()));
        assert_eq!(found("./src/../src/main.rs"), Some(expected.clone()));
        // Relative to the project when not in the shell's directory.
        assert_eq!(
            found("Cargo.toml"),
            Some(dir.path().join("project/Cargo.toml"))
        );
        assert_eq!(found("b/src/main.rs"), Some(expected.clone()));
        assert_eq!(found(expected.to_str().unwrap()), Some(expected));
        assert_eq!(
            found("src"),
            Some(dir.path().join("project/crates/app/src"))
        );
        assert_eq!(found("nope.rs"), None);
        assert_eq!(resolve("src/main.rs", None, None), None);
    }

    #[test]
    fn home_is_expanded() {
        let home = flux_platform::paths::home().unwrap();
        assert_eq!(expand_home("~"), Some(home.clone()));
        assert_eq!(expand_home("~/x/y"), Some(home.join("x/y")));
        assert_eq!(expand_home("~user/x"), Some(PathBuf::from("~user/x")));
    }
}
