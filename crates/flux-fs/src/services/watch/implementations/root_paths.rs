use std::path::{Path, PathBuf};

use crate::rules::is_skipped;
use crate::services::watch::RootPaths;

impl RootPaths {
    pub(in crate::services::watch) fn new(root: &Path) -> Self {
        // Without Windows' `\\?\` prefix: events come as `C:\…`, and the real path catches a
        // root opened in another letter case.
        let canonical = flux_platform::path_style::canonicalize(root)
            .ok()
            .filter(|real| real != root);
        Self {
            root: root.to_path_buf(),
            canonical,
        }
    }

    /// An event path inside the project comes back with the `root` prefix; for paths outside the
    /// root, inside `.git` or about `.DS_Store`, the result is `None`.
    pub(in crate::services::watch) fn project_path(&self, path: &Path) -> Option<PathBuf> {
        let rest = path.strip_prefix(&self.root).ok().or_else(|| {
            let canonical = self.canonical.as_deref()?;
            path.strip_prefix(canonical).ok()
        })?;
        if rest.iter().any(is_skipped) {
            return None;
        }
        Some(self.root.join(rest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_paths_are_mapped_to_the_given_root() {
        let paths = RootPaths {
            root: PathBuf::from("/tmp/p"),
            canonical: Some(PathBuf::from("/private/tmp/p")),
        };
        let mapped = |path: &str| paths.project_path(Path::new(path));
        assert_eq!(
            mapped("/private/tmp/p/src/a.rs"),
            Some(PathBuf::from("/tmp/p/src/a.rs"))
        );
        assert_eq!(mapped("/tmp/p/a.rs"), Some(PathBuf::from("/tmp/p/a.rs")));
        assert_eq!(mapped("/tmp/p"), Some(PathBuf::from("/tmp/p")));
        assert_eq!(
            mapped("/tmp/p/.gitignore"),
            Some(PathBuf::from("/tmp/p/.gitignore"))
        );
        assert_eq!(mapped("/tmp/p/.git/index"), None);
        assert_eq!(mapped("/tmp/p/sub/.hg/store"), None);
        assert_eq!(mapped("/tmp/p/.DS_Store"), None);
        assert_eq!(mapped("/tmp/other/a.rs"), None);
        // Special names above the root don't get in the way.
        let paths = RootPaths {
            root: PathBuf::from("/x/.git/worktree"),
            canonical: None,
        };
        assert_eq!(
            paths.project_path(Path::new("/x/.git/worktree/a.rs")),
            Some(PathBuf::from("/x/.git/worktree/a.rs"))
        );
    }
}
