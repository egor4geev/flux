use std::path::{Path, PathBuf};

use flux_git::{FileStatus, Repo, RepoStatus};

use crate::git::model::store::{Change, StatusIndex};

impl StatusIndex {
    pub(in crate::git::model::store) fn dir_status(&self, dir: &Path) -> Option<FileStatus> {
        let untracked = !self.untracked_dirs.is_empty()
            && dir.ancestors().any(|dir| self.untracked_dirs.contains(dir));
        if untracked {
            Some(FileStatus::Untracked)
        } else if self.changed_dirs.contains(dir) {
            Some(FileStatus::Modified)
        } else {
            None
        }
    }

    /// The lookups over the repositories' statuses and their wholly untracked directories.
    pub(in crate::git::model::store) fn build<'a>(
        root: Option<&Path>,
        repos: impl Iterator<Item = (&'a Repo, &'a RepoStatus, &'a [PathBuf])>,
    ) -> Self {
        let mut index = StatusIndex::default();
        for (repo_index, (repo, status, untracked_dirs)) in repos.enumerate() {
            for change in &status.entries {
                let path = repo.absolute(&change.path);
                index.statuses.insert(path.clone(), change.status);
                if change.status != FileStatus::Untracked {
                    let stop = match root {
                        Some(root) if path.starts_with(root) => root,
                        _ => repo.work_dir.as_path(),
                    };
                    for dir in path.ancestors().skip(1) {
                        // Directories are added deepest first: a known one has its parents too.
                        if !dir.starts_with(stop) || !index.changed_dirs.insert(dir.to_path_buf()) {
                            break;
                        }
                    }
                }
                index.changes.push(Change {
                    repo: repo_index,
                    path,
                    relative: change.path.clone(),
                    orig_path: change.orig_path.as_deref().map(|orig| repo.absolute(orig)),
                    status: change.status,
                    conflict: change.conflict,
                });
            }
            index.untracked_dirs.extend(untracked_dirs.iter().cloned());
        }
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_git::StatusEntry;

    #[test]
    fn index_colors_directories() {
        let repo = Repo {
            work_dir: PathBuf::from("/p"),
            git_dir: PathBuf::from("/p/.git"),
            common_dir: PathBuf::from("/p/.git"),
        };
        let entry = |path: &str, status| StatusEntry {
            path: path.into(),
            orig_path: None,
            status,
            staged: false,
            unstaged: true,
            conflict: None,
        };
        let status = RepoStatus {
            entries: vec![
                entry("src/app/main.rs", FileStatus::Modified),
                entry("notes/todo.md", FileStatus::Untracked),
                entry("src/new.rs", FileStatus::Untracked),
            ],
            ..Default::default()
        };
        let untracked = [PathBuf::from("/p/notes")];
        let index = StatusIndex::build(
            Some(Path::new("/p")),
            [(&repo, &status, &untracked[..])].into_iter(),
        );
        assert_eq!(index.changes.len(), 3);
        assert_eq!(
            index.statuses.get(Path::new("/p/src/new.rs")),
            Some(&FileStatus::Untracked)
        );
        // A tracked change colors its directories up to the root; untracked files don't.
        assert_eq!(
            index.dir_status(Path::new("/p/src")),
            Some(FileStatus::Modified)
        );
        assert_eq!(
            index.dir_status(Path::new("/p/src/app")),
            Some(FileStatus::Modified)
        );
        assert!(index.changed_dirs.contains(Path::new("/p")));
        assert!(!index.changed_dirs.contains(Path::new("/")));
        // A wholly untracked directory, and what's inside it.
        assert_eq!(
            index.dir_status(Path::new("/p/notes")),
            Some(FileStatus::Untracked)
        );
        assert_eq!(
            index.dir_status(Path::new("/p/notes/sub")),
            Some(FileStatus::Untracked)
        );
        assert_eq!(index.dir_status(Path::new("/p/docs")), None);
    }
}
