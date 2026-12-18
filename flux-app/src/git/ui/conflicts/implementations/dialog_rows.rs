//! The rows of the dialog, grouped by repository when there are several.

use crate::git::Change;
use crate::git::ui::conflicts::Row;

// --- The dialog ---

/// The rows: the conflicted files by repository and path; a header per repository when the window
/// has several.
pub(in crate::git::ui::conflicts) fn build_rows(
    mut conflicts: Vec<Change>,
    several: bool,
) -> Vec<Row> {
    conflicts.sort_by(|a, b| (a.repo, &a.relative).cmp(&(b.repo, &b.relative)));
    let mut rows = Vec::new();
    let mut last = None;
    for change in conflicts {
        if several && last != Some(change.repo) {
            rows.push(Row::Repo(change.repo));
            last = Some(change.repo);
        }
        rows.push(Row::File(change));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_git::{ConflictKind, FileStatus};
    use std::path::PathBuf;

    fn change(repo: usize, relative: &str, conflict: Option<ConflictKind>) -> Change {
        Change {
            repo,
            path: PathBuf::from(format!("/r{repo}/{relative}")),
            relative: relative.into(),
            orig_path: None,
            status: FileStatus::Conflicted,
            conflict,
        }
    }

    #[test]
    fn rows_are_grouped_by_repository_when_there_are_several() {
        let conflicts = vec![
            change(1, "b.rs", None),
            change(0, "z.rs", None),
            change(0, "a.rs", None),
        ];
        let rows = build_rows(conflicts.clone(), false);
        let names: Vec<String> = rows
            .iter()
            .map(|row| match row {
                Row::File(change) => change.relative.clone(),
                Row::Repo(repo) => format!("#{repo}"),
            })
            .collect();
        assert_eq!(names, ["a.rs", "z.rs", "b.rs"]);
        let rows = build_rows(conflicts, true);
        let names: Vec<String> = rows
            .iter()
            .map(|row| match row {
                Row::File(change) => change.relative.clone(),
                Row::Repo(repo) => format!("#{repo}"),
            })
            .collect();
        assert_eq!(names, ["#0", "a.rs", "z.rs", "#1", "b.rs"]);
    }
}
