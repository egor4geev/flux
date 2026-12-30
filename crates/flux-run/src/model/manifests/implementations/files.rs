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
