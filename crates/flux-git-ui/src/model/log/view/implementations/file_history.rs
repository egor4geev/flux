//! The history of a file: its revisions, the sides of a revision's diff (its lines in HEAD are read
//! by `services::log::view`).

use std::path::PathBuf;

use flux_git::{FileRevision, LogCommit};

use crate::GitStore;
use flux_editor::diff_view::DiffSide;

pub(crate) fn split_revisions(revisions: Vec<FileRevision>) -> (Vec<LogCommit>, Vec<FileRevision>) {
    (
        revisions
            .iter()
            .map(|revision| revision.commit.clone())
            .collect(),
        revisions,
    )
}

/// A history's diff sides: the file at the commit's parent (under its old name after a rename)
/// and at the commit.
pub(crate) fn history_sides(commit: &LogCommit, revision: &FileRevision) -> (DiffSide, DiffSide) {
    let short = commit.short().to_string();
    let parent = commit.parents.first();
    (
        DiffSide::Revision {
            rev: format!("{}^", commit.oid),
            path: revision
                .orig_path
                .clone()
                .unwrap_or_else(|| revision.path.clone()),
            label: match parent {
                Some(parent) => parent.chars().take(short.len()).collect(),
                None => format!("{short}^"),
            },
        },
        DiffSide::Revision {
            rev: commit.oid.clone(),
            path: revision.path.clone(),
            label: short,
        },
    )
}

/// The repository-relative path of a file of the project and its repository.
pub fn relative_in_repo(git: &GitStore, path: &std::path::Path) -> Option<(usize, String)> {
    let repo = git.repo_index(path)?;
    let work_dir: PathBuf = git.repos().get(repo)?.repo.work_dir.clone();
    let relative = path.strip_prefix(&work_dir).ok()?;
    Some((repo, relative.to_string_lossy().replace('\\', "/")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_git::FileStatus;

    #[test]
    fn history_diff_uses_the_old_name_on_the_left() {
        let commit = LogCommit {
            oid: "0123456789abcdef".into(),
            parents: vec!["fedcba".into()],
            summary: "Rename".into(),
            author: "A".into(),
            author_email: "a@x".into(),
            author_time: 0,
            committer: "A".into(),
            commit_time: 0,
        };
        let revision = FileRevision {
            commit: commit.clone(),
            path: "docs/journal.md".into(),
            orig_path: Some("docs/notes.md".into()),
            status: FileStatus::Renamed,
        };
        let (left, right) = history_sides(&commit, &revision);
        assert!(
            matches!(left, DiffSide::Revision { ref path, ref rev, .. } if path == "docs/notes.md" && rev == "0123456789abcdef^")
        );
        assert!(matches!(right, DiffSide::Revision { ref path, .. } if path == "docs/journal.md"));
    }
}
