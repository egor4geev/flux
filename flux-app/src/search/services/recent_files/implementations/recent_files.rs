use std::path::{Path, PathBuf};

use gpui::Global;

use crate::search::services::recent_files::RecentFiles;

/// How many files of a project are remembered.
const LIMIT: usize = 24;

impl Global for RecentFiles {}

impl RecentFiles {
    /// `path` is the latest file of the project `root`; one outside it isn't remembered.
    pub(in crate::search::services::recent_files) fn record(&mut self, root: &Path, path: &Path) {
        let Ok(path) = path.strip_prefix(root) else {
            return;
        };
        let files = match self.projects.get_mut(root) {
            Some(files) => files,
            None => self.projects.entry(root.to_path_buf()).or_default(),
        };
        files.retain(|file| file != path);
        files.insert(0, path.to_path_buf());
        files.truncate(LIMIT);
    }

    pub(in crate::search::services::recent_files) fn is_latest(
        &self,
        root: &Path,
        path: &Path,
    ) -> bool {
        let latest = self.projects.get(root).and_then(|files| files.first());
        latest.is_some_and(|latest| path.strip_prefix(root).is_ok_and(|path| path == latest))
    }

    pub(in crate::search::services::recent_files) fn of(&self, root: &Path) -> Vec<PathBuf> {
        self.projects.get(root).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_file_comes_first_and_only_once() {
        let mut recent = RecentFiles::default();
        let root = Path::new("/project");
        for path in ["a.rs", "src/b.rs", "a.rs", "a.rs"] {
            recent.record(root, &root.join(path));
        }
        recent.record(root, Path::new("/elsewhere/c.rs"));
        assert!(recent.is_latest(root, &root.join("a.rs")));
        assert!(!recent.is_latest(root, &root.join("src/b.rs")));
        assert_eq!(
            recent.of(root),
            [PathBuf::from("a.rs"), PathBuf::from("src/b.rs")]
        );
        assert!(recent.of(Path::new("/other")).is_empty());
        for index in 0..40 {
            recent.record(root, &root.join(index.to_string()));
        }
        assert_eq!(recent.of(root).len(), LIMIT);
    }
}
