//! The history of a file: its revisions, its lines in HEAD, the sides of a revision's diff.

use std::path::PathBuf;

use flux_git::{FileRevision, LogCommit};

use crate::editor::diff_view::DiffSide;
use crate::git::GitStore;

pub(in crate::git::ui::log::view) fn split_revisions(
    revisions: Vec<FileRevision>,
) -> (Vec<LogCommit>, Vec<FileRevision>) {
    (
        revisions
            .iter()
            .map(|revision| revision.commit.clone())
            .collect(),
        revisions,
    )
}

/// How many lines a file has in HEAD (to keep `git log -L` within it).
pub(in crate::git::ui::log::view) fn lines_in_head(
    repo: &flux_git::Repo,
    path: &str,
) -> Option<u32> {
    let text = repo
        .git()
        .read_only()
        .args(["show", &format!("HEAD:{path}")])
        .output_string()
        .ok()?;
    Some(text.lines().count().max(1) as u32)
}

/// A history's diff sides: the file at the commit's parent (under its old name after a rename)
/// and at the commit.
pub(in crate::git::ui::log::view) fn history_sides(
    commit: &LogCommit,
    revision: &FileRevision,
) -> (DiffSide, DiffSide) {
    let short = commit.short().to_string();
    (
        DiffSide::Revision {
            rev: format!("{}^", commit.oid),
            path: revision
                .orig_path
                .clone()
                .unwrap_or_else(|| revision.path.clone()),
            label: format!("{short}^"),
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
