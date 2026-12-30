use std::fs;
use std::path::{Path, PathBuf};

pub(in crate::model) fn read(root: &Path, name: &str) -> Option<String> {
    let path = root.join(name);
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    fs::read_to_string(path).ok()
}

pub(in crate::model) fn children(root: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
}

pub(in crate::model) fn dirs(root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = children(root)
        .filter(|p| !p.is_symlink() && p.is_dir())
        .collect();
    paths.sort();
    paths
}

pub(in crate::model) fn manifest(root: &Path, name: &str) -> Option<toml::Table> {
    toml::from_str(&read(root, name)?).ok()
}

pub(in crate::model) fn json(root: &Path, name: &str) -> Option<serde_json::Value> {
    serde_json::from_str(&read(root, name)?).ok()
}

/// The folders `path` is in, from the nearest to `root`.
pub(in crate::model) fn folders<'a>(
    root: &'a Path,
    path: &'a Path,
) -> impl Iterator<Item = &'a Path> {
    path.ancestors()
        .skip(1)
        .take_while(move |folder| folder.starts_with(root))
}

/// Whether `file`, a path with `/` between the names, belongs to an installed package.
pub(in crate::model) fn in_library(file: &str) -> bool {
    file.split('/')
        .any(|folder| matches!(folder, "node_modules" | "site-packages"))
}

/// `path` from `root`, with `/` between the names; empty — `root` itself.
pub(in crate::model) fn relative(root: &Path, path: &Path) -> Option<String> {
    let names: Vec<_> = path
        .strip_prefix(root)
        .ok()?
        .iter()
        .map(|name| name.to_string_lossy())
        .collect();
    Some(names.join("/"))
}
