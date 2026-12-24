//! The rows of the stashes: the repositories and their stashes.

use std::collections::HashSet;
use std::ops::Range;

use crate::model::stash::{RepoStashes, StashKey, StashRow, StashRowKind};

/// Where the stashes of the repository `key` are ([`Disclosure::rows_changed`]): right after its
/// row; `None` when it is closed or gone.
///
/// [`Disclosure::rows_changed`]: flux_base::motion::Disclosure::rows_changed
pub(crate) fn rows_under(rows: &[StashRow], key: &StashKey) -> Option<Range<usize>> {
    let index = rows.iter().position(|row| row.key == *key)?;
    if !rows[index].expanded {
        return None;
    }
    let end = rows[index + 1..]
        .iter()
        .position(|row| matches!(row.kind, StashRowKind::Repo { .. }))
        .map_or(rows.len(), |offset| index + 1 + offset);
    Some(index + 1..end)
}

/// The visible rows: with several repositories, a node per repository that has stashes; its
/// stashes, newest first.
pub(crate) fn build_rows(
    repos: &[RepoStashes],
    several: bool,
    collapsed: &HashSet<usize>,
) -> Vec<StashRow> {
    let mut rows = Vec::new();
    for entry in repos {
        if entry.stashes.is_empty() {
            continue;
        }
        let open = !several || !collapsed.contains(&entry.repo);
        if several {
            rows.push(StashRow {
                key: StashKey::Repo(entry.repo),
                kind: StashRowKind::Repo {
                    name: entry.name.clone(),
                    count: entry.stashes.len(),
                },
                expanded: open,
            });
        }
        if open {
            rows.extend(entry.stashes.iter().map(|stash| StashRow {
                key: StashKey::Stash(entry.repo, stash.oid.clone()),
                kind: StashRowKind::Stash(stash.clone()),
                expanded: false,
            }));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::stash::{stash_name, stash_title, stashed_files};
    use flux_editor::diff_view::DiffSide;
    use flux_git::{FileChange, FileStatus, Stash};

    fn stash(index: usize, oid: &str, message: &str, branch: Option<&str>) -> Stash {
        Stash {
            index,
            oid: oid.into(),
            message: message.into(),
            branch: branch.map(Into::into),
            time: 0,
        }
    }

    fn change(status: FileStatus, path: &str, orig: Option<&str>) -> FileChange {
        FileChange {
            status,
            path: path.into(),
            orig_path: orig.map(Into::into),
        }
    }

    fn labels(rows: &[StashRow]) -> Vec<String> {
        rows.iter()
            .map(|row| match &row.kind {
                StashRowKind::Repo { name, count } => format!("repo {name} {count}"),
                StashRowKind::Stash(stash) => format!("stash {}", stash_title(stash)),
            })
            .collect()
    }

    #[test]
    fn several_repositories_get_nodes_and_empty_ones_are_skipped() {
        let first = vec![stash(0, "aaa", "One", None), stash(1, "bbb", "Two", None)];
        let second: Vec<Stash> = Vec::new();
        let third = vec![stash(0, "ccc", "Three", Some("dev"))];
        let entry = |repo: usize, name: &str| (repo, name.to_string());
        let repos: Vec<RepoStashes> = [
            (entry(0, "app"), &first),
            (entry(1, "docs"), &second),
            (entry(2, "lib"), &third),
        ]
        .into_iter()
        .map(|((repo, name), stashes)| RepoStashes {
            repo,
            name,
            stashes,
        })
        .collect();
        let rows = build_rows(&repos, true, &[2].into());
        assert_eq!(
            labels(&rows),
            vec!["repo app 2", "stash One", "stash Two", "repo lib 1"]
        );
        assert_eq!(rows_under(&rows, &StashKey::Repo(0)), Some(1..3));
        assert_eq!(rows_under(&rows, &StashKey::Repo(2)), None);
        assert_eq!(rows[1].repo(), 0);
        // One repository needs no node.
        let rows = build_rows(&repos[..1], false, &[0].into());
        assert_eq!(labels(&rows), vec!["stash One", "stash Two"]);
    }

    #[test]
    fn stash_files_diff_against_the_commit_they_were_made_on() {
        let stash = stash(2, "abc", "Experiment", Some("main"));
        let files = vec![
            change(FileStatus::Modified, "src/a.rs", None),
            change(FileStatus::Untracked, "notes/idea.md", None),
            // A renamed file: its old path on the left.
            change(FileStatus::Renamed, "src/new.rs", Some("src/old.rs")),
        ];
        let side = |side: &DiffSide| match side {
            DiffSide::Revision { rev, path, .. } => format!("{rev}:{path}"),
            _ => String::new(),
        };
        let sides: Vec<_> = stashed_files(&stash, files)
            .iter()
            .map(|file| (side(&file.left), side(&file.right)))
            .collect();
        let pair = |left: &str, right: &str| (left.to_string(), right.to_string());
        assert_eq!(
            sides,
            [
                pair("abc^1:notes/idea.md", "abc^3:notes/idea.md"),
                pair("abc^1:src/a.rs", "abc:src/a.rs"),
                pair("abc^1:src/old.rs", "abc:src/new.rs"),
            ]
        );
        assert_eq!(stash_name(&stash), "stash@{2}");
        assert_eq!(stash_title(&self::stash(0, "x", "  ", None)), "stash@{0}");
    }
}
