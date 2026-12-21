use std::path::{Path, PathBuf};

/// Whether the npm package `name` matches `pattern`: part by part (`@scope/name`), each a glob.
pub(in crate::services::config) fn dependency_matches(pattern: &str, name: &str) -> bool {
    let (pattern, name): (Vec<&str>, Vec<&str>) =
        (pattern.split('/').collect(), name.split('/').collect());
    pattern.len() == name.len()
        && pattern
            .iter()
            .zip(&name)
            .all(|(pattern, part)| flux_platform::glob::glob_matches(pattern, part))
}

/// The folder of the nearest `package.json` above `file` — for a file in the project, not above
/// its `root`.
pub fn package_dir(root: &Path, file: &Path) -> Option<PathBuf> {
    let mut dir = file.parent();
    while let Some(current) = dir {
        if current.join("package.json").is_file() {
            return Some(current.to_path_buf());
        }
        if current == root {
            return None;
        }
        dir = current.parent();
    }
    None
}
