//! The rows of the popup: sections, the branches' tree by prefix, the matches of a query.

use std::collections::HashSet;

use crate::model::branches::popup::{
    BranchRow, Dir, NodeKey, RepoInput, Row, RowId, RowKind, Section, TopAction,
};
use flux_base::i18n::{tr, trf};

// --- The tree ---

pub(crate) fn row_id(row: &Row) -> Option<RowId> {
    match &row.kind {
        RowKind::Action(action) => Some(RowId::Action(*action)),
        RowKind::CreateNamed(_) => Some(RowId::Create),
        RowKind::Branch(branch) => Some(RowId::Branch(
            branch.repo,
            branch.section,
            branch.name.clone(),
        )),
        RowKind::Note(_) => None,
        _ => row.node().map(RowId::Node),
    }
}

/// The rows: the actions, then per repository (a node of its own when there are several) Recent,
/// Local, Remote and Tags. Without a query, branches are a tree by prefix (remote ones under their
/// remote) with the favorites flat on top of each section, and nodes open or closed as `toggled`
/// says (it holds the nodes that differ from their default). With a query, everything that matches
/// is listed flat by its full name, best matches first; the actions too. No repository — no rows:
/// every action needs one.
pub(crate) fn build_rows(repos: &[RepoInput], query: &str, toggled: &HashSet<NodeKey>) -> Vec<Row> {
    if repos.is_empty() {
        return Vec::new();
    }
    let query = query.trim();
    let mut rows = Vec::new();
    let expanded = |key: &NodeKey| key.expanded_by_default() != toggled.contains(key);
    if query.is_empty() {
        rows.extend(
            TopAction::ALL
                .iter()
                .map(|action| Row::new(RowKind::Action(*action), 0, action.label())),
        );
    } else {
        let labels: Vec<&str> = TopAction::ALL.iter().map(|action| action.label()).collect();
        for found in flux_search::match_list(query, &labels) {
            let action = TopAction::ALL[found.index];
            let mut row = Row::new(RowKind::Action(action), 0, action.label());
            row.positions = found.positions;
            rows.push(row);
        }
        // A name nothing has yet: offer to create it, as the first thing after the actions.
        // A tag of that name would make the name ambiguous: not offered either.
        let exists = repos.iter().any(|input| {
            let refs = &input.refs;
            refs.local
                .iter()
                .chain(&refs.remote)
                .chain(&refs.tags)
                .any(|reference| reference.name == query)
        });
        let can_start = repos.iter().any(|input| !input.unborn);
        if !exists && can_start && flux_git::check_branch_name(query).is_ok() {
            rows.push(Row::new(
                RowKind::CreateNamed(query.to_string()),
                0,
                trf("New Branch '{0}'…", &[&query]),
            ));
        }
    }
    let several = repos.len() > 1;
    let before_branches = rows.len();
    for input in repos {
        let mut depth = 0;
        let repo_row = rows.len();
        if several {
            let key = NodeKey::Repo(input.repo);
            let open = !query.is_empty() || expanded(&key);
            let mut row = Row::new(
                RowKind::Repo {
                    repo: input.repo,
                    branch: input.branch.clone(),
                },
                0,
                input.name.clone(),
            );
            row.expanded = open;
            rows.push(row);
            if !open {
                continue;
            }
            depth = 1;
        }
        let added_before = rows.len();
        if query.is_empty() {
            push_sections(&mut rows, input, depth, &expanded);
        } else {
            push_matches(&mut rows, input, depth, query);
            // A repository with nothing that matches isn't listed.
            if several && rows.len() == added_before {
                rows.truncate(repo_row);
            }
        }
    }
    if !query.is_empty() && rows.len() == before_branches && rows.is_empty() {
        rows.push(Row::new(
            RowKind::Note(tr("Nothing matches").into()),
            0,
            tr("Nothing matches"),
        ));
    }
    mark_groups(&mut rows, several);
    rows
}

/// The groups the popup parts with a line: the actions on the working tree and those on branches,
/// then the repositories or, with one repository, its sections.
fn mark_groups(rows: &mut [Row], several: bool) {
    for (index, row) in rows.iter_mut().enumerate() {
        row.rule = index > 0
            && match &row.kind {
                RowKind::Action(action) => *action == TopAction::NewBranch && index > 1,
                RowKind::Repo { .. } => true,
                RowKind::Section { .. } | RowKind::Note(_) => !several,
                _ => false,
            };
    }
}

/// The sections of a repository without a query.
fn push_sections(
    rows: &mut Vec<Row>,
    input: &RepoInput,
    depth: usize,
    expanded: &dyn Fn(&NodeKey) -> bool,
) {
    let refs = &input.refs;
    let repo = input.repo;
    if input.unborn {
        let text = tr("No branches before the first commit");
        rows.push(Row::new(RowKind::Note(text.into()), depth, text));
    }
    let favorite = |name: &str| input.favorites.contains(name);
    let recent: Vec<BranchRow> = refs
        .recent
        .iter()
        .filter_map(|name| refs.local(name))
        .filter(|branch| !branch.current)
        .map(|branch| BranchRow::of(repo, Section::Recent, branch, favorite(&branch.name)))
        .collect();
    if !recent.is_empty() {
        let key = NodeKey::Section(repo, Section::Recent);
        let open = expanded(&key);
        push_section_row(rows, repo, Section::Recent, recent.len(), depth, open);
        if open {
            for branch in recent {
                let label = branch.name.clone();
                rows.push(Row::new(RowKind::Branch(branch), depth + 1, label));
            }
        }
    }
    let local: Vec<BranchRow> = refs
        .local
        .iter()
        .map(|branch| BranchRow::of(repo, Section::Local, branch, favorite(&branch.name)))
        .collect();
    if !local.is_empty() {
        let key = NodeKey::Section(repo, Section::Local);
        let open = expanded(&key);
        push_section_row(rows, repo, Section::Local, local.len(), depth, open);
        if open {
            let (favorites, others): (Vec<_>, Vec<_>) =
                local.into_iter().partition(|branch| branch.favorite);
            push_flat(rows, favorites, depth + 1);
            let items = others
                .into_iter()
                .map(|branch| (branch.name.clone(), branch))
                .collect();
            push_tree(rows, repo, Section::Local, "", items, depth + 1, expanded);
        }
    }
    let remote: Vec<BranchRow> = refs
        .remote
        .iter()
        .map(|branch| BranchRow::of(repo, Section::Remote, branch, favorite(&branch.name)))
        .collect();
    if !remote.is_empty() {
        let key = NodeKey::Section(repo, Section::Remote);
        let open = expanded(&key);
        push_section_row(rows, repo, Section::Remote, remote.len(), depth, open);
        if open {
            let (favorites, others): (Vec<_>, Vec<_>) =
                remote.into_iter().partition(|branch| branch.favorite);
            push_flat(rows, favorites, depth + 1);
            // Under their remote: "origin" is a folder, then the prefixes of the branch names.
            let items = others
                .into_iter()
                .map(|branch| (branch.name.clone(), branch))
                .collect();
            push_tree(rows, repo, Section::Remote, "", items, depth + 1, expanded);
        }
    }
    if !refs.tags.is_empty() {
        let key = NodeKey::Section(repo, Section::Tags);
        let open = expanded(&key);
        push_section_row(rows, repo, Section::Tags, refs.tags.len(), depth, open);
        if open {
            let tags = refs
                .tags
                .iter()
                .map(|tag| BranchRow::of(repo, Section::Tags, tag, favorite(&tag.name)))
                .collect();
            push_flat(rows, tags, depth + 1);
        }
    }
}

fn push_section_row(
    rows: &mut Vec<Row>,
    repo: usize,
    section: Section,
    count: usize,
    depth: usize,
    open: bool,
) {
    let mut row = Row::new(
        RowKind::Section {
            repo,
            section,
            count,
        },
        depth,
        section.label(),
    );
    row.expanded = open;
    rows.push(row);
}

/// Branches by their full names, in natural order.
fn push_flat(rows: &mut Vec<Row>, mut branches: Vec<BranchRow>, depth: usize) {
    branches.sort_by(|a, b| flux_fs::compare_names(&a.name, &b.name));
    for branch in branches {
        let label = branch.name.clone();
        rows.push(Row::new(RowKind::Branch(branch), depth, label));
    }
}

/// Branches as a tree by `/`: folders first (natural order), then the branches of the level.
/// `items` are (name relative to `prefix`, branch).
fn push_tree(
    rows: &mut Vec<Row>,
    repo: usize,
    section: Section,
    prefix: &str,
    items: Vec<(String, BranchRow)>,
    depth: usize,
    expanded: &dyn Fn(&NodeKey) -> bool,
) {
    let mut root = Dir::default();
    for (name, branch) in items {
        let parts: Vec<&str> = name.split('/').collect();
        let mut node = &mut root;
        for part in &parts[..parts.len() - 1] {
            node = node.dirs.entry(part.to_string()).or_default();
        }
        node.leaves
            .push((parts[parts.len() - 1].to_string(), branch));
    }
    emit_dir(rows, repo, section, prefix, root, depth, expanded);
}

fn emit_dir(
    rows: &mut Vec<Row>,
    repo: usize,
    section: Section,
    prefix: &str,
    dir: Dir,
    depth: usize,
    expanded: &dyn Fn(&NodeKey) -> bool,
) {
    let mut dirs: Vec<(String, Dir)> = dir.dirs.into_iter().collect();
    dirs.sort_by(|a, b| flux_fs::compare_names(&a.0, &b.0));
    for (name, child) in dirs {
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let key = NodeKey::Folder(repo, section, path.clone());
        let open = expanded(&key);
        let mut row = Row::new(
            RowKind::Folder {
                repo,
                section,
                path: path.clone(),
                count: child.count(),
            },
            depth,
            name,
        );
        row.expanded = open;
        rows.push(row);
        if open {
            emit_dir(rows, repo, section, &path, child, depth + 1, expanded);
        }
    }
    let mut leaves = dir.leaves;
    leaves.sort_by(|a, b| flux_fs::compare_names(&a.0, &b.0));
    for (label, branch) in leaves {
        rows.push(Row::new(RowKind::Branch(branch), depth, label));
    }
}

/// The branches of a repository that match a query: per section, best first, full names.
fn push_matches(rows: &mut Vec<Row>, input: &RepoInput, depth: usize, query: &str) {
    let refs = &input.refs;
    let favorite = |name: &str| input.favorites.contains(name);
    for (section, list) in [
        (Section::Local, &refs.local),
        (Section::Remote, &refs.remote),
        (Section::Tags, &refs.tags),
    ] {
        let names: Vec<&str> = list
            .iter()
            .map(|reference| reference.name.as_str())
            .collect();
        let found = flux_search::match_list(query, &names);
        if found.is_empty() {
            continue;
        }
        push_section_row(rows, input.repo, section, found.len(), depth, true);
        for found in found {
            let reference = &list[found.index];
            let branch = BranchRow::of(input.repo, section, reference, favorite(&reference.name));
            let mut row = Row::new(RowKind::Branch(branch), depth + 1, reference.name.clone());
            row.positions = found.positions;
            row.score = found.score;
            rows.push(row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate as git;
    use crate::model::branches::popup::{SubItem, submenu_items};
    use flux_git::{Ref, RefKind, Refs};
    use std::sync::Arc;

    fn reference(kind: RefKind, name: &str) -> Ref {
        let remote = (kind == RefKind::Remote).then(|| name.split('/').next().unwrap().to_string());
        Ref {
            kind,
            name: name.into(),
            remote,
            oid: String::new(),
            upstream: None,
            ahead: 0,
            behind: 0,
            upstream_gone: false,
            current: false,
            time: 0,
            subject: String::new(),
        }
    }

    fn input(repo: usize, local: &[&str], remote: &[&str], tags: &[&str]) -> RepoInput {
        let mut refs = Refs {
            local: local
                .iter()
                .map(|name| reference(RefKind::Local, name))
                .collect(),
            remote: remote
                .iter()
                .map(|name| reference(RefKind::Remote, name))
                .collect(),
            tags: tags
                .iter()
                .map(|name| reference(RefKind::Tag, name))
                .collect(),
            recent: Vec::new(),
            remotes: vec!["origin".into()],
        };
        if let Some(first) = refs.local.first_mut() {
            first.current = true;
        }
        RepoInput {
            repo,
            name: format!("repo{repo}"),
            branch: local.first().map(|name| name.to_string()),
            unborn: local.is_empty(),
            refs: Arc::new(refs),
            favorites: HashSet::new(),
        }
    }

    /// Rows as "  label" lines, indented by depth, with ▸/▾ for nodes.
    fn outline(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                let mark = match &row.kind {
                    RowKind::Branch(_) | RowKind::Action(_) | RowKind::CreateNamed(_) => "",
                    RowKind::Note(_) => "~",
                    _ if row.expanded => "▾",
                    _ => "▸",
                };
                format!("{}{mark}{}", "  ".repeat(row.depth), row.label)
            })
            .collect()
    }

    #[test]
    fn branches_form_a_tree_by_prefix_with_favorites_on_top() {
        let mut repo = input(
            0,
            &["main", "feature/login", "feature/ui/button", "bugfix/typo"],
            &["origin/main", "origin/feature/login"],
            &["v0.1"],
        );
        repo.favorites.insert("main".into());
        repo.favorites.insert("origin/main".into());
        let rows = build_rows(&[repo], "", &HashSet::new());
        let lines = outline(&rows);
        assert_eq!(
            &lines[5..],
            [
                "▾Local",
                "  main",
                "  ▾bugfix",
                "    typo",
                "  ▾feature",
                "    ▾ui",
                "      button",
                "    login",
                "▾Remote",
                "  origin/main",
                "  ▾origin",
                "    ▾feature",
                "      login",
                "▸Tags",
            ]
        );
        // The actions come first.
        assert!(matches!(
            rows[0].kind,
            RowKind::Action(TopAction::UpdateProject)
        ));
        assert_eq!(
            rows.iter()
                .filter(|row| matches!(row.kind, RowKind::Action(_)))
                .count(),
            5
        );
    }

    #[test]
    fn nodes_open_and_close_against_their_default() {
        let repo = input(0, &["main", "feature/a"], &[], &["v1", "v2"]);
        let mut toggled = HashSet::new();
        toggled.insert(NodeKey::Folder(0, Section::Local, "feature".into()));
        toggled.insert(NodeKey::Section(0, Section::Tags));
        let lines = outline(&build_rows(&[repo], "", &toggled));
        assert_eq!(
            &lines[5..],
            ["▾Local", "  ▸feature", "  main", "▾Tags", "  v1", "  v2"]
        );
    }

    #[test]
    fn recent_branches_skip_the_current_one() {
        let mut repo = input(0, &["main", "feature/a", "fix"], &[], &[]);
        Arc::get_mut(&mut repo.refs).unwrap().recent = vec![
            "fix".into(),
            "main".into(),
            "gone".into(),
            "feature/a".into(),
        ];
        let lines = outline(&build_rows(&[repo], "", &HashSet::new()));
        assert_eq!(&lines[5..8], ["▾Recent", "  fix", "  feature/a"]);
    }

    #[test]
    fn a_query_lists_matches_flat_and_offers_a_new_branch() {
        let repo = input(
            0,
            &["main", "feature/login"],
            &["origin/feature/login"],
            &[],
        );
        let rows = build_rows(&[repo], "login", &HashSet::new());
        let lines = outline(&rows);
        assert_eq!(
            lines,
            [
                "New Branch 'login'…",
                "▾Local",
                "  feature/login",
                "▾Remote",
                "  origin/feature/login",
            ]
        );
        assert!(!rows[2].positions.is_empty());
        // An existing name isn't offered; actions match by name.
        let repo = input(0, &["main"], &[], &[]);
        let rows = build_rows(&[repo], "push", &HashSet::new());
        assert!(matches!(rows[0].kind, RowKind::Action(TopAction::Push)));
        let repo = input(0, &["main"], &[], &[]);
        let lines = outline(&build_rows(&[repo], "main", &HashSet::new()));
        assert_eq!(lines, ["▾Local", "  main"]);
    }

    #[test]
    fn several_repositories_get_nodes_and_hide_when_nothing_matches() {
        let repos = [
            input(0, &["main"], &[], &[]),
            input(1, &["dev", "feature/x"], &[], &[]),
        ];
        let lines = outline(&build_rows(&repos, "", &HashSet::new()));
        assert_eq!(
            &lines[5..],
            [
                "▾repo0",
                "  ▾Local",
                "    main",
                "▾repo1",
                "  ▾Local",
                "    ▾feature",
                "      x",
                "    dev",
            ]
        );
        let lines = outline(&build_rows(&repos, "feat", &HashSet::new()));
        assert_eq!(
            lines,
            ["New Branch 'feat'…", "▾repo1", "  ▾Local", "    feature/x"]
        );
    }

    /// The rows with a line above them.
    fn ruled(rows: &[Row]) -> Vec<&str> {
        rows.iter()
            .filter(|row| row.rule)
            .map(|row| row.label.as_str())
            .collect()
    }

    #[test]
    fn lines_part_the_actions_and_the_sections() {
        let repo = || input(0, &["main"], &["origin/main"], &["v1"]);
        let rows = build_rows(&[repo()], "", &HashSet::new());
        assert_eq!(ruled(&rows), ["New Branch…", "Local", "Remote", "Tags"]);
        // Found by name, an action stands alone; the first row never has a line above.
        let rows = build_rows(&[repo()], "main", &HashSet::new());
        assert_eq!(ruled(&rows), ["Remote"]);
        // With several repositories the lines part them, not their sections.
        let rows = build_rows(&[repo(), input(1, &["dev"], &[], &[])], "", &HashSet::new());
        assert_eq!(ruled(&rows), ["New Branch…", "repo0", "repo1"]);
    }

    #[test]
    fn folders_count_the_branches_under_them() {
        let repo = input(0, &["main", "feature/a", "feature/ui/b"], &[], &[]);
        let rows = build_rows(&[repo], "", &HashSet::new());
        let counts: Vec<(&str, usize)> = rows
            .iter()
            .filter_map(|row| match &row.kind {
                RowKind::Folder { count, .. } => Some((row.label.as_str(), *count)),
                _ => None,
            })
            .collect();
        assert_eq!(counts, [("feature", 2), ("ui", 1)]);
    }

    #[test]
    fn without_a_repository_there_is_nothing_to_run() {
        assert!(build_rows(&[], "", &HashSet::new()).is_empty());
        assert!(build_rows(&[], "push", &HashSet::new()).is_empty());
    }

    #[test]
    fn a_repository_without_commits_says_so_and_offers_no_branch() {
        let repo = || input(0, &[], &[], &[]);
        let rows = build_rows(&[repo()], "", &HashSet::new());
        assert_eq!(
            &outline(&rows)[5..],
            ["~No branches before the first commit"]
        );
        let rows = build_rows(&[repo()], "feature", &HashSet::new());
        assert_eq!(outline(&rows), ["~Nothing matches"]);
    }

    fn labels(items: &[Option<SubItem>]) -> Vec<String> {
        items
            .iter()
            .map(|item| {
                item.as_ref()
                    .map_or("—".to_string(), |item| item.label.clone())
            })
            .collect()
    }

    fn branch(kind: RefKind, name: &str, current: bool, upstream: bool) -> BranchRow {
        BranchRow {
            repo: 0,
            section: Section::Local,
            kind,
            name: name.into(),
            current,
            favorite: false,
            ahead: 0,
            behind: 0,
            upstream: upstream.then(|| format!("origin/{name}")),
        }
    }

    #[test]
    fn long_names_lose_their_middle_in_a_submenu() {
        let long = "feature/a-very-long-name-of-a-branch-that-does-not-fit";
        let items = submenu_items(&branch(RefKind::Local, long, false, false), "main");
        let merge = items
            .iter()
            .flatten()
            .find(|item| item.label.contains("Merge"));
        let merge = merge.unwrap();
        assert_eq!(
            merge.label,
            "Merge 'feature/a-very-lo…hat-does-not-fit' into 'main'"
        );
        assert_eq!(merge.whole, Some(format!("Merge '{long}' into 'main'")));
        // An item with nothing cut has no other label.
        assert_eq!(items[0].as_ref().unwrap().whole, None);
    }

    #[test]
    fn submenus_follow_jetbrains() {
        let local = submenu_items(&branch(RefKind::Local, "feature/x", false, true), "main");
        assert_eq!(
            labels(&local),
            [
                "Checkout",
                "New Branch from 'feature/x'…",
                "Checkout and Rebase onto 'main'",
                "—",
                "Compare with 'main'",
                "Show Diff with Working Tree",
                "—",
                "Rebase 'main' onto 'feature/x'",
                "Merge 'feature/x' into 'main'",
                "—",
                "Update",
                "Push…",
                "—",
                "Rename…",
                "Delete",
            ]
        );
        let current = submenu_items(&branch(RefKind::Local, "main", true, false), "main");
        assert_eq!(
            labels(&current),
            ["New Branch from 'main'…", "—", "Push…", "—", "Rename…"]
        );
        let remote = submenu_items(&branch(RefKind::Remote, "origin/x", false, false), "main");
        assert_eq!(
            labels(&remote),
            [
                "Checkout",
                "New Branch from 'origin/x'…",
                "Checkout and Rebase onto 'main'",
                "—",
                "Compare with 'main'",
                "Show Diff with Working Tree",
                "—",
                "Rebase 'main' onto 'origin/x'",
                "Merge 'origin/x' into 'main'",
                "Pull into 'main' Using Rebase",
                "Pull into 'main' Using Merge",
                "—",
                "Delete",
            ]
        );
        let tag = submenu_items(&branch(RefKind::Tag, "v1", false, false), "a1b2c3d");
        assert_eq!(
            labels(&tag),
            [
                "Checkout",
                "New Branch from 'v1'…",
                "—",
                "Compare with 'a1b2c3d'",
                "Show Diff with Working Tree",
                "—",
                "Merge 'v1' into 'a1b2c3d'",
                "—",
                "Delete",
            ]
        );
        // Only Delete takes something away.
        for items in [&local, &current, &remote, &tag] {
            for item in items.iter().flatten() {
                assert_eq!(item.danger, item.label == "Delete", "{}", item.label);
            }
        }
        // Each item dispatches the action of its branch.
        let action = local[0].as_ref().unwrap().action.boxed_clone();
        assert!(action.partial_eq(&git::CheckoutRef {
            repo: 0,
            name: "feature/x".into(),
            kind: RefKind::Local,
        }));
    }
}
