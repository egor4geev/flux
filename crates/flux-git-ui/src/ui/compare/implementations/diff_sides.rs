//! The sides of a file's diff.

use flux_git::{FileChange, FileStatus};

use crate::model::branches::dialogs::revision_label;
use crate::model::commit::details::ListedFile;
use flux_editor::diff_view::DiffSide;

/// The files that differ, each with its sides: the left revision's version (a renamed file — under its
/// old path) and the right one's (`None` — the working copy).
pub(in crate::ui::compare) fn compared_files(
    left: &str,
    right: Option<&str>,
    files: Vec<FileChange>,
) -> Vec<ListedFile> {
    let revision = |rev: &str, path: String| DiffSide::Revision {
        rev: rev.to_string(),
        path,
        label: revision_label(rev),
    };
    files
        .into_iter()
        .map(|change| {
            let old_path = match (change.status, &change.orig_path) {
                (FileStatus::Renamed, Some(old)) => old.clone(),
                _ => change.path.clone(),
            };
            ListedFile {
                left: revision(left, old_path),
                right: match right {
                    Some(right) => revision(right, change.path.clone()),
                    None => DiffSide::WorkingCopy,
                },
                change,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_file_is_read_under_its_old_path_on_the_left() {
        let renamed = || FileChange {
            status: FileStatus::Renamed,
            path: "new.rs".into(),
            orig_path: Some("old.rs".into()),
        };
        let file = &compared_files("main", Some("feature/x"), vec![renamed()])[0];
        let side = |rev: &str, path: &str| DiffSide::Revision {
            rev: rev.into(),
            path: path.into(),
            label: rev.into(),
        };
        assert_eq!(file.left, side("main", "old.rs"));
        assert_eq!(file.right, side("feature/x", "new.rs"));
        let file = &compared_files("main", None, vec![renamed()])[0];
        assert_eq!(file.right, DiffSide::WorkingCopy);
    }
}
