//! The changed files of the selected commits: merged across them, the sides of a file's diff.

use flux_git::{CommitDetails, FileStatus};

use crate::model::commit::details::{ChangedFile, ListedFile};
use flux_base::i18n::tr;
use flux_editor::diff_view::DiffSide;

/// git's empty tree: the left side of a root commit's files.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// What a selection reads: the commits in detail and their files together.
pub(crate) type Details = (Vec<CommitDetails>, Vec<ChangedFile>);

/// The files of several commits (newest first) together: a file once, with the newest change's
/// status and paths; its diff goes from before the oldest commit that touched it to the newest.
pub(crate) fn merge_files(commits: &[CommitDetails]) -> Vec<ChangedFile> {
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

/// The sides of a file's diff: the file before (its old path after a rename) and after.
fn diff_sides(file: &ChangedFile) -> (DiffSide, DiffSide) {
    let short = |rev: &str| -> String {
        if rev == EMPTY_TREE {
            tr("Empty").to_string()
        } else {
            rev.chars().take(7).collect()
        }
    };
    let left_path = file
        .change
        .orig_path
        .clone()
        .unwrap_or_else(|| file.change.path.clone());
    (
        DiffSide::Revision {
            rev: file.from.clone(),
            path: left_path,
            label: short(&file.from),
        },
        DiffSide::Revision {
            rev: file.to.clone(),
            path: file.change.path.clone(),
            label: short(&file.to),
        },
    )
}

/// The files as the list of changed files takes them.
pub(crate) fn listed_files(files: Vec<ChangedFile>) -> Vec<ListedFile> {
    files
        .into_iter()
        .map(|file| {
            let (left, right) = diff_sides(&file);
            ListedFile {
                change: file.change,
                left,
                right,
            }
        })
        .collect()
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

    #[test]
    fn a_root_commit_s_file_diffs_with_the_empty_tree_under_its_old_name() {
        let file = ChangedFile {
            change: FileChange {
                status: FileStatus::Renamed,
                path: "new.rs".into(),
                orig_path: Some("old.rs".into()),
            },
            from: EMPTY_TREE.into(),
            to: "0123456789abcdef".into(),
        };
        let (left, right) = diff_sides(&file);
        assert!(
            matches!(left, DiffSide::Revision { ref path, ref label, .. } if path == "old.rs" && label == "Empty")
        );
        assert!(
            matches!(right, DiffSide::Revision { ref path, ref label, .. } if path == "new.rs" && label == "0123456")
        );
    }
}
