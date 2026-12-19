//! The changes between two revisions, read by the store.

use flux_git::{FileChange, FileStatus, GitError};

use crate::git::GitStore;

/// A file that differs, with its old path after a rename (the left side's path).
pub(in crate::git::ui::compare) type Changed = FileChange;

/// The left side's path of a file: where a renamed file came from.
pub(in crate::git::ui::compare) fn left_path(file: &Changed) -> String {
    match (file.status, &file.orig_path) {
        (FileStatus::Renamed, Some(orig)) => orig.clone(),
        _ => file.path.clone(),
    }
}

impl GitStore {
    /// The files a commit changed against its first parent, renames with their old paths (the
    /// first commit: everything it added).
    pub(in crate::git::ui::compare) fn commit_changes(
        &self,
        repo: usize,
        oid: &str,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Task<Result<Vec<Changed>, GitError>> {
        let oid = oid.to_string();
        self.read(repo, cx, move |repo| {
            match flux_git::diff_changes(repo, &format!("{oid}^"), Some(&oid)) {
                Ok(files) => Ok(files),
                // No parent: the root commit.
                Err(GitError::Failed { .. }) => Ok(flux_git::commit_files(repo, &oid)?
                    .into_iter()
                    .map(|(status, path)| FileChange {
                        status,
                        path,
                        orig_path: None,
                    })
                    .collect()),
                Err(err) => Err(err),
            }
        })
    }
}
