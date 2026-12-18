//! The sides of a file's diff, of the whole comparison or of one commit.

use flux_git::CommitInfo;

use crate::editor::diff_view::DiffSide;
use crate::git::ui::compare::{Changed, left_path};

/// The sides of a file of the Files list: comparing with the current branch — its version and the
/// target's; with the working tree — the target's and the working copy.
pub(in crate::git::ui::compare) fn files_sides(
    target: &str,
    current: Option<&(String, String)>,
    file: &Changed,
) -> (DiffSide, DiffSide) {
    let old_path = left_path(file);
    match current {
        Some((rev, label)) => (
            DiffSide::Revision {
                rev: rev.clone(),
                path: old_path,
                label: label.clone(),
            },
            DiffSide::Revision {
                rev: target.to_string(),
                path: file.path.clone(),
                label: target.to_string(),
            },
        ),
        None => (
            DiffSide::Revision {
                rev: target.to_string(),
                path: old_path,
                label: target.to_string(),
            },
            DiffSide::WorkingCopy,
        ),
    }
}

/// The sides of a file of a commit: the commit's first parent and the commit.
pub(in crate::git::ui::compare) fn commit_sides(
    commit: &CommitInfo,
    file: &Changed,
) -> (DiffSide, DiffSide) {
    (
        DiffSide::Revision {
            rev: format!("{}^", commit.oid),
            path: left_path(file),
            label: format!("{}^", commit.short),
        },
        DiffSide::Revision {
            rev: commit.oid.clone(),
            path: file.path.clone(),
            label: commit.short.clone(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_git::FileStatus;

    #[test]
    fn sides_follow_what_is_compared() {
        let renamed = Changed {
            status: FileStatus::Renamed,
            path: "new.rs".into(),
            orig_path: Some("old.rs".into()),
        };
        let current = ("main".to_string(), "main".to_string());
        let (left, right) = files_sides("feature/x", Some(&current), &renamed);
        assert_eq!(
            left,
            DiffSide::Revision {
                rev: "main".into(),
                path: "old.rs".into(),
                label: "main".into()
            }
        );
        assert_eq!(
            right,
            DiffSide::Revision {
                rev: "feature/x".into(),
                path: "new.rs".into(),
                label: "feature/x".into()
            }
        );
        let (left, right) = files_sides("feature/x", None, &renamed);
        assert!(matches!(left, DiffSide::Revision { ref rev, .. } if rev == "feature/x"));
        assert_eq!(right, DiffSide::WorkingCopy);
        let commit = CommitInfo {
            oid: "4d7de13a".into(),
            short: "4d7de13".into(),
            summary: String::new(),
            author: String::new(),
            time: 0,
        };
        let (left, right) = commit_sides(&commit, &renamed);
        assert!(
            matches!(left, DiffSide::Revision { ref rev, ref path, .. } if rev == "4d7de13a^" && path == "old.rs")
        );
        assert!(matches!(right, DiffSide::Revision { ref rev, .. } if rev == "4d7de13a"));
    }
}
