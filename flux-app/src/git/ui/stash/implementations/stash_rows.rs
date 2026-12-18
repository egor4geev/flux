//! The rows of the stashes: repositories, stashes, their files sorted by path.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::git::ui::stash::{RepoStashes, StashFiles, StashKey, StashRow, StashRowKind};
use crate::i18n::tr;

// --- Rows ---

/// Where the rows under the node `key` are ([`Disclosure::rows_changed`]): the deeper ones right
/// after it; `None` when it is closed or gone.
///
/// [`Disclosure::rows_changed`]: crate::base::motion::Disclosure::rows_changed
pub(in crate::git::ui::stash) fn rows_under(
    rows: &[StashRow],
    key: &StashKey,
) -> Option<Range<usize>> {
    let index = rows.iter().position(|row| row.key == *key)?;
    let node = &rows[index];
    if !node.expanded {
        return None;
    }
    let end = rows[index + 1..]
        .iter()
        .position(|row| row.depth <= node.depth)
        .map_or(rows.len(), |offset| index + 1 + offset);
    Some(index + 1..end)
}

/// The visible rows: with several repositories, a node per repository that has stashes; its
/// stashes, newest first; under an open stash, its files by path (or a note while they are read).
pub(crate) fn build_rows(
    repos: &[RepoStashes],
    several: bool,
    expanded: &HashSet<(usize, String)>,
    collapsed: &HashSet<usize>,
    files: &HashMap<(usize, String), StashFiles>,
) -> Vec<StashRow> {
    let mut rows = Vec::new();
    for entry in repos {
        if entry.stashes.is_empty() {
            continue;
        }
        let mut depth = 0;
        if several {
            let open = !collapsed.contains(&entry.repo);
            rows.push(StashRow {
                key: StashKey::Repo(entry.repo),
                depth,
                kind: StashRowKind::Repo {
                    name: entry.name.clone(),
                    count: entry.stashes.len(),
                },
                expanded: open,
            });
            if !open {
                continue;
            }
            depth = 1;
        }
        for stash in entry.stashes {
            let id = (entry.repo, stash.oid.clone());
            let open = expanded.contains(&id);
            rows.push(StashRow {
                key: StashKey::Stash(entry.repo, stash.oid.clone()),
                depth,
                kind: StashRowKind::Stash(stash.clone()),
                expanded: open,
            });
            if !open {
                continue;
            }
            let note = |text: &str| StashRow {
                key: StashKey::Note(entry.repo, stash.oid.clone()),
                depth: depth + 1,
                kind: StashRowKind::Note(text.to_string()),
                expanded: false,
            };
            match files.get(&id) {
                None | Some(StashFiles::Loading) => rows.push(note(tr("Reading…"))),
                Some(StashFiles::Failed(error)) => rows.push(note(error)),
                Some(StashFiles::Loaded(list)) if list.is_empty() => {
                    rows.push(note(tr("No files")))
                }
                Some(StashFiles::Loaded(list)) => {
                    let mut list = list.clone();
                    list.sort_by(|a, b| compare_paths(&a.path, &b.path));
                    for file in list {
                        rows.push(StashRow {
                            key: StashKey::File(entry.repo, stash.oid.clone(), file.path.clone()),
                            depth: depth + 1,
                            kind: StashRowKind::File(file),
                            expanded: false,
                        });
                    }
                }
            }
        }
    }
    rows
}

/// Paths in the order of the project tree: by component, natural order.
fn compare_paths(a: &str, b: &str) -> Ordering {
    let mut left = a.split('/');
    let mut right = b.split('/');
    loop {
        match (left.next(), right.next()) {
            (Some(x), Some(y)) => match flux_fs::compare_names(x, y) {
                Ordering::Equal => continue,
                other => return other,
            },
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::diff_view::DiffSide;
    use crate::git::ui::stash::{diff_sides, stash_name, stash_title};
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
            .map(|row| {
                let text = match &row.kind {
                    StashRowKind::Repo { name, count } => format!("repo {name} {count}"),
                    StashRowKind::Stash(stash) => format!("stash {}", stash_title(stash)),
                    StashRowKind::File(file) => format!("file {}", file.path),
                    StashRowKind::Note(text) => format!("note {text}"),
                };
                format!("{}{text}", "  ".repeat(row.depth))
            })
            .collect()
    }

    #[test]
    fn stashes_open_to_their_files_sorted_by_path() {
        let stashes = vec![
            stash(0, "aaa", "Parser experiment", Some("main")),
            stash(1, "bbb", "WIP on main: 1234567 Fix", Some("main")),
        ];
        let repos = [RepoStashes {
            repo: 0,
            name: "demo".into(),
            stashes: &stashes,
        }];
        let expanded: HashSet<(usize, String)> =
            [(0, "aaa".to_string()), (0, "bbb".to_string())].into();
        let mut files = HashMap::new();
        files.insert(
            (0, "aaa".to_string()),
            StashFiles::Loaded(vec![
                change(FileStatus::Untracked, "notes/idea.md", None),
                change(FileStatus::Modified, "src/parser.rs", None),
                change(FileStatus::Modified, "README.md", None),
            ]),
        );
        let rows = build_rows(&repos, false, &expanded, &HashSet::new(), &files);
        assert_eq!(
            labels(&rows),
            vec![
                "stash Parser experiment",
                "  file notes/idea.md",
                "  file README.md",
                "  file src/parser.rs",
                "stash WIP on main: 1234567 Fix",
                "  note Reading…",
            ]
        );
        assert!(rows[0].expanded);
        assert_eq!(
            rows[2].key,
            StashKey::File(0, "aaa".into(), "README.md".into())
        );
    }

    #[test]
    fn several_repositories_get_nodes_and_empty_ones_are_skipped() {
        let first = vec![stash(0, "aaa", "One", None)];
        let second: Vec<Stash> = Vec::new();
        let third = vec![stash(0, "ccc", "Three", Some("dev"))];
        let repos = [
            RepoStashes {
                repo: 0,
                name: "app".into(),
                stashes: &first,
            },
            RepoStashes {
                repo: 1,
                name: "docs".into(),
                stashes: &second,
            },
            RepoStashes {
                repo: 2,
                name: "lib".into(),
                stashes: &third,
            },
        ];
        let collapsed: HashSet<usize> = [2].into();
        let rows = build_rows(&repos, true, &HashSet::new(), &collapsed, &HashMap::new());
        assert_eq!(
            labels(&rows),
            vec!["repo app 1", "  stash One", "repo lib 1"]
        );
        assert!(!rows[2].expanded);
        assert_eq!(rows[1].repo(), 0);
    }

    #[test]
    fn stash_files_diff_against_the_commit_they_were_made_on() {
        let stash = stash(2, "abc", "Experiment", Some("main"));
        let modified = change(FileStatus::Modified, "src/a.rs", None);
        let (left, right) = diff_sides(&stash, &modified);
        assert!(matches!(left, DiffSide::Revision { ref rev, .. } if rev == "abc^1"));
        assert!(
            matches!(right, DiffSide::Revision { ref rev, ref path, .. } if rev == "abc" && path == "src/a.rs")
        );
        let untracked = change(FileStatus::Untracked, "notes/idea.md", None);
        let (_, right) = diff_sides(&stash, &untracked);
        assert!(matches!(right, DiffSide::Revision { ref rev, .. } if rev == "abc^3"));
        // A renamed file: its old path on the left.
        let renamed = change(FileStatus::Renamed, "src/new.rs", Some("src/old.rs"));
        let (left, right) = diff_sides(&stash, &renamed);
        assert!(matches!(left, DiffSide::Revision { ref path, .. } if path == "src/old.rs"));
        assert!(matches!(right, DiffSide::Revision { ref path, .. } if path == "src/new.rs"));
        assert_eq!(stash_name(&stash), "stash@{2}");
        assert_eq!(stash_title(&self::stash(0, "x", "  ", None)), "stash@{0}");
    }
}
