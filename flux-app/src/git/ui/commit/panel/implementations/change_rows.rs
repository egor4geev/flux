//! The rows of the changes: grouped by repository and directory, their checkboxes, the hunks a
//! partial commit takes, the places of the selection.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use flux_git::{FileStatus, Hunk};
use gpui::prelude::*;
use gpui::{AnyElement, Div};

use crate::base::motion::{self, TransitionExt};
use crate::base::theme::UiColors;
use crate::git::ui::commit::panel::{ClaudeGroups, DirTree, RepoLabel, Row, RowKey, RowKind};
use crate::git::{Change, CheckState};

/// Whether a change can be checked for a commit: a conflicted file can't, until it is resolved.
pub(in crate::git::ui::commit::panel) fn checkable(change: &Change) -> bool {
    change.status != FileStatus::Conflicted
}

/// Where the rows under the node `key` are ([`Disclosure::rows_changed`]): the deeper ones right
/// after it; `None` when it is collapsed or gone.
///
/// [`Disclosure::rows_changed`]: crate::base::motion::Disclosure::rows_changed
pub(in crate::git::ui::commit::panel) fn rows_under(
    rows: &[Row],
    key: &RowKey,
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

/// The visible rows: per repository (a node of its own when there are several) the groups
/// "Changes" and "Unversioned Files" (the conflicts and the Claude changelists before them), then
/// directories (joined through single-child chains) and files in natural order — or files by path,
/// flat. Collapsed nodes hide what is inside.
pub(crate) fn build_rows(
    changes: &[Change],
    repos: &[RepoLabel],
    by_directory: bool,
    collapsed: &HashSet<RowKey>,
    claude: &ClaudeGroups,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let several = repos.len() > 1;
    for (repo, label) in repos.iter().enumerate() {
        let in_repo: Vec<usize> = (0..changes.len())
            .filter(|&index| changes[index].repo == repo)
            .collect();
        if in_repo.is_empty() {
            continue;
        }
        let mut depth = 0;
        if several {
            let key = RowKey::Repo(repo);
            let expanded = !collapsed.contains(&key);
            rows.push(Row {
                key,
                depth,
                kind: RowKind::Repo {
                    name: label.name.clone(),
                    branch: label.branch.clone(),
                },
                files: in_repo.clone(),
                expanded,
            });
            if !expanded {
                continue;
            }
            depth = 1;
        }
        for group in claude.order() {
            let files: Vec<usize> = in_repo
                .iter()
                .copied()
                .filter(|&index| claude.group_of(&changes[index]) == group)
                .collect();
            if files.is_empty() {
                continue;
            }
            let key = RowKey::Group(repo, group);
            let expanded = !collapsed.contains(&key);
            rows.push(Row {
                key,
                depth,
                kind: RowKind::Group(group),
                files: files.clone(),
                expanded,
            });
            if !expanded {
                continue;
            }
            if by_directory {
                let tree = DirTree::build(changes, &files);
                tree.emit(changes, repo, group, "", depth + 1, collapsed, &mut rows);
            } else {
                let mut sorted = files;
                sorted.sort_by(|&a, &b| compare_paths(&changes[a].relative, &changes[b].relative));
                for index in sorted {
                    let (dir, name) = split_relative(&changes[index].relative);
                    rows.push(file_row(
                        changes,
                        index,
                        name,
                        (!dir.is_empty()).then(|| dir.into()),
                        depth + 1,
                    ));
                }
            }
        }
    }
    rows
}

pub(in crate::git::ui::commit::panel) fn file_row(
    changes: &[Change],
    index: usize,
    name: &str,
    detail: Option<String>,
    depth: usize,
) -> Row {
    Row {
        key: RowKey::File(changes[index].path.clone()),
        depth,
        kind: RowKind::File {
            name: name.to_string(),
            detail,
        },
        files: vec![index],
        expanded: false,
    }
}

/// `src/app/main.rs` → (`src/app`, `main.rs`).
pub(in crate::git::ui::commit::panel) fn split_relative(relative: &str) -> (&str, &str) {
    match relative.rsplit_once('/') {
        Some((dir, name)) => (dir, name),
        None => ("", relative),
    }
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

/// The checkbox of a node: all checked, none, or some (a partly checked file counts as some).
pub(crate) fn aggregate(states: impl IntoIterator<Item = CheckState>) -> CheckState {
    let mut checked = false;
    let mut unchecked = false;
    for state in states {
        match state {
            CheckState::Checked => checked = true,
            CheckState::Unchecked => unchecked = true,
            CheckState::Partial => return CheckState::Partial,
        }
    }
    match (checked, unchecked) {
        (true, false) => CheckState::Checked,
        (false, _) => CheckState::Unchecked,
        (true, true) => CheckState::Partial,
    }
}

/// What a partly checked file commits: its HEAD version with only the included changes applied.
/// The texts are compared without `\r` (as the gutter compares them, so the hunks are the same);
/// a file with CRLF line endings gets them back.
pub(crate) fn partial_content(
    base: &str,
    current: &str,
    include: impl Fn(&Hunk) -> bool,
) -> String {
    let crlf = current.contains("\r\n");
    let base = base.replace("\r\n", "\n");
    let current = current.replace("\r\n", "\n");
    let hunks = flux_git::diff_lines(&base, &current);
    let content = flux_git::apply_hunks(&base, &current, &hunks, include);
    if crlf {
        content.replace('\n', "\r\n")
    } else {
        content
    }
}

/// Each row's key with the key of the node it is under: a file entering a changelist keeps its key
/// but arrives under another node.
pub(in crate::git::ui::commit::panel) fn places(rows: &[Row]) -> Vec<(RowKey, Option<RowKey>)> {
    let mut ancestors: Vec<&Row> = Vec::new();
    rows.iter()
        .map(|row| {
            while ancestors
                .last()
                .is_some_and(|parent| parent.depth >= row.depth)
            {
                ancestors.pop();
            }
            let parent = ancestors.last().map(|parent| parent.key.clone());
            ancestors.push(row);
            (row.key.clone(), parent)
        })
        .collect()
}

/// A row's key as the number of an element id: a row that moved to another place in the list never
/// takes over the hover, checkbox or selection state of the row that was there.
pub(crate) fn row_id(key: &impl Hash) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// A row's body with the selection's backdrop: the focused list's color, or the inactive one.
/// Keyed by the row (`id`) and its selection, the color fades when only the focus changes — the
/// list gaining or losing it ([`motion::FADE`]); a selection moved to another row is there at once.
/// Unselected, the body is left as it is. The stash tab's rows use it too.
pub(crate) fn selection(
    body: gpui::Stateful<Div>,
    id: impl Into<gpui::ElementId>,
    selected: bool,
    focused: bool,
    ui: UiColors,
) -> AnyElement {
    if !selected {
        return body.into_any_element();
    }
    let color = if focused {
        ui.list_selected
    } else {
        ui.list_selected_inactive
    };
    body.with_transition(id, color, motion::FADE, |body, color| body.bg(color))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::ui::commit::panel::{ClaudeFile, ClaudeList, GroupKind, merge_commit_problem};
    use gpui::EntityId;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    fn change(repo: usize, relative: &str, status: FileStatus) -> Change {
        Change {
            repo,
            path: PathBuf::from(format!("/r{repo}/{relative}")),
            relative: relative.into(),
            orig_path: None,
            status,
            conflict: None,
        }
    }

    fn labels(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                let text = match &row.kind {
                    RowKind::Repo { name, .. } => format!("repo {name}"),
                    RowKind::Group(GroupKind::Conflicts) => "Conflicts".into(),
                    // The slot of the session's id, without its version.
                    RowKind::Group(GroupKind::Claude(session)) => {
                        format!("Claude {}", session.as_u64() as u32)
                    }
                    RowKind::Group(GroupKind::Changes) => "Changes".into(),
                    RowKind::Group(GroupKind::Unversioned) => "Unversioned".into(),
                    RowKind::Dir { label } => format!("{label}/"),
                    RowKind::File { name, detail } => match detail {
                        Some(detail) => format!("{name} ({detail})"),
                        None => name.clone(),
                    },
                };
                format!("{}{text}", "  ".repeat(row.depth))
            })
            .collect()
    }

    fn one_repo() -> Vec<RepoLabel> {
        vec![RepoLabel {
            name: "demo".into(),
            branch: Some("main".into()),
        }]
    }

    #[test]
    fn changes_group_by_directory_with_joined_chains() {
        let changes = vec![
            change(0, "src/app/ui/view.rs", FileStatus::Modified),
            change(0, "src/main.rs", FileStatus::Modified),
            change(0, "README.md", FileStatus::Deleted),
            change(0, "file10.rs", FileStatus::Untracked),
            change(0, "file2.rs", FileStatus::Untracked),
        ];
        let rows = build_rows(
            &changes,
            &one_repo(),
            true,
            &HashSet::new(),
            &ClaudeGroups::default(),
        );
        assert_eq!(
            labels(&rows),
            vec![
                "Changes",
                "  src/",
                "    app/ui/",
                "      view.rs",
                "    main.rs",
                "  README.md",
                "Unversioned",
                "  file2.rs",
                "  file10.rs",
            ]
        );
        // A node knows every file under it.
        assert_eq!(rows[1].files.len(), 2);
        assert_eq!(rows[0].files.len(), 3);
    }

    #[test]
    fn the_flat_view_shows_directories_after_names() {
        let changes = vec![
            change(0, "src/main.rs", FileStatus::Modified),
            change(0, "Cargo.toml", FileStatus::Modified),
        ];
        let rows = build_rows(
            &changes,
            &one_repo(),
            false,
            &HashSet::new(),
            &ClaudeGroups::default(),
        );
        assert_eq!(
            labels(&rows),
            vec!["Changes", "  Cargo.toml", "  main.rs (src)"]
        );
    }

    #[test]
    fn collapsed_nodes_hide_their_contents_and_several_repositories_get_nodes() {
        let changes = vec![
            change(0, "a.rs", FileStatus::Modified),
            change(1, "lib/b.rs", FileStatus::Added),
        ];
        let repos = vec![
            RepoLabel {
                name: "app".into(),
                branch: Some("main".into()),
            },
            RepoLabel {
                name: "core".into(),
                branch: None,
            },
        ];
        let collapsed: HashSet<RowKey> = [RowKey::Dir(1, GroupKind::Changes, "lib".into())].into();
        let rows = build_rows(&changes, &repos, true, &collapsed, &ClaudeGroups::default());
        assert_eq!(
            labels(&rows),
            vec![
                "repo app",
                "  Changes",
                "    a.rs",
                "repo core",
                "  Changes",
                "    lib/"
            ]
        );
        assert!(!rows[5].expanded);
        let collapsed: HashSet<RowKey> = [RowKey::Repo(0)].into();
        let rows = build_rows(&changes, &repos, true, &collapsed, &ClaudeGroups::default());
        assert_eq!(labels(&rows)[0..2], ["repo app", "repo core"]);
    }

    #[test]
    fn conflicted_files_come_first_in_their_own_group() {
        let changes = vec![
            change(0, "src/main.rs", FileStatus::Modified),
            change(0, "src/parser.rs", FileStatus::Conflicted),
            change(0, "README.md", FileStatus::Conflicted),
            change(0, "notes.md", FileStatus::Untracked),
        ];
        let rows = build_rows(
            &changes,
            &one_repo(),
            true,
            &HashSet::new(),
            &ClaudeGroups::default(),
        );
        assert_eq!(
            labels(&rows),
            vec![
                "Conflicts",
                "  src/",
                "    parser.rs",
                "  README.md",
                "Changes",
                "  src/",
                "    main.rs",
                "Unversioned",
                "  notes.md",
            ]
        );
        assert_eq!(rows[0].files.len(), 2);
        assert!(!checkable(&changes[1]) && checkable(&changes[0]));
    }

    fn claude_file(path: &str, seconds: u64) -> ClaudeFile {
        ClaudeFile {
            path: PathBuf::from(path),
            key: PathBuf::from(path),
            changed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
        }
    }

    #[test]
    fn claude_changelists_take_their_files_and_the_later_session_wins() {
        let (first, second) = (EntityId::from(1u64), EntityId::from(2u64));
        let lists = vec![
            ClaudeList {
                session: first,
                agent_id: "claude".into(),
                agent_name: "Claude".into(),
                title: "Fix login".into(),
                files: vec![
                    claude_file("/r0/src/auth.rs", 10),
                    claude_file("/r0/src/shared.rs", 30),
                    claude_file("/r0/src/parser.rs", 10),
                ],
            },
            ClaudeList {
                session: second,
                agent_id: "gemini".into(),
                agent_name: "Gemini".into(),
                title: "Docs".into(),
                files: vec![
                    claude_file("/r0/README.md", 20),
                    claude_file("/r0/src/shared.rs", 20),
                    // Committed already: not among the changes, not shown.
                    claude_file("/r0/old.md", 20),
                ],
            },
        ];
        let groups = ClaudeGroups::build(&lists);
        let changes = vec![
            change(0, "src/auth.rs", FileStatus::Modified),
            change(0, "src/shared.rs", FileStatus::Modified),
            change(0, "README.md", FileStatus::Modified),
            change(0, "notes.md", FileStatus::Untracked),
            change(0, "main.rs", FileStatus::Modified),
            // Conflicted: it stays with the conflicts, whoever changed it.
            change(0, "src/parser.rs", FileStatus::Conflicted),
        ];
        let rows = build_rows(&changes, &one_repo(), true, &HashSet::new(), &groups);
        assert_eq!(
            labels(&rows),
            vec![
                "Conflicts",
                "  src/",
                "    parser.rs",
                "Claude 1",
                "  src/",
                "    auth.rs",
                "    shared.rs",
                "Claude 2",
                "  README.md",
                "Changes",
                "  main.rs",
                "Unversioned",
                "  notes.md",
            ]
        );
        assert_eq!(groups.title(second), Some("Docs"));
        // The Claude path and the canonical one both find the owner.
        let mut lists = lists;
        lists[1].files[0].key = PathBuf::from("/private/r0/README.md");
        let groups = ClaudeGroups::build(&lists);
        assert_eq!(groups.owner(&changes[2]), Some(second));
    }

    #[test]
    fn a_merge_is_committed_whole_and_without_conflicts() {
        use CheckState::*;
        let changes = vec![
            change(0, "a.rs", FileStatus::Modified),
            change(0, "b.rs", FileStatus::Added),
            change(0, "new.md", FileStatus::Untracked),
            change(1, "c.rs", FileStatus::Modified),
        ];
        // Not merging: anything goes.
        assert_eq!(
            merge_commit_problem(&changes, &[Partial, Unchecked, Unchecked, Unchecked], &[]),
            None
        );
        // Merging in repository 0: its tracked changes must be checked wholly; untracked files and
        // other repositories don't matter.
        assert_eq!(
            merge_commit_problem(&changes, &[Checked, Checked, Unchecked, Unchecked], &[0]),
            None
        );
        assert!(
            merge_commit_problem(&changes, &[Checked, Partial, Unchecked, Checked], &[0]).is_some()
        );
        assert!(
            merge_commit_problem(&changes, &[Unchecked, Checked, Checked, Checked], &[0]).is_some()
        );
        // A conflict left: resolve first.
        let mut conflicted = changes.clone();
        conflicted[3].status = FileStatus::Conflicted;
        assert!(
            merge_commit_problem(&conflicted, &[Checked, Checked, Unchecked, Checked], &[1])
                .is_some()
        );
        assert_eq!(
            merge_commit_problem(&conflicted, &[Checked, Checked, Unchecked, Checked], &[0]),
            None
        );
    }

    #[test]
    fn nodes_aggregate_their_checkboxes() {
        use CheckState::*;
        assert_eq!(aggregate([Checked, Checked]), Checked);
        assert_eq!(aggregate([Unchecked, Unchecked]), Unchecked);
        assert_eq!(aggregate([Checked, Unchecked]), Partial);
        assert_eq!(aggregate([Checked, Partial]), Partial);
        assert_eq!(aggregate([]), Unchecked);
    }

    #[test]
    fn partial_content_keeps_only_included_hunks_and_crlf() {
        let base = "a\r\nb\r\nc\r\n";
        let current = "A\r\nb\r\nC\r\n";
        // Only the first change goes in.
        let content = partial_content(base, current, |hunk| hunk.old.start == 0);
        assert_eq!(content, "A\r\nb\r\nc\r\n");
        let content = partial_content("a\nb\n", "a\nb\nc\n", |_| false);
        assert_eq!(content, "a\nb\n");
    }
}
