//! The folders on the way to a file.

use std::path::{Component, Path};

use crate::workspace::path_bar::Crumb;

/// The folders from the project's root to the file; for a file elsewhere, from the home folder
/// (`~`) or from the root of the disk.
pub(super) fn crumbs(path: &Path, root: Option<&Path>, home: Option<&Path>) -> Vec<Crumb> {
    let Some(folder) = path.parent() else {
        return Vec::new();
    };
    if let Some((root, inside)) =
        root.and_then(|root| Some((root, folder.strip_prefix(root).ok()?)))
    {
        let mut dir = root.to_path_buf();
        return inside
            .components()
            .map(|component| {
                dir.push(component);
                Crumb {
                    name: component.as_os_str().to_string_lossy().into_owned(),
                    dir: Some(dir.clone()),
                }
            })
            .collect();
    }
    let elsewhere = |name: String| Crumb { name, dir: None };
    let named = |folder: &Path| -> Vec<Crumb> {
        folder
            .components()
            .filter(|component| !matches!(component, Component::RootDir))
            .map(|component| elsewhere(component.as_os_str().to_string_lossy().into_owned()))
            .collect()
    };
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(inside) => std::iter::once(elsewhere("~".into()))
            .chain(named(inside))
            .collect(),
        None => named(folder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(path: &str) -> Vec<String> {
        let (root, home) = (Path::new("/Users/ann/prism"), Path::new("/Users/ann"));
        crumbs(Path::new(path), Some(root), Some(home))
            .into_iter()
            .map(|crumb| crumb.name)
            .collect()
    }

    #[test]
    fn folders_go_from_the_root_of_the_project() {
        assert_eq!(
            names("/Users/ann/prism/src/colors/palette.rs"),
            ["src", "colors"]
        );
        assert!(names("/Users/ann/prism/Cargo.toml").is_empty());
        let root = Path::new("/p");
        let crumbs = crumbs(Path::new("/p/src/colors/a.rs"), Some(root), None);
        assert_eq!(crumbs[1].dir.as_deref(), Some(Path::new("/p/src/colors")));
    }

    #[test]
    fn a_file_elsewhere_goes_from_home_and_has_nothing_to_show_in_the_tree() {
        assert_eq!(names("/Users/ann/notes/todo.md"), ["~", "notes"]);
        assert_eq!(names("/etc/ssh/config"), ["etc", "ssh"]);
        // A project whose name only begins the same.
        assert_eq!(names("/Users/ann/prism-old/a.rs"), ["~", "prism-old"]);
        let all = crumbs(Path::new("/etc/hosts"), None, None);
        assert!(all.iter().all(|crumb| crumb.dir.is_none()));
    }
}
