//! Reading the details of the selected commits and the files they changed.

use flux_git::{CommitDetails, FileStatus, GitError};
use gpui::Context;

use crate::git::GitStore;
use crate::git::ui::commit::details::ChangedFile;

/// git's empty tree: the left side of a root commit's files.
pub(in crate::git::ui::commit::details) const EMPTY_TREE: &str =
    "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// At most this many selected commits are read in detail.
const MAX_COMMITS: usize = 50;

/// What a selection reads: the commits in detail and their files together.
pub(in crate::git::ui::commit::details) type Details = (Vec<CommitDetails>, Vec<ChangedFile>);

impl GitStore {
    /// The details of commits (newest first, at most [`MAX_COMMITS`]) and the files they changed
    /// together.
    pub(in crate::git::ui::commit::details) fn commits_details(
        &self,
        repo: usize,
        oids: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<Result<Details, GitError>> {
        self.read(repo, cx, move |repo| {
            let commits = oids
                .iter()
                .take(MAX_COMMITS)
                .map(|oid| flux_git::log::commit_details(repo, oid))
                .collect::<Result<Vec<_>, _>>()?;
            let files = merge_files(&commits);
            Ok((commits, files))
        })
    }
}

/// The files of several commits (newest first) together: a file once, with the newest change's
/// status and paths; its diff goes from before the oldest commit that touched it to the newest.
fn merge_files(commits: &[CommitDetails]) -> Vec<ChangedFile> {
    let mut files: Vec<ChangedFile> = Vec::new();
    for details in commits {
        let parent = details
            .commit
            .parents
            .first()
            .cloned()
            .unwrap_or_else(|| EMPTY_TREE.to_string());
        for change in &details.files {
            // An older commit's file under its newer path (before a rename) or the same path.
            let known = files.iter_mut().find(|file| {
                file.change.path == change.path
                    || file.change.orig_path.as_deref() == Some(change.path.as_str())
            });
            match known {
                Some(file) => {
                    file.from = parent.clone();
                    if file.change.orig_path.as_deref() == Some(change.path.as_str()) {
                        file.change.orig_path =
                            change.orig_path.clone().or(Some(change.path.clone()));
                    }
                    if change.status == FileStatus::Added {
                        file.change.status = FileStatus::Added;
                        file.change.orig_path = None;
                    }
                }
                None => files.push(ChangedFile {
                    change: change.clone(),
                    from: parent.clone(),
                    to: details.commit.oid.clone(),
                }),
            }
        }
    }
    files.sort_by(|a, b| a.change.path.cmp(&b.change.path));
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_git::{FileChange, LogCommit};

    fn commit(
        oid: &str,
        parent: Option<&str>,
        files: &[(FileStatus, &str, Option<&str>)],
    ) -> CommitDetails {
        CommitDetails {
            commit: LogCommit {
                oid: oid.into(),
                parents: parent.into_iter().map(String::from).collect(),
                summary: String::new(),
                author: String::new(),
                author_email: String::new(),
                author_time: 0,
                committer: String::new(),
                commit_time: 0,
            },
            message: String::new(),
            committer_email: String::new(),
            files: files
                .iter()
                .map(|(status, path, orig)| FileChange {
                    status: *status,
                    path: path.to_string(),
                    orig_path: orig.map(String::from),
                })
                .collect(),
        }
    }

    #[test]
    fn files_of_several_commits_span_them() {
        // Newest first: c3 renames old.rs → new.rs, c1 modified old.rs; c2 adds b.rs.
        let commits = [
            commit(
                "c3",
                Some("c2"),
                &[(FileStatus::Renamed, "new.rs", Some("old.rs"))],
            ),
            commit("c2", Some("c1"), &[(FileStatus::Added, "b.rs", None)]),
            commit("c1", None, &[(FileStatus::Modified, "old.rs", None)]),
        ];
        let files = merge_files(&commits);
        assert_eq!(files.len(), 2);
        let renamed = files.iter().find(|f| f.change.path == "new.rs").unwrap();
        assert_eq!(
            (renamed.from.as_str(), renamed.to.as_str()),
            (EMPTY_TREE, "c3")
        );
        assert_eq!(renamed.change.orig_path.as_deref(), Some("old.rs"));
        let added = files.iter().find(|f| f.change.path == "b.rs").unwrap();
        assert_eq!((added.from.as_str(), added.to.as_str()), ("c1", "c2"));
    }
}
